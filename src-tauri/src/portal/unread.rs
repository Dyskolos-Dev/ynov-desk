//! Messages non lus de Messagerie et Teams : pastille sur leur rubrique de la barre latérale et
//! sur l'icône de la barre des tâches.
//!
//! ## D'où vient le nombre
//!
//! Sans API (pas de jeton Microsoft Graph), le nombre est lu dans la page du site, comme l'onglet
//! d'un navigateur le montrerait :
//! - **Teams** ([`Counter::Title`]) : le titre de la page commence par le nombre de non-lus,
//!   « (2) Chat | Microsoft Teams » ; sans nombre, rien n'attend. Suivi au fil de l'eau
//!   (`on_document_title_changed`, voir `super::builder`).
//! - **Messagerie** ([`Counter::InboxFolder`]) : Outlook n'écrit pas le nombre dans son titre. Il
//!   est lu sur le dossier « Boîte de réception » de la liste des dossiers
//!   (`[data-folder-name="inbox"]`, nom interne, le même dans toutes les langues). Un « (3) » en
//!   tête du titre est aussi pris.
//!
//! Les deux sites sont relus toutes les [`POLL_INTERVAL`] par [`PROBE_SCRIPT`], qui ne renvoie que
//! le titre de la page, son hôte et le nombre affiché sur la Boîte de réception : **jamais le
//! contenu d'un message**. Le titre n'est ni gardé ni journalisé : seul le nombre l'est, en
//! mémoire. Les fonctions de lecture ([`parse_title_count`], [`parse_count`],
//! [`count_from_probe`]) sont pures et testées.
//!
//! Un nombre lu reste tant qu'une lecture ne le contredit pas : dans Outlook, sur le calendrier
//! ou avec la liste des dossiers repliée, la Boîte de réception n'est pas affichée et le dernier
//! nombre est gardé. Sur une page de connexion (pas connecté), le nombre vaut 0 : pas de
//! pastille, pas d'erreur.
//!
//! ## Webviews créées masquées au lancement
//!
//! Pour lire le nombre sans que l'étudiant ouvre le site, sa webview doit exister. Messagerie et
//! Teams sont donc **créés masqués** [`PRELOAD_DELAY`] après le lancement (ou dès
//! l'enregistrement du compte YNOV) quand :
//! - un compte YNOV est enregistré (adresse et mot de passe) : la connexion automatique
//!   (`super::sso`) les connecte sans aide ; sans compte, ils ne sont créés qu'à leur première
//!   ouverture, comme les autres sites ;
//! - leur rubrique n'est pas masquée dans **Paramètres → Barre latérale** : masquer Messagerie ou
//!   Teams est la façon d'éviter leur coût.
//!
//! Ensuite, comme tous les sites, ils ne sont jamais détruits (voir `super`).
//!
//! Coût mémoire : les sites partagent un dossier WebView2 qui lance son propre navigateur
//! (processus principal, GPU, utilitaires) : environ 125 Mo de mémoire privée, mesurés sur
//! Windows 11. Ce coût est déjà payé dès qu'un site intégré est ouvert. Chaque page ajoute un
//! processus de rendu : environ 150 à 300 Mo pour Outlook et 300 à 600 Mo pour Teams (ordres de
//! grandeur d'un onglet Edge connecté, non mesurés ici). Au total, de 0,5 à 1 Go environ quand
//! aucun site n'avait encore été ouvert.
//!
//! ## Barre des tâches
//!
//! Windows n'affiche pas de compteur sur l'icône (`set_badge_count` n'y fait rien). Le total est
//! donc dessiné dans une pastille superposée à l'icône (`set_overlay_icon`, [`super::badge`]) :
//! « 1 » à « 9 », puis « 9+ », et aucune pastille à 0. L'infobulle de l'icône de la zone de
//! notification donne le nombre exact ([`tray_tooltip`]). Windows oublie la pastille quand la
//! fenêtre quitte la barre des tâches (réduite dans la zone de notification) : elle est
//! réappliquée au retour ([`restore_taskbar_badge`]).

use std::collections::BTreeMap;
use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, Webview};
use tokio::time::MissedTickBehavior;

use super::{sso, PortalState};
use crate::models::{preset_site, PortalUnread, Settings, SiteId};
use crate::settings::SettingsState;
use crate::MAIN_WINDOW;

/// Événement émis quand un nombre change (charge utile : [`PortalUnread`]).
pub const UNREAD_EVENT: &str = "portal-unread";

/// Intervalle entre deux lectures des pages.
pub const POLL_INTERVAL: Duration = Duration::from_secs(30);
/// Attente après le lancement avant de créer Messagerie et Teams : l'application s'affiche
/// d'abord.
pub const PRELOAD_DELAY: Duration = Duration::from_secs(10);
/// Attente maximale du résultat de [`PROBE_SCRIPT`].
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
/// Nombre maximal de chiffres d'un nombre lu (au-delà, ce n'est pas un nombre de non-lus).
const MAX_COUNT_DIGITS: usize = 6;
/// Plus grand total écrit en entier sur la pastille de la barre des tâches (au-delà : « 9+ »).
pub const OVERLAY_MAX: u32 = 9;

/// Où un site affiche son nombre de non-lus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counter {
    /// En tête du titre de la page, « (2) Chat | Microsoft Teams » ; sans nombre : 0.
    Title,
    /// Sur le dossier Boîte de réception de la liste des dossiers (Outlook) ; à défaut, en tête
    /// du titre.
    InboxFolder,
}

/// Sites dont les non-lus sont comptés, dans l'ordre de leur rubrique.
pub const UNREAD_SITES: [(&str, Counter); 2] =
    [("mail", Counter::InboxFolder), ("teams", Counter::Title)];

/// Façon de compter les non-lus du site ; `None` pour les sites sans compteur.
pub fn counter(site: &SiteId) -> Option<Counter> {
    UNREAD_SITES
        .iter()
        .find(|(id, _)| *id == site.as_str())
        .map(|(_, counter)| *counter)
}

/// Hôte de connexion qui n'est ni dans [`sso::MICROSOFT_LOGIN_HOSTS`] ni dans
/// [`sso::SSO_HOSTS`] : comptes Microsoft personnels.
const OTHER_SIGN_IN_HOSTS: [&str; 1] = ["login.live.com"];

// ---------------------------------------------------------------------------
// Lecture (fonctions pures)
// ---------------------------------------------------------------------------

/// Blancs et caractères invisibles ignorés autour d'un nombre : espaces (insécables compris),
/// marques de direction, espace sans chasse.
fn is_filler(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'
        )
}

/// Séparateur de milliers : espace (insécable, fine), virgule, point, apostrophe.
fn is_group_separator(c: char) -> bool {
    is_filler(c) || matches!(c, ',' | '.' | '\'')
}

/// Nombre affiché par un site : « 3 », « 12 », « 1 234 », « 1,234 » ; « 99+ » vaut 100 (au moins
/// 100). `None` pour tout le reste : vide, signe, décimale, groupes mal formés, chiffres non
/// ASCII, plus de [`MAX_COUNT_DIGITS`] chiffres.
pub fn parse_count(raw: &str) -> Option<u32> {
    let text = raw.trim_matches(is_filler);
    let (digits, at_least) = match text.strip_suffix('+') {
        Some(rest) => (rest.trim_end_matches(is_filler), true),
        None => (text, false),
    };
    let groups: Vec<&str> = digits.split(is_group_separator).collect();
    let well_formed = groups
        .iter()
        .all(|group| !group.is_empty() && group.bytes().all(|byte| byte.is_ascii_digit()))
        && (groups.len() == 1
            || (groups[0].len() <= 3 && groups[1..].iter().all(|group| group.len() == 3)));
    if !well_formed {
        return None;
    }
    let digits = groups.concat();
    if digits.len() > MAX_COUNT_DIGITS {
        return None;
    }
    let value = digits.parse::<u32>().ok()?;
    Some(if at_least {
        value.saturating_add(1)
    } else {
        value
    })
}

/// Nombre de non-lus en tête d'un titre de page : « (3) Chat | Microsoft Teams » → 3,
/// « (99+) Activité | Microsoft Teams » → 100. `None` sans nombre entre parenthèses en tête :
/// « Chat | Microsoft Teams », « Courrier - Jean Dupont - Outlook », « (brouillon) … », « (3 … ».
pub fn parse_title_count(title: &str) -> Option<u32> {
    let rest = title.trim_start_matches(is_filler).strip_prefix('(')?;
    let (inside, _) = rest.split_once(')')?;
    parse_count(inside)
}

/// `true` si `host` est une page de connexion : le site y est quand l'utilisateur n'est pas
/// connecté.
pub fn is_sign_in_host(host: &str) -> bool {
    let host = host.trim().to_ascii_lowercase();
    let host = host.as_str();
    sso::MICROSOFT_LOGIN_HOSTS.contains(&host)
        || sso::SSO_HOSTS.contains(&host)
        || OTHER_SIGN_IN_HOSTS.contains(&host)
}

/// Résultat de [`PROBE_SCRIPT`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PageProbe {
    /// `document.title`.
    pub title: String,
    /// `location.hostname`.
    pub host: String,
    /// Texte du nombre de la Boîte de réception : `None` si le dossier n'est pas affiché,
    /// `Some("")` s'il l'est sans nombre (rien de non lu).
    pub inbox: Option<String>,
}

/// Lit la valeur renvoyée par `eval_with_callback` : l'objet JSON, ou une chaîne qui le
/// contient. `None` si le script a échoué (`null`) ou si la réponse est illisible.
pub fn parse_probe(raw: &str) -> Option<PageProbe> {
    if let Ok(probe) = serde_json::from_str::<Option<PageProbe>>(raw) {
        return probe;
    }
    let inner = serde_json::from_str::<String>(raw).ok()?;
    serde_json::from_str::<Option<PageProbe>>(&inner)
        .ok()
        .flatten()
}

/// Nombre de non-lus d'après un nouveau titre de page ; `None` : rien à en conclure (on garde
/// le nombre connu).
pub fn count_from_title(counter: Counter, title: &str) -> Option<u32> {
    match counter {
        Counter::Title => Some(parse_title_count(title).unwrap_or(0)),
        Counter::InboxFolder => parse_title_count(title),
    }
}

/// Nombre de non-lus d'après une lecture de la page ; `None` : rien à en conclure (on garde le
/// nombre connu). Sur une page de connexion : 0.
pub fn count_from_probe(counter: Counter, probe: &PageProbe) -> Option<u32> {
    if is_sign_in_host(&probe.host) {
        return Some(0);
    }
    match counter {
        Counter::Title => count_from_title(counter, &probe.title),
        Counter::InboxFolder => match probe.inbox.as_deref() {
            Some(raw) if raw.trim_matches(is_filler).is_empty() => Some(0),
            Some(raw) => parse_count(raw).or_else(|| parse_title_count(&probe.title)),
            None => parse_title_count(&probe.title),
        },
    }
}

/// Texte de la pastille de la barre des tâches : « 1 » à « 9 », « 9+ » au-delà ; `None` à 0.
pub fn overlay_label(total: u32) -> Option<String> {
    match total {
        0 => None,
        1..=OVERLAY_MAX => Some(total.to_string()),
        _ => Some(format!("{OVERLAY_MAX}+")),
    }
}

/// Infobulle de l'icône de la zone de notification : « Ynov Desktop · 3 messages non lus ».
pub fn tray_tooltip(app_name: &str, total: u32) -> String {
    match total {
        0 => app_name.to_owned(),
        1 => format!("{app_name} · 1 message non lu"),
        _ => format!("{app_name} · {total} messages non lus"),
    }
}

/// Sites à créer masqués au lancement d'après les réglages : Messagerie et Teams, sauf ceux
/// dont la rubrique est masquée dans la barre latérale.
pub fn preload_sites(settings: &Settings) -> Vec<SiteId> {
    UNREAD_SITES
        .iter()
        .filter(|(id, _)| {
            preset_site(id).is_some_and(|preset| {
                !settings
                    .hidden_nav_items
                    .iter()
                    .any(|route| route == preset.route)
            })
        })
        .filter_map(|(id, _)| SiteId::parse(id))
        .collect()
}

/// Script de lecture : résultat [`PageProbe`] (objet JSON), `null` en cas d'erreur. Ne lit que
/// le titre, l'hôte et, sur la Boîte de réception d'Outlook, le premier texte fait seulement
/// d'un nombre (« 3 », « 99+ ») : celui affiché à côté du nom du dossier.
pub const PROBE_SCRIPT: &str = r#"(() => {
  try {
    const probe = {
      title: String(document.title || ''),
      host: String(location.hostname || ''),
      inbox: null
    };
    const folder = document.querySelector('[data-folder-name="inbox"]');
    if (folder) {
      probe.inbox = '';
      for (const node of folder.querySelectorAll('span, div')) {
        if (node.childElementCount > 0) continue;
        const text = (node.textContent || '').trim();
        if (/^\d[\d\s.,'  ]*\+?$/.test(text)) {
          probe.inbox = text;
          break;
        }
      }
    }
    return probe;
  } catch (error) {
    return null;
  }
})()"#;

// ---------------------------------------------------------------------------
// État
// ---------------------------------------------------------------------------

fn summary(counts: &BTreeMap<SiteId, u32>) -> PortalUnread {
    PortalUnread {
        counts: counts.clone(),
        total: counts
            .values()
            .fold(0u32, |total, count| total.saturating_add(*count)),
    }
}

impl PortalState {
    /// Enregistre le nombre de non-lus du site ; renvoie les nombres de tous les sites s'il a
    /// changé.
    fn set_unread(&self, site: &SiteId, count: u32) -> Option<PortalUnread> {
        let mut inner = self.inner();
        let previous = inner.unread.get(site).copied().unwrap_or(0);
        if previous == count {
            return None;
        }
        if count == 0 {
            inner.unread.remove(site);
        } else {
            inner.unread.insert(site.clone(), count);
        }
        Some(summary(&inner.unread))
    }

    /// Nombres de non-lus connus.
    pub fn unread(&self) -> PortalUnread {
        summary(&self.inner().unread)
    }
}

// ---------------------------------------------------------------------------
// Suivi des pages
// ---------------------------------------------------------------------------

/// Démarrage (appelé par `super::init`) : crée Messagerie et Teams masqués après
/// [`PRELOAD_DELAY`], puis lit leurs non-lus toutes les [`POLL_INTERVAL`].
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(PRELOAD_DELAY).await;
        preload(&app).await;
        let mut ticker = tokio::time::interval(POLL_INTERVAL);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            poll(&app).await;
        }
    });
}

/// Crée masqués Messagerie et Teams en tâche de fond (compte YNOV tout juste enregistré).
pub fn preload_later(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { preload(&app).await });
}

/// Crée masqués les sites de [`preload_sites`] pas encore ouverts, si un compte YNOV est
/// enregistré.
async fn preload(app: &AppHandle) {
    let has_account = match tauri::async_runtime::spawn_blocking(sso::status).await {
        Ok(Ok(status)) => status.email.is_some() && status.has_password,
        Ok(Err(err)) => {
            log::warn!("compte YNOV illisible, Messagerie et Teams non préchargés : {err}");
            false
        }
        Err(err) => {
            log::warn!("lecture du compte YNOV impossible : {err}");
            false
        }
    };
    if !has_account {
        log::debug!("pas de compte YNOV : Messagerie et Teams attendent leur première ouverture");
        return;
    }
    let sites = preload_sites(&app.state::<SettingsState>().get());
    for site in sites {
        if let Err(err) = super::preload(app, &site).await {
            log::warn!("site intégré {site} non préchargé : {err}");
        }
    }
}

/// Lit le nombre de non-lus de chaque site déjà créé.
async fn poll<R: Runtime>(app: &AppHandle<R>) {
    for (id, counter) in UNREAD_SITES {
        let Some(site) = SiteId::parse(id) else {
            continue;
        };
        let Some(webview) = super::webview(app, &site) else {
            continue;
        };
        // Pas de réponse (page en cours de chargement…) : le nombre connu reste.
        let Some(probe) = probe(&webview).await else {
            continue;
        };
        if let Some(count) = count_from_probe(counter, &probe) {
            record(app, &site, count);
        }
    }
}

/// Exécute [`PROBE_SCRIPT`] dans la page et attend son résultat.
async fn probe<R: Runtime>(webview: &Webview<R>) -> Option<PageProbe> {
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    if let Err(err) = webview.eval_with_callback(PROBE_SCRIPT, move |raw| {
        let _ = sender.send(raw);
    }) {
        log::debug!(
            "{} : lecture des non-lus impossible : {err}",
            webview.label()
        );
        return None;
    }
    match tokio::time::timeout(PROBE_TIMEOUT, receiver.recv()).await {
        Ok(Some(raw)) => parse_probe(&raw),
        _ => None,
    }
}

/// Titre de la page changé (appelé par `on_document_title_changed`, thread principal).
pub fn on_title_changed<R: Runtime>(app: &AppHandle<R>, site: &SiteId, title: &str) {
    let Some(counter) = counter(site) else {
        return;
    };
    if let Some(count) = count_from_title(counter, title) {
        record(app, site, count);
    }
}

/// Enregistre un nombre lu ; s'il a changé, prévient l'interface et met à jour la barre des
/// tâches.
fn record<R: Runtime>(app: &AppHandle<R>, site: &SiteId, count: u32) {
    let Some(state) = app.try_state::<PortalState>() else {
        return;
    };
    let Some(unread) = state.set_unread(site, count) else {
        return;
    };
    log::debug!("site intégré {site} : {count} non lu(s)");
    if let Err(err) = app.emit(UNREAD_EVENT, &unread) {
        log::warn!("émission de {UNREAD_EVENT} impossible : {err}");
    }
    refresh_taskbar(app);
}

// ---------------------------------------------------------------------------
// Barre des tâches et zone de notification
// ---------------------------------------------------------------------------

/// Réapplique la pastille de la barre des tâches (fenêtre réaffichée ou activée : Windows oublie
/// la pastille d'un bouton de barre des tâches recréé). Rien à faire sans message non lu : la
/// pastille a été retirée quand le total est tombé à 0.
pub fn restore_taskbar_badge<R: Runtime>(app: &AppHandle<R>) {
    let Some(state) = app.try_state::<PortalState>() else {
        return;
    };
    if state.unread().total > 0 {
        refresh_taskbar(app);
    }
}

/// Applique le total connu à la pastille de la barre des tâches et à l'infobulle de la zone de
/// notification. Hors du thread appelant : la taille de la pastille dépend de l'échelle de la
/// fenêtre, qui se demande au thread principal.
fn refresh_taskbar<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(state) = app.try_state::<PortalState>() else {
            return;
        };
        // Lu ici et non à l'appel : deux mises à jour rapprochées finissent sur le dernier total.
        let total = state.unread().total;
        if let Some(window) = app.get_window(MAIN_WINDOW) {
            if let Err(err) = set_taskbar_badge(&window, total) {
                log::warn!("pastille de la barre des tâches non appliquée : {err}");
            }
        }
        if let Some(tray) = app.tray_by_id(crate::TRAY_ID) {
            let tooltip = tray_tooltip(&app.package_info().name, total);
            if let Err(err) = tray.set_tooltip(Some(tooltip)) {
                log::warn!("infobulle de la zone de notification non mise à jour : {err}");
            }
        }
    });
}

#[cfg(windows)]
fn set_taskbar_badge<R: Runtime>(window: &tauri::Window<R>, total: u32) -> tauri::Result<()> {
    let icon = overlay_label(total).map(|label| {
        let size = super::badge::icon_size(window.scale_factor().unwrap_or(1.0));
        tauri::image::Image::new_owned(super::badge::render(&label, size), size, size)
    });
    window.set_overlay_icon(icon)
}

#[cfg(not(windows))]
fn set_taskbar_badge<R: Runtime>(window: &tauri::Window<R>, total: u32) -> tauri::Result<()> {
    window.set_badge_count((total > 0).then_some(i64::from(total)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(id: &str) -> SiteId {
        SiteId::parse(id).unwrap()
    }

    fn probe(title: &str, host: &str, inbox: Option<&str>) -> PageProbe {
        PageProbe {
            title: title.into(),
            host: host.into(),
            inbox: inbox.map(Into::into),
        }
    }

    #[test]
    fn titles_with_a_leading_count() {
        for (title, expected) in [
            ("(2) Chat | Microsoft Teams", 2),
            ("(1) Activité | Microsoft Teams", 1),
            ("(0) Chat | Microsoft Teams", 0),
            ("(12) Courrier - Jean Dupont - Outlook", 12),
            ("(99+) Chat | Microsoft Teams", 100),
            ("(9+) Chat | Microsoft Teams", 10),
            ("(1 234) Boîte de réception", 1234),
            ("(1,234) Inbox", 1234),
            ("  (3) Chat | Microsoft Teams", 3),
            ("\u{200e}(3) Chat | Microsoft Teams", 3),
            ("\u{a0}( 4 ) Calendrier | Microsoft Teams", 4),
            ("(5)Chat", 5),
            ("(7)", 7),
        ] {
            assert_eq!(parse_title_count(title), Some(expected), "{title:?}");
        }
    }

    #[test]
    fn titles_without_a_count() {
        for title in [
            "Chat | Microsoft Teams",
            "Microsoft Teams",
            "Courrier - Jean Dupont - Outlook",
            "Boîte de réception (3) - Outlook",
            "Se connecter à votre compte",
            "Sign in to your account",
            "",
            "   ",
        ] {
            assert_eq!(parse_title_count(title), None, "{title:?}");
        }
    }

    #[test]
    fn garbage_titles_are_not_counts() {
        for title in [
            "()",
            "( )",
            "(",
            ")",
            "(3",
            "3) Chat",
            "((3)) Chat",
            "[3] Chat",
            "(brouillon) Rapport",
            "(-1) Chat",
            "(+3) Chat",
            "(+) Chat",
            "(3.5) Chat",
            "(1 23) Chat",
            "(1234 567) Chat",
            "(12a) Chat",
            "(٣) Chat",
            "(３) Chat",
            "(1234567) Chat",
            "(99999999999999999999) Chat",
            "(3 + 4) Chat",
            "\u{0}(\u{0}3)",
        ] {
            assert_eq!(parse_title_count(title), None, "{title:?}");
        }
    }

    #[test]
    fn displayed_counts() {
        assert_eq!(parse_count("3"), Some(3));
        assert_eq!(parse_count(" 42 "), Some(42));
        assert_eq!(parse_count("99+"), Some(100));
        assert_eq!(parse_count("999 +"), Some(1000));
        assert_eq!(parse_count("1\u{202f}234"), Some(1234));
        assert_eq!(parse_count("1.234.567"), None, "plus de 6 chiffres");
        assert_eq!(parse_count("123.456"), Some(123_456));
        assert_eq!(parse_count("1'000"), Some(1000));
        assert_eq!(parse_count("007"), Some(7));
        for garbage in [
            "",
            "+",
            "non lu",
            "3 non lus",
            "1  234",
            "1,2",
            ",123",
            "123,",
        ] {
            assert_eq!(parse_count(garbage), None, "{garbage:?}");
        }
    }

    #[test]
    fn teams_counts_from_its_title_and_is_zero_without_one() {
        let teams = counter(&site("teams")).unwrap();
        assert_eq!(teams, Counter::Title);
        assert_eq!(
            count_from_title(teams, "(2) Chat | Microsoft Teams"),
            Some(2)
        );
        assert_eq!(count_from_title(teams, "Chat | Microsoft Teams"), Some(0));
        assert_eq!(count_from_title(teams, "Sign in to your account"), Some(0));
        assert_eq!(count_from_title(teams, "(oups"), Some(0));
    }

    #[test]
    fn mail_counts_from_its_inbox_and_keeps_the_count_elsewhere() {
        let mail = counter(&site("mail")).unwrap();
        assert_eq!(mail, Counter::InboxFolder);
        let outlook = "outlook.office.com";
        let title = "Courrier - Jean Dupont - Outlook";
        assert_eq!(
            count_from_probe(mail, &probe(title, outlook, Some("3"))),
            Some(3)
        );
        assert_eq!(
            count_from_probe(mail, &probe(title, outlook, Some("99+"))),
            Some(100)
        );
        // Boîte de réception affichée sans nombre : rien de non lu.
        assert_eq!(
            count_from_probe(mail, &probe(title, outlook, Some(""))),
            Some(0)
        );
        // Calendrier, liste des dossiers repliée : on garde le nombre connu…
        assert_eq!(
            count_from_probe(mail, &probe("Calendrier - Outlook", outlook, None)),
            None
        );
        // … sauf si le titre en porte un.
        assert_eq!(
            count_from_probe(mail, &probe("(4) Courrier - Outlook", outlook, None)),
            Some(4)
        );
        assert_eq!(
            count_from_probe(mail, &probe("(4) Courrier", outlook, Some("n/a"))),
            Some(4)
        );
        assert_eq!(
            count_from_probe(mail, &probe(title, outlook, Some("n/a"))),
            None
        );
        // Un titre sans nombre ne dit rien (Outlook n'en met jamais).
        assert_eq!(count_from_title(mail, title), None);
        assert_eq!(count_from_title(mail, "(5) Courrier"), Some(5));
    }

    #[test]
    fn sign_in_pages_mean_no_badge() {
        for (id, counter) in UNREAD_SITES {
            for host in [
                "login.microsoftonline.com",
                "LOGIN.MICROSOFTONLINE.COM",
                "login.microsoft.com",
                "login.live.com",
                "sso.ynov.com",
            ] {
                let page = probe("(3) Se connecter", host, Some("5"));
                assert_eq!(count_from_probe(counter, &page), Some(0), "{id} {host}");
            }
        }
        assert!(!is_sign_in_host("outlook.office.com"));
        assert!(!is_sign_in_host("login.microsoftonline.com.example.com"));
        assert!(!is_sign_in_host(""));
    }

    #[test]
    fn only_mail_and_teams_are_counted() {
        for id in ["extranet", "hyperplanning", "onedrive", "custom-wiki"] {
            assert_eq!(counter(&site(id)), None, "{id}");
        }
        for (id, _) in UNREAD_SITES {
            assert!(preset_site(id).is_some(), "{id}");
            assert!(sso::MICROSOFT_SITES.contains(&id), "{id}");
        }
    }

    #[test]
    fn probe_results_are_read_defensively() {
        let expected = probe("(2) Chat | Microsoft Teams", "teams.microsoft.com", None);
        let object =
            r#"{"title":"(2) Chat | Microsoft Teams","host":"teams.microsoft.com","inbox":null}"#;
        assert_eq!(parse_probe(object), Some(expected.clone()));
        // Résultat renvoyé sous forme de chaîne JSON.
        let wrapped = serde_json::to_string(object).unwrap();
        assert_eq!(parse_probe(&wrapped), Some(expected));
        assert_eq!(
            parse_probe(r#"{"title":"Courrier","host":"outlook.office.com","inbox":"7"}"#),
            Some(probe("Courrier", "outlook.office.com", Some("7")))
        );
        // Champs absents : valeurs par défaut.
        assert_eq!(parse_probe("{}"), Some(PageProbe::default()));
        for garbage in [
            "null",
            "",
            "undefined",
            "42",
            "\"oups\"",
            r#"{"title":3}"#,
            "[1]",
        ] {
            assert_eq!(parse_probe(garbage), None, "{garbage:?}");
        }
    }

    #[test]
    fn probe_script_reads_only_title_host_and_inbox_count() {
        assert!(PROBE_SCRIPT.contains("document.title"));
        assert!(PROBE_SCRIPT.contains("location.hostname"));
        assert!(PROBE_SCRIPT.contains(r#"[data-folder-name="inbox"]"#));
        // Rien d'autre de la page n'est lu ni renvoyé.
        for forbidden in [
            "innerHTML",
            "outerHTML",
            "body",
            "fetch(",
            "XMLHttpRequest",
            "cookie",
        ] {
            assert!(!PROBE_SCRIPT.contains(forbidden), "{forbidden}");
        }
    }

    #[test]
    fn taskbar_label_and_tooltip() {
        assert_eq!(overlay_label(0), None);
        assert_eq!(overlay_label(1).as_deref(), Some("1"));
        assert_eq!(overlay_label(9).as_deref(), Some("9"));
        assert_eq!(overlay_label(10).as_deref(), Some("9+"));
        assert_eq!(overlay_label(u32::MAX).as_deref(), Some("9+"));

        assert_eq!(tray_tooltip("Ynov Desktop", 0), "Ynov Desktop");
        assert_eq!(
            tray_tooltip("Ynov Desktop", 1),
            "Ynov Desktop · 1 message non lu"
        );
        assert_eq!(
            tray_tooltip("Ynov Desktop", 120),
            "Ynov Desktop · 120 messages non lus"
        );
    }

    #[test]
    fn mail_and_teams_are_preloaded_unless_hidden_in_the_sidebar() {
        let mut settings = Settings::default();
        assert_eq!(preload_sites(&settings), vec![site("mail"), site("teams")]);
        settings.hidden_nav_items = vec!["/site/teams".into(), "/calendar".into()];
        assert_eq!(preload_sites(&settings), vec![site("mail")]);
        settings.hidden_nav_items.push("/site/mail".into());
        assert!(preload_sites(&settings).is_empty());
    }

    #[test]
    fn state_keeps_non_zero_counts_and_reports_changes() {
        let (mail, teams) = (site("mail"), site("teams"));
        let state = PortalState::default();
        assert_eq!(state.unread(), PortalUnread::default());
        // 0 pour un site sans nombre : rien ne change.
        assert_eq!(state.set_unread(&mail, 0), None);

        let first = state.set_unread(&mail, 3).unwrap();
        assert_eq!(first.counts, BTreeMap::from([(mail.clone(), 3)]));
        assert_eq!(first.total, 3);
        assert_eq!(state.set_unread(&mail, 3), None);

        let both = state.set_unread(&teams, 2).unwrap();
        assert_eq!(both.total, 5);

        let read = state.set_unread(&mail, 0).unwrap();
        assert_eq!(read.counts, BTreeMap::from([(teams.clone(), 2)]));
        assert_eq!(read.total, 2);

        state.set_unread(&mail, u32::MAX);
        assert_eq!(state.unread().total, u32::MAX);
    }
}
