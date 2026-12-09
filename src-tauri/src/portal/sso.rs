//! Remplissage automatique de la connexion YNOV dans les sites intégrés : la page CAS
//! `sso.ynov.com` et la connexion Microsoft de Messagerie, Teams et OneDrive.
//!
//! - **CAS YNOV** : quand un site intégré (extranet, Hyperplanning, site ajouté…) renvoie vers la
//!   page de connexion YNOV, Ynov Desktop saisit l'adresse e-mail puis le mot de passe enregistrés
//!   dans **Paramètres → Compte YNOV** et valide chaque étape (« Continuer »).
//! - **Microsoft** : sur Messagerie, Teams et OneDrive ([`MICROSOFT_SITES`]), la connexion
//!   `login.microsoftonline.com` est faite avec le même compte : le compte enregistré est choisi
//!   dans la liste des comptes, l'adresse e-mail puis le mot de passe sont saisis et « Rester
//!   connecté ? » reçoit « Oui » (la session est gardée d'un lancement à l'autre). Le domaine
//!   `ynov.com` est géré par Microsoft (`getuserrealm.srf` : `NameSpaceType` `Managed`) : c'est
//!   la page de mot de passe de Microsoft qui s'affiche ; si l'établissement passait à une
//!   connexion fédérée vers `sso.ynov.com`, le remplissage du CAS prendrait le relais. La
//!   validation en deux étapes (Authenticator, code) est toujours laissée à l'utilisateur.
//!
//! Chaque site suit sa propre connexion ([`SsoFlows`], par identifiant de site), qui dure tant
//! que le site reste sur des pages de connexion (CAS et Microsoft confondus).
//!
//! Sécurité :
//! - les identifiants vivent dans le coffre de secrets ([`SECRET_KEY`]) : jamais en base, dans
//!   les journaux ni envoyés au frontend ([`YnovSsoStatus`] ne contient pas le mot de passe) ;
//! - ils ne sont injectés que dans une page `https` dont l'hôte figure exactement dans
//!   [`SSO_HOSTS`] ([`is_sso_page`]) ou, pour Messagerie, Teams et OneDrive, dans
//!   [`MICROSOFT_LOGIN_HOSTS`] ([`is_microsoft_login_page`]), par `eval` après la fin du
//!   chargement ; le script revérifie l'adresse de la page avant de toucher au formulaire (la page
//!   a pu changer entre-temps) ;
//! - côté Microsoft, le mot de passe n'est saisi que si la page le demande pour le compte
//!   enregistré (adresse affichée identique), et seul le compte enregistré est choisi dans la
//!   liste des comptes ; rien n'est fait sur une page de déconnexion ;
//! - les valeurs sont encodées par `serde_json` ([`fill_script`]), jamais concaténées brutes ;
//! - pas de boucle : chaque étape n'est validée qu'une fois par connexion ([`SsoFlows`]), un
//!   message d'erreur de la page arrête tout, et le mot de passe n'est pas renvoyé
//!   automatiquement (ni le compte choisi) plus d'une fois toutes les [`PASSWORD_COOLDOWN`], même
//!   d'une connexion à l'autre.
//!
//! Le script est relancé toutes les [`POLL_INTERVAL`] (au plus [`POLL_BUDGET`]) tant que les
//! champs ne sont pas affichés, et indique ce qu'il a fait ([`ScriptResult`]) : c'est ainsi que
//! l'état de la connexion est tenu côté Rust. La page Microsoft passe de l'adresse e-mail (ou de
//! la liste des comptes) au mot de passe sans nouveau chargement : après ces étapes, le script
//! continue sur la même page avec ce qu'il reste à faire ([`SsoFlows::replan`]).

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, Runtime, Webview};
use url::Url;

use super::PortalState;
use crate::error::{AppError, AppResult};
use crate::models::{SiteId, YnovSsoStatus};
use crate::secrets;

/// Clé des identifiants YNOV dans le coffre de secrets (JSON [`SsoCredentials`]).
pub const SECRET_KEY: &str = "ynov.sso";

/// Seuls hôtes du CAS YNOV où les identifiants sont injectés (comparaison exacte, en `https`).
pub const SSO_HOSTS: &[&str] = &["sso.ynov.com"];

/// Seuls hôtes de la connexion Microsoft (comptes professionnels et scolaires) où les
/// identifiants sont injectés (comparaison exacte, en `https`). `login.live.com` (comptes
/// Microsoft personnels) n'en fait pas partie.
pub const MICROSOFT_LOGIN_HOSTS: &[&str] = &["login.microsoftonline.com", "login.microsoft.com"];

/// Sites dont la connexion Microsoft est remplie avec le compte YNOV : Messagerie, Teams et
/// OneDrive. Les sites ajoutés n'en font pas partie (leur compte Microsoft peut être un autre).
pub const MICROSOFT_SITES: &[&str] = &["mail", "teams", "onedrive"];

/// Intervalle entre deux recherches des champs de connexion.
const POLL_INTERVAL: Duration = Duration::from_millis(300);
/// Durée maximale de recherche des champs après le chargement d'une page (ou après une étape
/// validée sans nouveau chargement).
const POLL_BUDGET: Duration = Duration::from_secs(10);
/// Attente maximale du résultat d'un script.
const EVAL_TIMEOUT: Duration = Duration::from_secs(2);
/// Délai minimal entre deux envois automatiques du mot de passe (et entre deux choix
/// automatiques du compte Microsoft) dans un même site, même d'une connexion à l'autre : filet
/// contre une boucle de redirections.
pub const PASSWORD_COOLDOWN: Duration = Duration::from_secs(120);

/// Longueur maximale de l'adresse e-mail (caractères).
const MAX_EMAIL_CHARS: usize = 254;
/// Longueur maximale du mot de passe (caractères) : le secret JSON doit tenir dans la limite
/// du Gestionnaire d'identification (2 560 octets UTF-16).
const MAX_PASSWORD_CHARS: usize = 256;

// ---------------------------------------------------------------------------
// Identifiants
// ---------------------------------------------------------------------------

/// Contenu du secret [`SECRET_KEY`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SsoCredentials {
    pub email: String,
    pub password: String,
}

impl fmt::Debug for SsoCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SsoCredentials")
            .field("email", &self.email)
            .field("password", &"***")
            .finish()
    }
}

/// État affichable des identifiants : jamais le mot de passe.
pub fn status_of(credentials: Option<&SsoCredentials>) -> YnovSsoStatus {
    YnovSsoStatus {
        email: credentials.map(|credentials| credentials.email.clone()),
        has_password: credentials.is_some_and(|credentials| !credentials.password.is_empty()),
    }
}

/// Identifiants à enregistrer d'après la saisie : un mot de passe vide garde celui déjà
/// enregistré.
pub fn merge(
    existing: Option<SsoCredentials>,
    email: &str,
    password: &str,
) -> AppResult<SsoCredentials> {
    let email = email.trim();
    let valid_email = !email.is_empty()
        && email.chars().count() <= MAX_EMAIL_CHARS
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && email
            .split_once('@')
            .is_some_and(|(user, domain)| !user.is_empty() && !domain.is_empty());
    if !valid_email {
        return Err(AppError::InvalidInput(
            "Saisissez votre adresse e-mail YNOV (prenom.nom@ynov.com).".into(),
        ));
    }
    if password.chars().count() > MAX_PASSWORD_CHARS {
        return Err(AppError::InvalidInput(format!(
            "Le mot de passe dépasse {MAX_PASSWORD_CHARS} caractères."
        )));
    }
    let password = if password.is_empty() {
        match existing {
            Some(existing) if !existing.password.is_empty() => existing.password,
            _ => {
                return Err(AppError::InvalidInput(
                    "Saisissez votre mot de passe YNOV.".into(),
                ))
            }
        }
    } else {
        password.to_owned()
    };
    Ok(SsoCredentials {
        email: email.to_owned(),
        password,
    })
}

/// Identifiants enregistrés (lecture du coffre de secrets : appel bloquant).
pub fn load() -> AppResult<Option<SsoCredentials>> {
    secrets::get_json(SECRET_KEY)
}

/// État des identifiants enregistrés (appel bloquant).
pub fn status() -> AppResult<YnovSsoStatus> {
    Ok(status_of(load()?.as_ref()))
}

/// Enregistre les identifiants (appel bloquant).
pub fn save(email: &str, password: &str) -> AppResult<YnovSsoStatus> {
    let credentials = merge(load()?, email, password)?;
    secrets::set_json(SECRET_KEY, &credentials)?;
    log::info!("identifiants YNOV enregistrés dans le coffre de secrets");
    Ok(status_of(Some(&credentials)))
}

/// Oublie les identifiants (appel bloquant).
pub fn clear() -> AppResult<()> {
    secrets::delete(SECRET_KEY)?;
    log::info!("identifiants YNOV effacés du coffre de secrets");
    Ok(())
}

// ---------------------------------------------------------------------------
// Pages de connexion
// ---------------------------------------------------------------------------

/// Page de connexion que Ynov Desktop sait remplir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoginPage {
    /// CAS YNOV (`sso.ynov.com`).
    Ynov,
    /// Connexion Microsoft (`login.microsoftonline.com`) de Messagerie, Teams et OneDrive.
    Microsoft,
}

impl LoginPage {
    fn hosts(self) -> &'static [&'static str] {
        match self {
            Self::Ynov => SSO_HOSTS,
            Self::Microsoft => MICROSOFT_LOGIN_HOSTS,
        }
    }

    fn function(self) -> &'static str {
        match self {
            Self::Ynov => FILL_FUNCTION,
            Self::Microsoft => MICROSOFT_FILL_FUNCTION,
        }
    }
}

impl fmt::Display for LoginPage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ynov => "YNOV",
            Self::Microsoft => "Microsoft",
        })
    }
}

/// `true` si `url` est une page `https`, port par défaut, sans identifiants dans l'adresse, dont
/// l'hôte figure exactement dans `hosts`.
fn is_page_of(url: &Url, hosts: &[&str]) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|host| hosts.contains(&host))
}

/// `true` si `url` est une page de connexion YNOV : `https`, port par défaut, sans
/// identifiants dans l'adresse, hôte exactement dans [`SSO_HOSTS`].
pub fn is_sso_page(url: &Url) -> bool {
    is_page_of(url, SSO_HOSTS)
}

/// `true` si `url` est une page de la connexion Microsoft : `https`, port par défaut, sans
/// identifiants dans l'adresse, hôte exactement dans [`MICROSOFT_LOGIN_HOSTS`].
pub fn is_microsoft_login_page(url: &Url) -> bool {
    is_page_of(url, MICROSOFT_LOGIN_HOSTS)
}

/// `true` si `url` est une page de déconnexion (`…/logout`, `wa=wsignout1.0`) : la liste des
/// comptes qu'elle affiche sert à se déconnecter, rien n'y est fait.
fn is_sign_out(url: &Url) -> bool {
    url.path().to_ascii_lowercase().contains("logout")
        || url
            .query_pairs()
            .any(|(key, value)| key == "wa" && value.starts_with("wsignout"))
}

/// Page de connexion à remplir quand `site` affiche `url` : le CAS YNOV sur tous les sites, la
/// connexion Microsoft seulement sur Messagerie, Teams et OneDrive ([`MICROSOFT_SITES`]).
pub fn login_page(site: &SiteId, url: &Url) -> Option<LoginPage> {
    if is_sso_page(url) {
        Some(LoginPage::Ynov)
    } else if MICROSOFT_SITES.contains(&site.as_str())
        && is_microsoft_login_page(url)
        && !is_sign_out(url)
    {
        Some(LoginPage::Microsoft)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Suivi des connexions
// ---------------------------------------------------------------------------

/// Étape d'une connexion, validée au plus une fois par connexion et par page de connexion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Step {
    /// Choix du compte enregistré dans la liste des comptes (Microsoft).
    Account,
    Email,
    Password,
    /// « Rester connecté ? » → « Oui » (Microsoft).
    StaySignedIn,
}

/// Ce que le script a le droit de faire sur la page chargée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// Choisir le compte enregistré dans la liste des comptes (Microsoft seulement).
    pub pick_account: bool,
    /// Valider l'étape de l'adresse e-mail (sur le CAS, elle est remplie dans tous les cas).
    pub submit_email: bool,
    /// Remplir et valider le mot de passe.
    pub submit_password: bool,
    /// Répondre « Oui » à « Rester connecté ? » (Microsoft seulement).
    pub stay_signed_in: bool,
}

impl Plan {
    /// Étapes que le plan autorise.
    fn steps(self) -> impl Iterator<Item = Step> {
        [
            (self.pick_account, Step::Account),
            (self.submit_email, Step::Email),
            (self.submit_password, Step::Password),
            (self.stay_signed_in, Step::StaySignedIn),
        ]
        .into_iter()
        .filter_map(|(allowed, step)| allowed.then_some(step))
    }
}

/// Remplissage autorisé pour une page de connexion chargée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub site: SiteId,
    pub login: LoginPage,
    flow: u64,
    page: u64,
    pub plan: Plan,
}

/// Résultat d'un passage du script (voir [`FILL_FUNCTION`] et [`MICROSOFT_FILL_FUNCTION`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptResult {
    /// Aucun champ affiché pour l'instant : réessayer.
    Wait,
    /// Compte enregistré choisi dans la liste des comptes (Microsoft).
    AccountPicked,
    /// Adresse e-mail remplie et validée.
    EmailSubmitted,
    /// Mot de passe rempli et validé (page du mot de passe seule).
    PasswordSubmitted,
    /// Adresse e-mail et mot de passe remplis et validés ensemble (CAS).
    LoginSubmitted,
    /// « Oui » à « Rester connecté ? » (Microsoft).
    StaySignedIn,
    /// Rien n'a été validé (erreur affichée, étape déjà faite, autre compte, autre page…) :
    /// arrêt.
    Stopped,
}

impl ScriptResult {
    /// Lit la valeur renvoyée par `eval_with_callback` (chaîne JSON).
    pub fn parse(raw: &str) -> Self {
        let value = serde_json::from_str::<String>(raw).unwrap_or_else(|_| raw.trim().to_owned());
        match value.as_str() {
            "wait" => Self::Wait,
            "account" => Self::AccountPicked,
            "email" => Self::EmailSubmitted,
            "password" => Self::PasswordSubmitted,
            "login" => Self::LoginSubmitted,
            "kmsi" => Self::StaySignedIn,
            _ => Self::Stopped,
        }
    }

    /// Étapes validées.
    fn steps(self) -> &'static [Step] {
        match self {
            Self::AccountPicked => &[Step::Account],
            Self::EmailSubmitted => &[Step::Email],
            Self::PasswordSubmitted => &[Step::Password],
            Self::LoginSubmitted => &[Step::Email, Step::Password],
            Self::StaySignedIn => &[Step::StaySignedIn],
            Self::Wait | Self::Stopped => &[],
        }
    }

    /// `true` si l'étape suivante s'affiche dans la même page, sans nouveau chargement : sur la
    /// page Microsoft, le mot de passe après l'adresse e-mail ou le choix du compte.
    pub fn continues_on_same_page(self, login: LoginPage) -> bool {
        login == LoginPage::Microsoft && matches!(self, Self::AccountPicked | Self::EmailSubmitted)
    }
}

#[derive(Debug, Default)]
struct Flow {
    /// Connexion en cours : change quand le site quitte les pages de connexion.
    id: u64,
    /// Page affichée : change à chaque chargement (un remplissage en attente s'arrête).
    page: u64,
    on_login: bool,
    /// Étapes validées dans la connexion en cours, par page de connexion (une connexion
    /// Microsoft fédérée passe par le CAS YNOV : chacun garde ses étapes).
    done: HashSet<(LoginPage, Step)>,
    last_password_submit: Option<Instant>,
    last_account_pick: Option<Instant>,
}

impl Flow {
    fn plan(&self, login: LoginPage, now: Instant) -> Plan {
        let cooled_down = |last: Option<Instant>| match last {
            Some(last) => now.saturating_duration_since(last) >= PASSWORD_COOLDOWN,
            None => true,
        };
        let todo = |step| !self.done.contains(&(login, step));
        let microsoft = login == LoginPage::Microsoft;
        Plan {
            pick_account: microsoft && todo(Step::Account) && cooled_down(self.last_account_pick),
            submit_email: todo(Step::Email),
            submit_password: todo(Step::Password) && cooled_down(self.last_password_submit),
            stay_signed_in: microsoft && todo(Step::StaySignedIn),
        }
    }
}

/// État des connexions de chaque site, dans [`PortalState`].
#[derive(Debug, Default)]
pub struct SsoFlows {
    flows: HashMap<SiteId, Flow>,
}

impl SsoFlows {
    /// Début du chargement d'une page : le remplissage de la page précédente s'arrête.
    pub fn page_started(&mut self, site: &SiteId) {
        self.flows.entry(site.clone()).or_default().page += 1;
    }

    /// Oublie la connexion d'un site supprimé : un remplissage en attente s'arrête.
    pub fn forget(&mut self, site: &SiteId) {
        self.flows.remove(site);
    }

    #[cfg(test)]
    pub fn has_flow(&self, site: &SiteId) -> bool {
        self.flows.contains_key(site)
    }

    /// Fin du chargement d'une page (`login` : page de connexion reconnue, voir [`login_page`]).
    /// Hors des pages de connexion, la connexion en cours est terminée ; sur une page de
    /// connexion, renvoie ce que le script peut y faire.
    pub fn page_finished(
        &mut self,
        site: &SiteId,
        login: Option<LoginPage>,
        now: Instant,
    ) -> Option<Ticket> {
        let flow = self.flows.entry(site.clone()).or_default();
        flow.page += 1;
        let Some(login) = login else {
            if flow.on_login {
                flow.on_login = false;
                flow.id += 1;
                flow.done.clear();
            }
            return None;
        };
        flow.on_login = true;
        Some(Ticket {
            site: site.clone(),
            login,
            flow: flow.id,
            page: flow.page,
            plan: flow.plan(login, now),
        })
    }

    /// `true` tant que la page du ticket est toujours affichée.
    pub fn is_current(&self, ticket: &Ticket) -> bool {
        self.flows
            .get(&ticket.site)
            .is_some_and(|flow| flow.page == ticket.page)
    }

    /// Nouveau ticket pour la même page, avec ce qu'il reste à faire (après une étape suivie
    /// d'une autre sans nouveau chargement, voir [`ScriptResult::continues_on_same_page`]).
    /// `None` si la page a changé entre-temps.
    pub fn replan(&self, ticket: &Ticket, now: Instant) -> Option<Ticket> {
        let flow = self.flows.get(&ticket.site)?;
        (flow.id == ticket.flow && flow.page == ticket.page).then(|| Ticket {
            plan: flow.plan(ticket.login, now),
            ..ticket.clone()
        })
    }

    /// Note ce que le script a validé. Sans résultat (script sans réponse), tout ce que le
    /// ticket autorisait est compté comme validé : mieux vaut laisser l'utilisateur saisir
    /// que risquer un second envoi.
    pub fn record(&mut self, ticket: &Ticket, result: Option<ScriptResult>, now: Instant) {
        let Some(flow) = self.flows.get_mut(&ticket.site) else {
            return;
        };
        if flow.id != ticket.flow {
            return;
        }
        let steps: Vec<Step> = match result {
            Some(result) => result.steps().to_vec(),
            None => ticket.plan.steps().collect(),
        };
        for step in steps {
            flow.done.insert((ticket.login, step));
            match step {
                Step::Password => flow.last_password_submit = Some(now),
                Step::Account => flow.last_account_pick = Some(now),
                Step::Email | Step::StaySignedIn => {}
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Scripts injectés
// ---------------------------------------------------------------------------

/// Fonction exécutée dans la page de connexion du CAS YNOV, appelée avec la configuration
/// encodée par [`fill_script`]. Elle renvoie `wait`, `email`, `password`, `login` ou un autre
/// mot (arrêt).
const FILL_FUNCTION: &str = r##"function (c) {
  "use strict";
  try {
    if (location.protocol !== "https:" || c.hosts.indexOf(location.hostname) < 0) {
      return "offsite";
    }
    var shown = function (el) {
      if (!el || el.type === "hidden") return false;
      var style = window.getComputedStyle(el);
      if (style.display === "none" || style.visibility === "hidden") return false;
      return el.getClientRects().length > 0;
    };
    var usable = function (el) {
      return shown(el) && !el.disabled && !el.readOnly;
    };
    var find = function (selector, test) {
      var all = document.querySelectorAll(selector);
      for (var i = 0; i < all.length; i++) {
        if (test(all[i])) return all[i];
      }
      return null;
    };
    var errors = "#loginErrorsPanel, .banner-danger, .alert-danger, #msg.errors, .login-error";
    if (find(errors, function (el) { return shown(el) && el.textContent.trim() !== ""; })) {
      return "error";
    }
    var password = find('input[type="password"]', usable);
    var email = find('input[type="email"], input[name="username"], input#username', usable);
    if (!password && !email) return "wait";
    var valueSetter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
    var fill = function (el, value) {
      valueSetter.call(el, value);
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
    };
    var submit = function (el) {
      var form = el.form;
      if (!form) return false;
      var button = find(
        'button[type="submit"], input[type="submit"], button:not([type])',
        function (candidate) { return candidate.form === form && usable(candidate); }
      );
      if (button) {
        button.click();
      } else if (typeof form.requestSubmit === "function") {
        form.requestSubmit();
      } else {
        form.submit();
      }
      return true;
    };
    if (email) fill(email, c.email);
    if (password) {
      if (!c.submitPassword) return email ? "filled" : "skipped";
      fill(password, c.password);
      if (!submit(password)) return "noform";
      return email ? "login" : "password";
    }
    if (!c.submitEmail) return "filled";
    return submit(email) ? "email" : "noform";
  } catch (e) {
    return "failed";
  }
}"##;

/// Fonction exécutée dans la page de connexion Microsoft (`ConvergedSignIn`), appelée avec la
/// configuration encodée par [`fill_script`]. Une étape par passage, d'après l'écran affiché :
///
/// - liste des comptes (`#tilesHolder`, tuiles `data-test-id` = adresse) : choisit la tuile du
///   compte enregistré (`account`), jamais un autre compte ;
/// - adresse e-mail (`input[name=loginfmt]`, bouton `#idSIButton9`) : la saisit et valide
///   (`email`) ; une fois validée, attend l'écran suivant ;
/// - mot de passe (`input[name=passwd]`) : seulement si l'adresse affichée (`#displayName`, ou le
///   champ `loginfmt` caché de cet écran) est celle enregistrée ; le saisit et valide
///   (`password`) ;
/// - « Rester connecté ? » (`$Config.pgid` `KmsiInterrupt`, `#KmsiCheckboxField`) : « Oui »
///   (`#idSIButton9`, `kmsi`) ;
/// - tout autre écran (validation en deux étapes, consentement…) : rien (`wait`).
///
/// Les champs cachés hors de l'écran (classe `moveOffScreen`, `aria-hidden`) sont ignorés :
/// l'écran de l'adresse contient un champ de mot de passe caché pour les gestionnaires de mots de
/// passe. Un message d'erreur affiché arrête tout (`error`).
const MICROSOFT_FILL_FUNCTION: &str = r##"function (c) {
  "use strict";
  try {
    if (location.protocol !== "https:" || c.hosts.indexOf(location.hostname) < 0) {
      return "offsite";
    }
    if (/logout|signout/i.test(location.pathname) || /wsignout/i.test(location.search)) {
      return "signout";
    }
    var shown = function (el) {
      if (!el || el.type === "hidden") return false;
      if (el.closest('.moveOffScreen, [aria-hidden="true"]')) return false;
      var style = window.getComputedStyle(el);
      if (style.display === "none" || style.visibility === "hidden") return false;
      return el.getClientRects().length > 0;
    };
    var usable = function (el) {
      return shown(el) && !el.disabled && !el.readOnly;
    };
    var find = function (selector, test) {
      var all = document.querySelectorAll(selector);
      for (var i = 0; i < all.length; i++) {
        if (test(all[i])) return all[i];
      }
      return null;
    };
    var same = function (value) {
      return typeof value === "string" &&
        value.trim().toLowerCase() === c.email.trim().toLowerCase();
    };
    var errors = "#usernameError, #passwordError, #tileError, #idTD_Error, .alert-error";
    if (find(errors, function (el) { return shown(el) && el.textContent.trim() !== ""; })) {
      return "error";
    }
    var valueSetter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
    var fill = function (el, value) {
      valueSetter.call(el, value);
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
    };
    var primary = find('#idSIButton9, input[name="idSIButton9"], button[name="idSIButton9"]', usable);

    var password = find('input[name="passwd"]', usable);
    if (password) {
      var banner = document.getElementById("displayName");
      var login = document.querySelector('input[name="loginfmt"]');
      var account = (banner && banner.textContent.trim()) || (login && login.value) || "";
      if (!same(account)) return "otheraccount";
      if (!c.submitPassword) return "skipped";
      if (!primary) return "wait";
      fill(password, c.password);
      primary.click();
      return "password";
    }

    var email = find('input[name="loginfmt"]', usable);
    if (email) {
      if (!c.submitEmail || !primary) return "wait";
      fill(email, c.email);
      primary.click();
      return "email";
    }

    var config = window.$Config;
    var kmsi = (config && config.pgid === "KmsiInterrupt") ||
      document.getElementById("KmsiCheckboxField") !== null;
    if (kmsi) {
      if (!c.staySignedIn) return "skipped";
      if (!primary) return "wait";
      primary.click();
      return "kmsi";
    }

    var tiles = document.querySelectorAll('#tilesHolder [role="button"][data-test-id]');
    if (tiles.length > 0) {
      var tile = null;
      for (var i = 0; i < tiles.length; i++) {
        if (usable(tiles[i]) && same(tiles[i].getAttribute("data-test-id"))) tile = tiles[i];
      }
      if (!tile) return "otheraccount";
      if (!c.pickAccount) return "skipped";
      tile.click();
      return "account";
    }
    return "wait";
  } catch (e) {
    return "failed";
  }
}"##;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScriptConfig<'a> {
    hosts: &'a [&'a str],
    email: &'a str,
    password: &'a str,
    pick_account: bool,
    submit_email: bool,
    submit_password: bool,
    stay_signed_in: bool,
}

/// Script de remplissage de la page `login` : sa fonction ([`FILL_FUNCTION`] ou
/// [`MICROSOFT_FILL_FUNCTION`]) appelée avec ses hôtes et les identifiants encodés en JSON.
/// `<`, `>`, `&`, U+2028 et U+2029 sont aussi échappés (`\uXXXX`), au cas où le texte finirait
/// dans du HTML ou un ancien moteur JavaScript.
pub fn fill_script(
    credentials: &SsoCredentials,
    login: LoginPage,
    plan: Plan,
) -> AppResult<String> {
    let config = serde_json::to_string(&ScriptConfig {
        hosts: login.hosts(),
        email: &credentials.email,
        password: &credentials.password,
        pick_account: plan.pick_account,
        submit_email: plan.submit_email,
        submit_password: plan.submit_password,
        stay_signed_in: plan.stay_signed_in,
    })?;
    let mut escaped = String::with_capacity(config.len());
    for c in config.chars() {
        match c {
            '<' => escaped.push_str("\\u003c"),
            '>' => escaped.push_str("\\u003e"),
            '&' => escaped.push_str("\\u0026"),
            '\u{2028}' => escaped.push_str("\\u2028"),
            '\u{2029}' => escaped.push_str("\\u2029"),
            c => escaped.push(c),
        }
    }
    Ok(format!("({})({escaped})", login.function()))
}

// ---------------------------------------------------------------------------
// Chargement des pages
// ---------------------------------------------------------------------------

/// Appelé par `on_page_load` (thread principal) : suit les connexions et lance le remplissage
/// sur les pages de connexion.
pub fn on_page_load<R: Runtime>(
    app: &AppHandle<R>,
    webview: Webview<R>,
    site: &SiteId,
    event: PageLoadEvent,
    url: &Url,
) {
    let Some(state) = app.try_state::<PortalState>() else {
        return;
    };
    let ticket = match event {
        PageLoadEvent::Started => {
            state.sso().page_started(site);
            return;
        }
        PageLoadEvent::Finished => {
            state
                .sso()
                .page_finished(site, login_page(site, url), Instant::now())
        }
    };
    if let Some(ticket) = ticket {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { autofill(app, webview, ticket).await });
    }
}

async fn autofill<R: Runtime>(app: AppHandle<R>, webview: Webview<R>, mut ticket: Ticket) {
    let site = ticket.site.clone();
    let login = ticket.login;
    let credentials = match tauri::async_runtime::spawn_blocking(load).await {
        Ok(Ok(Some(credentials))) => credentials,
        Ok(Ok(None)) => return,
        Ok(Err(err)) => {
            log::warn!("site intégré {site} : identifiants YNOV illisibles : {err}");
            return;
        }
        Err(err) => {
            log::warn!("site intégré {site} : lecture des identifiants YNOV impossible : {err}");
            return;
        }
    };

    let state = app.state::<PortalState>();
    loop {
        let script = match fill_script(&credentials, login, ticket.plan) {
            Ok(script) => script,
            Err(err) => {
                log::warn!("site intégré {site} : script de connexion impossible : {err}");
                return;
            }
        };
        let started = Instant::now();
        let result = loop {
            if !state.sso().is_current(&ticket) {
                return;
            }
            let result = run_script(&webview, &script).await;
            if result != Some(ScriptResult::Wait) {
                break result;
            }
            if started.elapsed() + POLL_INTERVAL > POLL_BUDGET {
                log::debug!("site intégré {site} : rien à remplir sur la connexion {login}");
                return;
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        };
        let now = Instant::now();
        state.sso().record(&ticket, result, now);
        log::info!("site intégré {site} : connexion {login} automatique : {result:?}");

        // Page Microsoft : le mot de passe s'affiche dans la même page, sans nouveau chargement.
        if !result.is_some_and(|result| result.continues_on_same_page(login)) {
            return;
        }
        let Some(next) = state.sso().replan(&ticket, now) else {
            return;
        };
        ticket = next;
        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

/// Exécute le script dans la page et attend son résultat (`None` : pas de réponse).
async fn run_script<R: Runtime>(webview: &Webview<R>, script: &str) -> Option<ScriptResult> {
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    if let Err(err) = webview.eval_with_callback(script, move |raw| {
        let _ = sender.send(raw);
    }) {
        log::warn!("connexion automatique : script non exécuté : {err}");
        return None;
    }
    match tokio::time::timeout(EVAL_TIMEOUT, receiver.recv()).await {
        Ok(Some(raw)) => Some(ScriptResult::parse(&raw)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site_id(id: &str) -> SiteId {
        SiteId::parse(id).unwrap()
    }

    fn url(raw: &str) -> Url {
        Url::parse(raw).unwrap()
    }

    fn credentials(email: &str, password: &str) -> SsoCredentials {
        SsoCredentials {
            email: email.into(),
            password: password.into(),
        }
    }

    /// Plan d'une page du CAS YNOV.
    const fn cas(submit_email: bool, submit_password: bool) -> Plan {
        Plan {
            pick_account: false,
            submit_email,
            submit_password,
            stay_signed_in: false,
        }
    }

    /// Plan d'une page Microsoft.
    const fn microsoft(
        pick_account: bool,
        submit_email: bool,
        submit_password: bool,
        stay_signed_in: bool,
    ) -> Plan {
        Plan {
            pick_account,
            submit_email,
            submit_password,
            stay_signed_in,
        }
    }

    const ALL_STEPS: Plan = cas(true, true);
    const ALL_MICROSOFT_STEPS: Plan = microsoft(true, true, true, true);
    const NOTHING: Plan = microsoft(false, false, false, false);

    const YNOV: Option<LoginPage> = Some(LoginPage::Ynov);
    const MICROSOFT: Option<LoginPage> = Some(LoginPage::Microsoft);

    #[test]
    fn only_https_pages_of_the_sso_host_are_allowed() {
        for allowed in [
            "https://sso.ynov.com/login?service=https%3A%2F%2Fextranet.ynov.com%2Flogin",
            "https://SSO.Ynov.com/login",
            "https://sso.ynov.com:443/login",
        ] {
            assert!(is_sso_page(&url(allowed)), "{allowed}");
        }
        for rejected in [
            "http://sso.ynov.com/login",
            "https://sso.ynov.com.evil.com/login",
            "https://evil.com/sso.ynov.com",
            "https://evil.com/?next=https://sso.ynov.com/login",
            "https://sso.ynov.com@evil.com/login",
            "https://user@sso.ynov.com/login",
            "https://sso.ynov.com:8443/login",
            "https://sso.ynov.com./login",
            "https://evilsso.ynov.com/login",
            "https://extranet.ynov.com/",
            "https://ynov.com/",
            "file:///sso.ynov.com/login",
        ] {
            assert!(!is_sso_page(&url(rejected)), "{rejected}");
        }
    }

    #[test]
    fn only_https_pages_of_the_microsoft_login_hosts_are_allowed() {
        for allowed in [
            "https://login.microsoftonline.com/common/oauth2/v2.0/authorize?client_id=x&login_hint=a%40ynov.com",
            "https://login.microsoftonline.com/common/login",
            "https://login.microsoftonline.com/kmsi",
            "https://LOGIN.MicrosoftOnline.com/38e72bba-3c22-4382-9323-ac1612931297/saml2",
            "https://login.microsoftonline.com:443/common/login",
            "https://login.microsoft.com/common/oauth2/authorize",
        ] {
            assert!(is_microsoft_login_page(&url(allowed)), "{allowed}");
        }
        for rejected in [
            "http://login.microsoftonline.com/common/login",
            "http://login.microsoftonline.com:443/common/login",
            "https://login.microsoftonline.com.evil.com/common/login",
            "https://login.microsoftonline.com-evil.com/",
            "https://evil.com/login.microsoftonline.com",
            "https://evil.com/?next=https://login.microsoftonline.com/common/login",
            "https://login.microsoftonline.com@evil.com/common/login",
            "https://user@login.microsoftonline.com/common/login",
            "https://user:secret@login.microsoftonline.com/common/login",
            "https://login.microsoftonline.com:8443/common/login",
            "https://login.microsoftonline.com./common/login",
            "https://evillogin.microsoftonline.com/",
            "https://evil.login.microsoftonline.com/",
            "https://login-microsoftonline.com/",
            "https://login.microsoftonline.co/",
            "https://microsoftonline.com/",
            "https://login.microsoft.com.evil.com/",
            // Comptes personnels, ancien nom ou applications : jamais.
            "https://login.live.com/login.srf",
            "https://login.windows.net/common/oauth2/authorize",
            "https://outlook.office.com/mail/",
            "https://teams.microsoft.com/v2/",
            "https://www.office.com/launch/onedrive",
            "https://sso.ynov.com/login",
            "file:///login.microsoftonline.com/common/login",
            "https://20.190.160.1/common/login",
        ] {
            assert!(!is_microsoft_login_page(&url(rejected)), "{rejected}");
        }
    }

    #[test]
    fn microsoft_login_is_only_filled_for_mail_teams_and_onedrive() {
        let microsoft_login =
            url("https://login.microsoftonline.com/common/oauth2/v2.0/authorize?client_id=x");
        let cas_login = url("https://sso.ynov.com/login");
        for site in ["mail", "teams", "onedrive"] {
            assert_eq!(
                login_page(&site_id(site), &microsoft_login),
                MICROSOFT,
                "{site}"
            );
            assert_eq!(login_page(&site_id(site), &cas_login), YNOV, "{site}");
        }
        for site in ["extranet", "hyperplanning", "custom-wiki", "support"] {
            assert_eq!(login_page(&site_id(site), &microsoft_login), None, "{site}");
            assert_eq!(login_page(&site_id(site), &cas_login), YNOV, "{site}");
        }
        let mail = site_id("mail");
        assert_eq!(
            login_page(&mail, &url("https://outlook.office.com/mail/")),
            None
        );
        // Déconnexion : la liste des comptes sert à se déconnecter, rien n'y est fait.
        for sign_out in [
            "https://login.microsoftonline.com/common/oauth2/v2.0/logout?post_logout_redirect_uri=x",
            "https://login.microsoftonline.com/common/oauth2/Logout",
            "https://login.microsoftonline.com/common/wsfederation?wa=wsignout1.0",
        ] {
            assert_eq!(login_page(&mail, &url(sign_out)), None, "{sign_out}");
        }
    }

    /// Configuration JSON passée à la fonction du script, telle qu'écrite dans le script.
    fn config_text(script: &str, login: LoginPage) -> &str {
        script
            .strip_prefix(&format!("({})(", login.function()))
            .and_then(|rest| rest.strip_suffix(')'))
            .expect("forme du script")
    }

    fn config_of(script: &str, login: LoginPage) -> serde_json::Value {
        serde_json::from_str(config_text(script, login)).unwrap()
    }

    #[test]
    fn script_encodes_credentials_as_json() {
        let password = "a\"b'c\\d</script><!--\n\u{2028}\u{2029}é😀`${x}`";
        let email = "jeanne.o'neil+\"test\"@ynov.com";
        for (login, hosts) in [
            (LoginPage::Ynov, serde_json::json!(["sso.ynov.com"])),
            (
                LoginPage::Microsoft,
                serde_json::json!(["login.microsoftonline.com", "login.microsoft.com"]),
            ),
        ] {
            let script =
                fill_script(&credentials(email, password), login, ALL_MICROSOFT_STEPS).unwrap();

            let config = config_text(&script, login);
            assert!(!config.contains("</script"), "{config}");
            assert!(!config.contains('<') && !config.contains('>'));
            assert!(!config.contains('\u{2028}') && !config.contains('\u{2029}'));
            assert!(!config.contains('\n'));
            assert!(config.contains(r#"a\"b'c\\d"#));

            let decoded = config_of(&script, login);
            assert_eq!(decoded["password"], password);
            assert_eq!(decoded["email"], email);
            assert_eq!(decoded["hosts"], hosts);
            assert_eq!(decoded["pickAccount"], true);
            assert_eq!(decoded["submitEmail"], true);
            assert_eq!(decoded["submitPassword"], true);
            assert_eq!(decoded["staySignedIn"], true);
        }

        let partial = fill_script(
            &credentials("a@ynov.com", "x"),
            LoginPage::Ynov,
            cas(false, false),
        )
        .unwrap();
        let decoded = config_of(&partial, LoginPage::Ynov);
        assert_eq!(decoded["submitEmail"], false);
        assert_eq!(decoded["submitPassword"], false);
        assert_eq!(decoded["pickAccount"], false);
        assert_eq!(decoded["staySignedIn"], false);
    }

    #[test]
    fn script_results_are_parsed() {
        assert_eq!(ScriptResult::parse("\"wait\""), ScriptResult::Wait);
        assert_eq!(
            ScriptResult::parse("\"account\""),
            ScriptResult::AccountPicked
        );
        assert_eq!(
            ScriptResult::parse("\"email\""),
            ScriptResult::EmailSubmitted
        );
        assert_eq!(
            ScriptResult::parse("\"password\""),
            ScriptResult::PasswordSubmitted
        );
        assert_eq!(
            ScriptResult::parse("\"login\""),
            ScriptResult::LoginSubmitted
        );
        assert_eq!(ScriptResult::parse("\"kmsi\""), ScriptResult::StaySignedIn);
        for other in [
            "\"error\"",
            "\"filled\"",
            "\"skipped\"",
            "\"otheraccount\"",
            "\"signout\"",
            "\"offsite\"",
            "\"failed\"",
            "null",
            "{}",
            "",
        ] {
            assert_eq!(ScriptResult::parse(other), ScriptResult::Stopped, "{other}");
        }
    }

    #[test]
    fn only_microsoft_account_and_email_steps_continue_on_the_same_page() {
        use ScriptResult::*;
        for result in [AccountPicked, EmailSubmitted] {
            assert!(result.continues_on_same_page(LoginPage::Microsoft));
            assert!(!result.continues_on_same_page(LoginPage::Ynov));
        }
        for result in [
            Wait,
            PasswordSubmitted,
            LoginSubmitted,
            StaySignedIn,
            Stopped,
        ] {
            assert!(!result.continues_on_same_page(LoginPage::Microsoft));
            assert!(!result.continues_on_same_page(LoginPage::Ynov));
        }
    }

    #[test]
    fn each_step_is_submitted_once_per_flow() {
        let site = &site_id("extranet");
        let mut flows = SsoFlows::default();
        let now = Instant::now();

        // Page d'accueil puis page de l'adresse e-mail.
        assert_eq!(flows.page_finished(site, None, now), None);
        flows.page_started(site);
        let email_page = flows.page_finished(site, YNOV, now).unwrap();
        assert_eq!(email_page.login, LoginPage::Ynov);
        assert_eq!(email_page.plan, ALL_STEPS);
        assert!(flows.is_current(&email_page));
        flows.record(&email_page, Some(ScriptResult::EmailSubmitted), now);

        // Page du mot de passe : seul le mot de passe peut encore être validé.
        flows.page_started(site);
        assert!(!flows.is_current(&email_page));
        let password_page = flows.page_finished(site, YNOV, now).unwrap();
        assert_eq!(password_page.plan, cas(false, true));
        flows.record(&password_page, Some(ScriptResult::PasswordSubmitted), now);

        // Mot de passe refusé : la page revient, rien n'est validé (l'utilisateur saisit).
        flows.page_started(site);
        let again = flows.page_finished(site, YNOV, now).unwrap();
        assert_eq!(again.plan, cas(false, false));

        // L'autre site a sa propre connexion.
        let other = flows
            .page_finished(&site_id("hyperplanning"), YNOV, now)
            .unwrap();
        assert_eq!(other.plan, ALL_STEPS);
    }

    #[test]
    fn leaving_the_sso_host_starts_a_new_flow_after_the_cooldown() {
        let site = &site_id("hyperplanning");
        let mut flows = SsoFlows::default();
        let start = Instant::now();

        let login = flows.page_finished(site, YNOV, start).unwrap();
        flows.record(&login, Some(ScriptResult::LoginSubmitted), start);
        assert_eq!(
            flows.page_finished(site, YNOV, start).unwrap().plan,
            cas(false, false)
        );

        // Connecté : le site quitte la page de connexion.
        assert_eq!(flows.page_finished(site, None, start), None);
        // Un résultat tardif de l'ancienne connexion est ignoré.
        flows.record(&login, Some(ScriptResult::EmailSubmitted), start);

        // Retour immédiat sur la page de connexion : l'e-mail peut être validé, pas le mot de
        // passe (filet contre une boucle de redirections).
        let soon = start + Duration::from_secs(5);
        assert_eq!(
            flows.page_finished(site, YNOV, soon).unwrap().plan,
            cas(true, false)
        );
        flows.page_finished(site, None, soon);

        // Plus tard (session expirée) : nouvelle connexion complète.
        let later = start + PASSWORD_COOLDOWN;
        assert_eq!(
            flows.page_finished(site, YNOV, later).unwrap().plan,
            ALL_STEPS
        );
    }

    #[test]
    fn errors_and_missing_answers_stop_the_flow_safely() {
        let site = &site_id("extranet");
        let mut flows = SsoFlows::default();
        let now = Instant::now();

        // Erreur du CAS : rien n'est compté, la page suivante peut encore être remplie.
        let page = flows.page_finished(site, YNOV, now).unwrap();
        flows.record(&page, Some(ScriptResult::Stopped), now);
        let page = flows.page_finished(site, YNOV, now).unwrap();
        assert_eq!(page.plan, ALL_STEPS);

        // Script sans réponse : tout ce qui était autorisé est compté comme envoyé.
        flows.record(&page, None, now);
        assert_eq!(
            flows.page_finished(site, YNOV, now).unwrap().plan,
            cas(false, false)
        );

        // Côté Microsoft aussi, étapes et filet compris.
        let teams = &site_id("teams");
        let page = flows.page_finished(teams, MICROSOFT, now).unwrap();
        assert_eq!(page.plan, ALL_MICROSOFT_STEPS);
        flows.record(&page, None, now);
        assert_eq!(
            flows.page_finished(teams, MICROSOFT, now).unwrap().plan,
            NOTHING
        );
        flows.page_finished(teams, None, now);
        assert_eq!(
            flows
                .page_finished(teams, MICROSOFT, now + Duration::from_secs(5))
                .unwrap()
                .plan,
            microsoft(false, true, false, true)
        );
    }

    #[test]
    fn microsoft_sign_in_goes_from_email_to_password_on_the_same_page_then_stays_signed_in() {
        let site = &site_id("mail");
        let mut flows = SsoFlows::default();
        let now = Instant::now();

        // Outlook renvoie vers la connexion Microsoft : adresse e-mail.
        assert_eq!(flows.page_finished(site, None, now), None);
        flows.page_started(site);
        let page = flows.page_finished(site, MICROSOFT, now).unwrap();
        assert_eq!(page.login, LoginPage::Microsoft);
        assert_eq!(page.plan, ALL_MICROSOFT_STEPS);
        flows.record(&page, Some(ScriptResult::EmailSubmitted), now);

        // Le mot de passe s'affiche sans nouveau chargement : même page, plan restant.
        let same_page = flows.replan(&page, now).unwrap();
        assert!(flows.is_current(&same_page));
        assert_eq!(same_page.plan, microsoft(true, false, true, true));
        flows.record(&same_page, Some(ScriptResult::PasswordSubmitted), now);

        // Envoi du mot de passe : nouvelle page, « Rester connecté ? ».
        flows.page_started(site);
        assert_eq!(flows.replan(&same_page, now), None);
        let kmsi = flows.page_finished(site, MICROSOFT, now).unwrap();
        assert_eq!(kmsi.plan, microsoft(true, false, false, true));
        flows.record(&kmsi, Some(ScriptResult::StaySignedIn), now);

        // Une page de connexion de plus dans la même connexion : plus rien à valider, sauf le
        // choix du compte (jamais fait ici).
        flows.page_started(site);
        let extra = flows.page_finished(site, MICROSOFT, now).unwrap();
        assert_eq!(extra.plan, microsoft(true, false, false, false));

        // Connecté : retour sur Outlook, la connexion est terminée.
        assert_eq!(flows.page_finished(site, None, now), None);
    }

    #[test]
    fn a_refused_microsoft_password_is_never_sent_again() {
        let site = &site_id("onedrive");
        let mut flows = SsoFlows::default();
        let now = Instant::now();

        let page = flows.page_finished(site, MICROSOFT, now).unwrap();
        flows.record(&page, Some(ScriptResult::EmailSubmitted), now);
        let page = flows.replan(&page, now).unwrap();
        flows.record(&page, Some(ScriptResult::PasswordSubmitted), now);

        // Microsoft réaffiche la page du mot de passe avec une erreur.
        flows.page_started(site);
        let refused = flows.page_finished(site, MICROSOFT, now).unwrap();
        assert!(!refused.plan.submit_password && !refused.plan.submit_email);
        flows.record(&refused, Some(ScriptResult::Stopped), now);

        // Même en revenant aussitôt par une autre page : pas avant le délai.
        flows.page_finished(site, None, now);
        let soon = now + Duration::from_secs(30);
        let retry = flows.page_finished(site, MICROSOFT, soon).unwrap();
        assert_eq!(retry.plan, microsoft(true, true, false, true));
        flows.page_finished(site, None, soon);
        let later = now + PASSWORD_COOLDOWN;
        assert_eq!(
            flows.page_finished(site, MICROSOFT, later).unwrap().plan,
            ALL_MICROSOFT_STEPS
        );
    }

    #[test]
    fn the_account_picker_is_answered_once_then_after_the_cooldown() {
        let site = &site_id("teams");
        let mut flows = SsoFlows::default();
        let now = Instant::now();

        // Liste des comptes : le compte enregistré est choisi, puis le mot de passe demandé
        // dans la même page (session expirée).
        let picker = flows.page_finished(site, MICROSOFT, now).unwrap();
        assert!(picker.plan.pick_account);
        flows.record(&picker, Some(ScriptResult::AccountPicked), now);
        let password = flows.replan(&picker, now).unwrap();
        assert_eq!(password.plan, microsoft(false, true, true, true));

        // La liste revient (boucle de redirections) : plus de choix automatique.
        flows.page_finished(site, None, now);
        let soon = now + Duration::from_secs(10);
        assert!(
            !flows
                .page_finished(site, MICROSOFT, soon)
                .unwrap()
                .plan
                .pick_account
        );
        flows.page_finished(site, None, soon);
        assert!(
            flows
                .page_finished(site, MICROSOFT, now + PASSWORD_COOLDOWN)
                .unwrap()
                .plan
                .pick_account
        );
    }

    #[test]
    fn a_federated_microsoft_sign_in_hands_over_to_the_cas() {
        // Si le domaine passait à une connexion fédérée : Microsoft (adresse) → CAS YNOV
        // (adresse puis mot de passe) → Microsoft (« Rester connecté ? »), une seule connexion.
        let site = &site_id("mail");
        let mut flows = SsoFlows::default();
        let now = Instant::now();

        let microsoft_email = flows.page_finished(site, MICROSOFT, now).unwrap();
        flows.record(&microsoft_email, Some(ScriptResult::EmailSubmitted), now);

        flows.page_started(site);
        let cas_email = flows.page_finished(site, YNOV, now).unwrap();
        // Chaque page de connexion a ses étapes : l'adresse du CAS reste à valider.
        assert_eq!(cas_email.plan, ALL_STEPS);
        flows.record(&cas_email, Some(ScriptResult::LoginSubmitted), now);

        flows.page_started(site);
        let back = flows.page_finished(site, MICROSOFT, now).unwrap();
        // Le mot de passe vient d'être envoyé (au CAS) : pas de second envoi à Microsoft.
        assert_eq!(back.plan, microsoft(true, false, false, true));
        assert_eq!(back.flow, microsoft_email.flow);
    }

    #[test]
    fn saving_keeps_the_password_when_left_blank() {
        let saved = merge(None, "  jeanne.dupont@ynov.com ", "s3cr3t").unwrap();
        assert_eq!(saved, credentials("jeanne.dupont@ynov.com", "s3cr3t"));

        let updated = merge(Some(saved.clone()), "j.dupont@ynov.com", "").unwrap();
        assert_eq!(updated, credentials("j.dupont@ynov.com", "s3cr3t"));

        // Le mot de passe n'est pas rogné : les espaces en font partie.
        let spaced = merge(Some(saved), "j.dupont@ynov.com", " a b ").unwrap();
        assert_eq!(spaced.password, " a b ");

        assert_eq!(
            merge(None, "j.dupont@ynov.com", "").unwrap_err().kind(),
            "invalidInput"
        );
        for email in ["", "   ", "jdupont", "@ynov.com", "j dupont@ynov.com", "j@"] {
            assert_eq!(
                merge(None, email, "x").unwrap_err().kind(),
                "invalidInput",
                "{email:?}"
            );
        }
        let long = "x".repeat(MAX_PASSWORD_CHARS + 1);
        assert!(merge(None, "j@ynov.com", &long).is_err());
    }

    #[test]
    fn longest_credentials_fit_in_the_credential_manager() {
        // Pire cas : chaque caractère échappé (`\"`) ou hors du plan de base (2 unités UTF-16).
        let worst = credentials(
            &"\"".repeat(MAX_EMAIL_CHARS),
            &"\"".repeat(MAX_PASSWORD_CHARS),
        );
        let json = serde_json::to_string(&worst).unwrap();
        assert!(json.encode_utf16().count() * 2 <= 2560, "{}", json.len());
    }

    #[test]
    fn status_and_debug_never_contain_the_password() {
        let saved = credentials("jeanne.dupont@ynov.com", "s3cr3t-P@ss");
        let status = status_of(Some(&saved));
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&json).unwrap(),
            serde_json::json!({ "email": "jeanne.dupont@ynov.com", "hasPassword": true })
        );
        assert!(!json.contains("s3cr3t"));
        assert!(!format!("{saved:?}").contains("s3cr3t"));

        assert_eq!(
            serde_json::to_value(status_of(None)).unwrap(),
            serde_json::json!({ "email": null, "hasPassword": false })
        );
    }
}
