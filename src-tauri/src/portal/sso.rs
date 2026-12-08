//! Remplissage automatique de la connexion YNOV (CAS `sso.ynov.com`) dans les sites intégrés.
//!
//! Quand un site intégré (extranet, Hyperplanning, messagerie, site ajouté…) renvoie vers la
//! page de connexion YNOV, Ynov Desktop saisit l'adresse e-mail puis le mot de passe enregistrés
//! dans **Paramètres → Compte YNOV** et valide chaque étape (« Continuer »). Chaque site suit sa
//! propre connexion ([`SsoFlows`], par identifiant de site).
//!
//! Sécurité :
//! - les identifiants vivent dans le coffre de secrets ([`SECRET_KEY`]) : jamais en base, dans
//!   les journaux ni envoyés au frontend ([`YnovSsoStatus`] ne contient pas le mot de passe) ;
//! - ils ne sont injectés que dans une page `https` dont l'hôte figure exactement dans
//!   [`SSO_HOSTS`] ([`is_sso_page`]), par `eval` après la fin du chargement ; le script revérifie
//!   l'adresse de la page avant de toucher au formulaire (la page a pu changer entre-temps) ;
//! - les valeurs sont encodées par `serde_json` ([`fill_script`]), jamais concaténées brutes ;
//! - pas de boucle : chaque étape n'est validée qu'une fois par connexion ([`SsoFlows`]), un
//!   message d'erreur du CAS arrête tout, et le mot de passe n'est pas renvoyé automatiquement
//!   plus d'une fois toutes les [`PASSWORD_COOLDOWN`], même d'une connexion à l'autre.
//!
//! Le script est relancé toutes les [`POLL_INTERVAL`] (au plus [`POLL_BUDGET`]) tant que les
//! champs ne sont pas affichés, et indique ce qu'il a fait ([`ScriptResult`]) : c'est ainsi que
//! l'état de la connexion est tenu côté Rust.

use std::collections::HashMap;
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

/// Seuls hôtes où les identifiants sont injectés (comparaison exacte, en `https`).
pub const SSO_HOSTS: &[&str] = &["sso.ynov.com"];

/// Intervalle entre deux recherches des champs de connexion.
const POLL_INTERVAL: Duration = Duration::from_millis(300);
/// Durée maximale de recherche des champs après le chargement d'une page.
const POLL_BUDGET: Duration = Duration::from_secs(10);
/// Attente maximale du résultat d'un script.
const EVAL_TIMEOUT: Duration = Duration::from_secs(2);
/// Délai minimal entre deux envois automatiques du mot de passe dans un même site, même
/// d'une connexion à l'autre : filet contre une boucle de redirections.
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
// Page de connexion
// ---------------------------------------------------------------------------

/// `true` si `url` est une page de connexion YNOV : `https`, port par défaut, sans
/// identifiants dans l'adresse, hôte exactement dans [`SSO_HOSTS`].
pub fn is_sso_page(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|host| SSO_HOSTS.contains(&host))
}

/// Ce que le script a le droit de faire sur la page chargée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// Valider l'étape de l'adresse e-mail (elle est remplie dans tous les cas).
    pub submit_email: bool,
    /// Remplir et valider le mot de passe.
    pub submit_password: bool,
}

/// Remplissage autorisé pour une page de connexion chargée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub site: SiteId,
    flow: u64,
    page: u64,
    pub plan: Plan,
}

/// Résultat d'un passage du script (voir [`FILL_FUNCTION`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptResult {
    /// Aucun champ affiché pour l'instant : réessayer.
    Wait,
    /// Adresse e-mail remplie et validée.
    EmailSubmitted,
    /// Mot de passe rempli et validé (page du mot de passe seule).
    PasswordSubmitted,
    /// Adresse e-mail et mot de passe remplis et validés ensemble.
    LoginSubmitted,
    /// Rien n'a été validé (erreur du CAS affichée, étape déjà faite, autre page…) : arrêt.
    Stopped,
}

impl ScriptResult {
    /// Lit la valeur renvoyée par `eval_with_callback` (chaîne JSON).
    pub fn parse(raw: &str) -> Self {
        let value = serde_json::from_str::<String>(raw).unwrap_or_else(|_| raw.trim().to_owned());
        match value.as_str() {
            "wait" => Self::Wait,
            "email" => Self::EmailSubmitted,
            "password" => Self::PasswordSubmitted,
            "login" => Self::LoginSubmitted,
            _ => Self::Stopped,
        }
    }
}

#[derive(Debug, Default)]
struct Flow {
    /// Connexion en cours : change quand le site quitte la page de connexion.
    id: u64,
    /// Page affichée : change à chaque chargement (un remplissage en attente s'arrête).
    page: u64,
    on_sso: bool,
    email_submitted: bool,
    password_submitted: bool,
    last_password_submit: Option<Instant>,
}

/// État des connexions YNOV de chaque site, dans [`PortalState`].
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

    /// Fin du chargement d'une page. Hors de la page de connexion, la connexion en cours est
    /// terminée ; sur la page de connexion, renvoie ce que le script peut y faire.
    pub fn page_finished(&mut self, site: &SiteId, on_sso: bool, now: Instant) -> Option<Ticket> {
        let flow = self.flows.entry(site.clone()).or_default();
        flow.page += 1;
        if !on_sso {
            if flow.on_sso {
                flow.on_sso = false;
                flow.id += 1;
                flow.email_submitted = false;
                flow.password_submitted = false;
            }
            return None;
        }
        flow.on_sso = true;
        let cooled_down = match flow.last_password_submit {
            Some(last) => now.saturating_duration_since(last) >= PASSWORD_COOLDOWN,
            None => true,
        };
        Some(Ticket {
            site: site.clone(),
            flow: flow.id,
            page: flow.page,
            plan: Plan {
                submit_email: !flow.email_submitted,
                submit_password: !flow.password_submitted && cooled_down,
            },
        })
    }

    /// `true` tant que la page du ticket est toujours affichée.
    pub fn is_current(&self, ticket: &Ticket) -> bool {
        self.flows
            .get(&ticket.site)
            .is_some_and(|flow| flow.page == ticket.page)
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
        let (email, password) = match result {
            Some(ScriptResult::EmailSubmitted) => (true, false),
            Some(ScriptResult::PasswordSubmitted) => (false, true),
            Some(ScriptResult::LoginSubmitted) => (true, true),
            Some(ScriptResult::Wait | ScriptResult::Stopped) => (false, false),
            None => (ticket.plan.submit_email, ticket.plan.submit_password),
        };
        flow.email_submitted |= email;
        if password {
            flow.password_submitted = true;
            flow.last_password_submit = Some(now);
        }
    }
}

// ---------------------------------------------------------------------------
// Script injecté
// ---------------------------------------------------------------------------

/// Fonction exécutée dans la page de connexion, appelée avec la configuration encodée par
/// [`fill_script`]. Elle renvoie `wait`, `email`, `password`, `login` ou un autre mot (arrêt).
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScriptConfig<'a> {
    hosts: &'a [&'a str],
    email: &'a str,
    password: &'a str,
    submit_email: bool,
    submit_password: bool,
}

/// Script de remplissage : [`FILL_FUNCTION`] appelée avec les identifiants encodés en JSON.
/// `<`, `>`, `&`, U+2028 et U+2029 sont aussi échappés (`\uXXXX`), au cas où le texte finirait
/// dans du HTML ou un ancien moteur JavaScript.
pub fn fill_script(credentials: &SsoCredentials, plan: Plan) -> AppResult<String> {
    let config = serde_json::to_string(&ScriptConfig {
        hosts: SSO_HOSTS,
        email: &credentials.email,
        password: &credentials.password,
        submit_email: plan.submit_email,
        submit_password: plan.submit_password,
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
    Ok(format!("({FILL_FUNCTION})({escaped})"))
}

// ---------------------------------------------------------------------------
// Chargement des pages
// ---------------------------------------------------------------------------

/// Appelé par `on_page_load` (thread principal) : suit les connexions et lance le remplissage
/// sur la page de connexion.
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
                .page_finished(site, is_sso_page(url), Instant::now())
        }
    };
    if let Some(ticket) = ticket {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { autofill(app, webview, ticket).await });
    }
}

async fn autofill<R: Runtime>(app: AppHandle<R>, webview: Webview<R>, ticket: Ticket) {
    let site = ticket.site.clone();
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
    let script = match fill_script(&credentials, ticket.plan) {
        Ok(script) => script,
        Err(err) => {
            log::warn!("site intégré {site} : script de connexion impossible : {err}");
            return;
        }
    };
    drop(credentials);

    let state = app.state::<PortalState>();
    let started = Instant::now();
    loop {
        if !state.sso().is_current(&ticket) {
            return;
        }
        let result = run_script(&webview, &script).await;
        if result != Some(ScriptResult::Wait) {
            state.sso().record(&ticket, result, Instant::now());
            log::info!("site intégré {site} : connexion YNOV automatique : {result:?}");
            return;
        }
        if started.elapsed() + POLL_INTERVAL > POLL_BUDGET {
            log::debug!("site intégré {site} : champs de connexion YNOV introuvables");
            return;
        }
        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

/// Exécute le script dans la page et attend son résultat (`None` : pas de réponse).
async fn run_script<R: Runtime>(webview: &Webview<R>, script: &str) -> Option<ScriptResult> {
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    if let Err(err) = webview.eval_with_callback(script, move |raw| {
        let _ = sender.send(raw);
    }) {
        log::warn!("connexion YNOV automatique : script non exécuté : {err}");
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

    const ALL_STEPS: Plan = Plan {
        submit_email: true,
        submit_password: true,
    };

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

    /// Configuration JSON passée à la fonction du script, telle qu'écrite dans le script.
    fn config_text(script: &str) -> &str {
        script
            .strip_prefix(&format!("({FILL_FUNCTION})("))
            .and_then(|rest| rest.strip_suffix(')'))
            .expect("forme du script")
    }

    fn config_of(script: &str) -> serde_json::Value {
        serde_json::from_str(config_text(script)).unwrap()
    }

    #[test]
    fn script_encodes_credentials_as_json() {
        let password = "a\"b'c\\d</script><!--\n\u{2028}\u{2029}é😀`${x}`";
        let email = "jeanne.o'neil+\"test\"@ynov.com";
        let script = fill_script(&credentials(email, password), ALL_STEPS).unwrap();

        let config = config_text(&script);
        assert!(!config.contains("</script"), "{config}");
        assert!(!config.contains('<') && !config.contains('>'));
        assert!(!config.contains('\u{2028}') && !config.contains('\u{2029}'));
        assert!(!config.contains('\n'));
        assert!(config.contains(r#"a\"b'c\\d"#));

        let decoded = config_of(&script);
        assert_eq!(decoded["password"], password);
        assert_eq!(decoded["email"], email);
        assert_eq!(decoded["hosts"], serde_json::json!(["sso.ynov.com"]));
        assert_eq!(decoded["submitEmail"], true);
        assert_eq!(decoded["submitPassword"], true);

        let partial = fill_script(
            &credentials("a@ynov.com", "x"),
            Plan {
                submit_email: false,
                submit_password: false,
            },
        )
        .unwrap();
        let decoded = config_of(&partial);
        assert_eq!(decoded["submitEmail"], false);
        assert_eq!(decoded["submitPassword"], false);
    }

    #[test]
    fn script_results_are_parsed() {
        assert_eq!(ScriptResult::parse("\"wait\""), ScriptResult::Wait);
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
        for other in ["\"error\"", "\"filled\"", "\"offsite\"", "null", "{}", ""] {
            assert_eq!(ScriptResult::parse(other), ScriptResult::Stopped, "{other}");
        }
    }

    #[test]
    fn each_step_is_submitted_once_per_flow() {
        let site = &site_id("extranet");
        let mut flows = SsoFlows::default();
        let now = Instant::now();

        // Page d'accueil puis page de l'adresse e-mail.
        assert_eq!(flows.page_finished(site, false, now), None);
        flows.page_started(site);
        let email_page = flows.page_finished(site, true, now).unwrap();
        assert_eq!(email_page.plan, ALL_STEPS);
        assert!(flows.is_current(&email_page));
        flows.record(&email_page, Some(ScriptResult::EmailSubmitted), now);

        // Page du mot de passe : seul le mot de passe peut encore être validé.
        flows.page_started(site);
        assert!(!flows.is_current(&email_page));
        let password_page = flows.page_finished(site, true, now).unwrap();
        assert_eq!(
            password_page.plan,
            Plan {
                submit_email: false,
                submit_password: true
            }
        );
        flows.record(&password_page, Some(ScriptResult::PasswordSubmitted), now);

        // Mot de passe refusé : la page revient, rien n'est validé (l'utilisateur saisit).
        flows.page_started(site);
        let again = flows.page_finished(site, true, now).unwrap();
        assert_eq!(
            again.plan,
            Plan {
                submit_email: false,
                submit_password: false
            }
        );

        // L'autre site a sa propre connexion.
        let other = flows
            .page_finished(&site_id("hyperplanning"), true, now)
            .unwrap();
        assert_eq!(other.plan, ALL_STEPS);
    }

    #[test]
    fn leaving_the_sso_host_starts_a_new_flow_after_the_cooldown() {
        let site = &site_id("hyperplanning");
        let mut flows = SsoFlows::default();
        let start = Instant::now();

        let login = flows.page_finished(site, true, start).unwrap();
        flows.record(&login, Some(ScriptResult::LoginSubmitted), start);
        assert_eq!(
            flows.page_finished(site, true, start).unwrap().plan,
            Plan {
                submit_email: false,
                submit_password: false
            }
        );

        // Connecté : le site quitte la page de connexion.
        assert_eq!(flows.page_finished(site, false, start), None);
        // Un résultat tardif de l'ancienne connexion est ignoré.
        flows.record(&login, Some(ScriptResult::EmailSubmitted), start);

        // Retour immédiat sur la page de connexion : l'e-mail peut être validé, pas le mot de
        // passe (filet contre une boucle de redirections).
        let soon = start + Duration::from_secs(5);
        assert_eq!(
            flows.page_finished(site, true, soon).unwrap().plan,
            Plan {
                submit_email: true,
                submit_password: false
            }
        );
        flows.page_finished(site, false, soon);

        // Plus tard (session expirée) : nouvelle connexion complète.
        let later = start + PASSWORD_COOLDOWN;
        assert_eq!(
            flows.page_finished(site, true, later).unwrap().plan,
            ALL_STEPS
        );
    }

    #[test]
    fn errors_and_missing_answers_stop_the_flow_safely() {
        let site = &site_id("extranet");
        let mut flows = SsoFlows::default();
        let now = Instant::now();

        // Erreur du CAS : rien n'est compté, la page suivante peut encore être remplie.
        let page = flows.page_finished(site, true, now).unwrap();
        flows.record(&page, Some(ScriptResult::Stopped), now);
        let page = flows.page_finished(site, true, now).unwrap();
        assert_eq!(page.plan, ALL_STEPS);

        // Script sans réponse : tout ce qui était autorisé est compté comme envoyé.
        flows.record(&page, None, now);
        assert_eq!(
            flows.page_finished(site, true, now).unwrap().plan,
            Plan {
                submit_email: false,
                submit_password: false
            }
        );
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
