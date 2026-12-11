//! Réglages de l'application : lecture, validation, persistance et commandes.
//!
//! Les réglages sont stockés en JSON dans la table `kv` (clé [`SETTINGS_KEY`]) et gardés en
//! mémoire dans [`SettingsState`] (`app.state::<SettingsState>().get()` depuis n'importe quel
//! module). Chaque enregistrement émet l'événement [`SETTINGS_CHANGED_EVENT`] avec les
//! nouveaux réglages.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use url::Url;

use crate::auth::store::SESSION_KV_KEY;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{
    custom_site_route, is_custom_site_id, preset_site, uses_site_urls, Accent, CustomSite,
    Settings, DEFAULT_SITE_ICON, HOME_ROUTE, MAIN_NAV_ROUTES, MAX_CUSTOM_SITES,
    MAX_SITE_NAME_CHARS, SETTINGS_ROUTE, SITE_ICONS,
};
use crate::{portal, secrets, shortcut};

/// Clé des réglages dans la table `kv`.
pub const SETTINGS_KEY: &str = "settings";
/// Événement émis après chaque enregistrement, avec les réglages en charge utile.
pub const SETTINGS_CHANGED_EVENT: &str = "settings-changed";
/// Bornes de l'intervalle de synchronisation, en minutes.
pub const SYNC_INTERVAL_RANGE: std::ops::RangeInclusive<u32> = 5..=1440;
/// Longueur maximale de l'adresse d'un site intégré (caractères).
pub const MAX_SITE_URL_CHARS: usize = 2048;
/// Clé `kv` : nom de l'application (`productName`) pour lequel le démarrage automatique a été
/// vérifié au lancement (voir [`restore_autostart`]).
pub const AUTOSTART_NAME_KEY: &str = "autostart-app-name";
/// Sites préréglés retirés de l'application (Support, après la 1.0.0) : leur rubrique et leur
/// adresse sont oubliées au chargement des réglages ([`forget_retired_sites`]).
const RETIRED_SITES: &[&str] = &["support"];
/// Clé `kv` : palette des couleurs d'accent des réglages enregistrés. Absente : réglages d'une
/// version 1.x, convertis au chargement ([`migrate_1_x_accent`]), puis la clé est écrite.
pub const ACCENT_PALETTE_KEY: &str = "accent-palette";
/// Palette actuelle : les sept couleurs de la direction artistique v2 (depuis la 2.0.0).
/// Même valeur que `ACCENT_PALETTE` dans `src/lib/appearance.ts`.
const ACCENT_PALETTE: u32 = 2;

/// Délais proposés pour le rappel avant un cours, en minutes.
pub const COURSE_REMINDER_MINUTES: [u32; 4] = [5, 10, 15, 30];
/// Délai par défaut du rappel avant un cours (celui des versions précédentes).
pub const DEFAULT_COURSE_REMINDER_MINUTES: u32 = 15;
/// Horizons proposés pour les rappels d'échéance, en heures (24 h, 48 h, une semaine).
pub const DUE_REMINDER_HOURS: [u32; 3] = [24, 48, 7 * 24];
/// Horizon par défaut des rappels d'échéance (celui des versions précédentes).
pub const DEFAULT_DUE_REMINDER_HOURS: u32 = 24;

/// Notifications Windows par type, et délais des rappels. `notificationsEnabled` reste
/// l'interrupteur général : désactivé, aucune notification ne s'affiche, quels que soient ces
/// choix.
///
/// Les champs absents (réglages enregistrés par une version précédente) prennent leur valeur
/// par défaut, qui reproduit le comportement d'avant : tout activé, rappel 15 minutes avant un
/// cours, échéances à moins de 24 heures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotificationSettings {
    /// Rappel avant un cours (événement horaire avec un lieu).
    pub courses: bool,
    /// Devoirs Moodle à rendre bientôt.
    pub deadlines: bool,
    /// Nouvelles notes Moodle (ou notes modifiées).
    pub grades: bool,
    /// Nouvelles notifications Moodle.
    pub moodle: bool,
    /// Délai du rappel avant un cours, parmi [`COURSE_REMINDER_MINUTES`].
    pub course_reminder_minutes: u32,
    /// Horizon des rappels d'échéance, parmi [`DUE_REMINDER_HOURS`].
    pub due_reminder_hours: u32,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            courses: true,
            deadlines: true,
            grades: true,
            moodle: true,
            course_reminder_minutes: DEFAULT_COURSE_REMINDER_MINUTES,
            due_reminder_hours: DEFAULT_DUE_REMINDER_HOURS,
        }
    }
}

impl NotificationSettings {
    /// Délai du rappel avant un cours ; une valeur hors liste vaut la valeur par défaut.
    pub fn course_reminder_minutes(&self) -> u32 {
        if COURSE_REMINDER_MINUTES.contains(&self.course_reminder_minutes) {
            self.course_reminder_minutes
        } else {
            DEFAULT_COURSE_REMINDER_MINUTES
        }
    }

    /// Horizon des rappels d'échéance ; une valeur hors liste vaut la valeur par défaut.
    pub fn due_reminder_hours(&self) -> u32 {
        if DUE_REMINDER_HOURS.contains(&self.due_reminder_hours) {
            self.due_reminder_hours
        } else {
            DEFAULT_DUE_REMINDER_HOURS
        }
    }

    /// Délais ramenés aux valeurs proposées.
    fn normalized(self) -> Self {
        Self {
            course_reminder_minutes: self.course_reminder_minutes(),
            due_reminder_hours: self.due_reminder_hours(),
            ..self
        }
    }
}

/// Réglages courants, partagés dans l'état Tauri.
pub struct SettingsState {
    inner: RwLock<Settings>,
}

impl SettingsState {
    /// Charge les réglages enregistrés, ou les valeurs par défaut. Les réglages enregistrés par
    /// une version précédente perdent les sites retirés depuis ([`forget_retired_sites`]) puis
    /// sont normalisés (rubriques ajoutées depuis, comme les nouveaux sites préréglés, mises à la
    /// fin de la barre latérale) ; s'ils ne passent pas la validation, ils sont gardés tels quels
    /// (sans les sites retirés).
    ///
    /// L'assistant de configuration est marqué terminé (et les réglages enregistrés) pour qui
    /// utilisait déjà l'application : session Moodle ou compte YNOV enregistré
    /// ([`skip_onboarding_for_existing_user`]).
    pub fn load(db: &Db) -> AppResult<Self> {
        Self::load_with(db, ynov_account_stored)
    }

    /// [`load`](Self::load), avec la lecture du compte YNOV enregistré (Gestionnaire
    /// d'identification) fournie par l'appelant : les tests ne touchent pas au vrai coffre.
    fn load_with(db: &Db, ynov_account_stored: impl FnOnce() -> bool) -> AppResult<Self> {
        let legacy_palette = legacy_accent_palette(db);
        let mut accent_migrated = false;
        let mut settings = match db.kv_get::<Settings>(SETTINGS_KEY)? {
            Some(mut saved) => {
                forget_retired_sites(&mut saved);
                if legacy_palette {
                    accent_migrated = migrate_1_x_accent(&mut saved);
                }
                normalize(saved.clone()).unwrap_or_else(|err| {
                    log::warn!("réglages enregistrés gardés sans normalisation : {err}");
                    saved
                })
            }
            None => Settings::default(),
        };
        let onboarding_skipped = skip_onboarding_for_existing_user(&mut settings, || {
            moodle_session_stored(db) || ynov_account_stored()
        });
        let mut saved = true;
        if accent_migrated || onboarding_skipped {
            if let Err(err) = db.kv_set(SETTINGS_KEY, &settings) {
                log::warn!("réglages mis à jour au chargement, mais non enregistrés : {err}");
                saved = false;
            }
        }
        // Écrite aussi au premier lancement : un « violet » enregistré ensuite est celui de la
        // DA v2. Pas avant que l'accent converti soit enregistré, sinon il serait relu tel quel.
        if legacy_palette && saved {
            if let Err(err) = db.kv_set(ACCENT_PALETTE_KEY, &ACCENT_PALETTE) {
                log::warn!("palette des couleurs d'accent non enregistrée : {err}");
            }
        }
        Ok(Self {
            inner: RwLock::new(settings),
        })
    }

    /// Copie des réglages courants.
    pub fn get(&self) -> Settings {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn replace(&self, settings: Settings) {
        *self
            .inner
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = settings;
    }
}

/// Marque l'assistant de configuration du premier lancement comme terminé quand l'application
/// était déjà utilisée (`already_set_up` : une session Moodle ou un compte YNOV est enregistré),
/// pour ne pas le montrer après une mise à jour. Renvoie `true` si `settings` a changé ;
/// `already_set_up` n'est appelé que si l'assistant n'est pas déjà terminé.
fn skip_onboarding_for_existing_user(
    settings: &mut Settings,
    already_set_up: impl FnOnce() -> bool,
) -> bool {
    if settings.onboarding_completed || !already_set_up() {
        return false;
    }
    settings.onboarding_completed = true;
    true
}

/// Les réglages enregistrés datent d'avant la palette de la DA v2 : la clé
/// [`ACCENT_PALETTE_KEY`] est absente (illisible : on la tient pour présente, sans conversion).
fn legacy_accent_palette(db: &Db) -> bool {
    match db.kv_get::<u32>(ACCENT_PALETTE_KEY) {
        Ok(palette) => palette.is_none(),
        Err(err) => {
            log::warn!("lecture de la palette des couleurs d'accent impossible : {err}");
            false
        }
    }
}

/// Lit l'accent enregistré. Les couleurs retirées en 2.0 prennent la plus proche de la palette
/// de la DA v2 : cyan → turquoise, rouge → rose, ardoise (un bleu gris) → bleu. Une valeur
/// inconnue (réglages écrits par une version plus récente) donne l'accent par défaut au lieu de
/// faire échouer le chargement de tous les réglages. Le « violet » de la 1.x (un indigo) est
/// converti à part, au chargement ([`migrate_1_x_accent`]) : le nom désigne depuis la 2.0 le
/// violet rosé de la DA.
pub fn saved_accent<'de, D>(deserializer: D) -> Result<Accent, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value.as_str() {
        Some("cyan") => Accent::Turquoise,
        Some("red") => Accent::Rose,
        Some("slate") => Accent::Blue,
        _ => Accent::deserialize(value).unwrap_or_default(),
    })
}

/// Réglages d'une version 1.x : leur « violet » (teinte 275, entre le bleu et le violet) devient
/// Indigo, la couleur la plus proche de la DA v2. Renvoie `true` si l'accent a changé.
fn migrate_1_x_accent(settings: &mut Settings) -> bool {
    if settings.accent != Accent::Violet {
        return false;
    }
    settings.accent = Accent::Indigo;
    true
}

/// Une session Moodle est enregistrée (table `kv`, sans lire le jeton).
fn moodle_session_stored(db: &Db) -> bool {
    db.kv_get::<serde_json::Value>(SESSION_KV_KEY)
        .unwrap_or_else(|err| {
            log::warn!("lecture de la session Moodle impossible : {err}");
            None
        })
        .is_some()
}

/// Un compte YNOV est enregistré dans le Gestionnaire d'identification (sans le déchiffrer).
fn ynov_account_stored() -> bool {
    secrets::get(portal::sso::SECRET_KEY)
        .unwrap_or_else(|err| {
            log::warn!("lecture du compte YNOV impossible : {err}");
            None
        })
        .is_some()
}

/// Oublie les sites préréglés retirés ([`RETIRED_SITES`]) dans des réglages enregistrés par une
/// version précédente : leur rubrique quitte l'ordre de la barre latérale et les rubriques
/// masquées, une page de démarrage sur l'une d'elles redevient l'accueil et leur adresse est
/// effacée. Si la rubrique retirée était la seule visible, toutes les rubriques redeviennent
/// visibles (comme le fait l'interface) : sinon les réglages ne passeraient plus la validation.
fn forget_retired_sites(settings: &mut Settings) {
    let retired: Vec<String> = RETIRED_SITES
        .iter()
        .map(|id| custom_site_route(id))
        .collect();
    let is_retired = |route: &str| retired.iter().any(|retired| retired == route.trim());
    settings.sidebar_order.retain(|route| !is_retired(route));
    settings.hidden_nav_items.retain(|route| !is_retired(route));
    if is_retired(&settings.start_page) {
        settings.start_page = HOME_ROUTE.to_owned();
    }
    settings
        .site_urls
        .retain(|id, _| !RETIRED_SITES.contains(&id.trim()));

    let all_hidden = MAIN_NAV_ROUTES
        .iter()
        .map(|&route| route.to_owned())
        .chain(
            settings
                .custom_sites
                .iter()
                .map(|site| custom_site_route(site.id.trim())),
        )
        .all(|route| {
            settings
                .hidden_nav_items
                .iter()
                .any(|hidden| hidden.trim() == route)
        });
    if all_hidden {
        settings.hidden_nav_items.clear();
    }
}

/// Valide et normalise des réglages reçus du frontend.
pub fn normalize(mut settings: Settings) -> AppResult<Settings> {
    settings.moodle_base_url = normalize_base_url(&settings.moodle_base_url, "Moodle")?;
    settings.extranet_base_url = normalize_base_url(&settings.extranet_base_url, "l'extranet")?;
    settings.hyperplanning_url = normalize_page_url(settings.hyperplanning_url.as_deref())?;
    settings.site_urls = normalize_site_urls(&settings.site_urls)?;
    settings.custom_sites = normalize_custom_sites(&settings.custom_sites);

    if !SYNC_INTERVAL_RANGE.contains(&settings.sync_interval_minutes) {
        return Err(AppError::InvalidInput(format!(
            "L'intervalle de synchronisation doit être compris entre {} et {} minutes.",
            SYNC_INTERVAL_RANGE.start(),
            SYNC_INTERVAL_RANGE.end()
        )));
    }

    settings.download_dir = match settings.download_dir.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(dir) if Path::new(dir).is_absolute() => Some(dir.to_owned()),
        Some(_) => {
            return Err(AppError::InvalidInput(
                "Le dossier de téléchargement doit être un chemin absolu.".into(),
            ))
        }
    };

    normalize_sidebar(&mut settings)?;
    settings.global_shortcut = normalize_shortcut(settings.global_shortcut.as_deref())?;
    settings.notifications = settings.notifications.normalized();

    Ok(settings)
}

/// Raccourci global : `None` ou vide → désactivé, sinon une combinaison (au moins un
/// modificateur Ctrl, Alt, Maj ou Super, plus une touche) que le plugin sait lire.
fn normalize_shortcut(raw: Option<&str>) -> AppResult<Option<String>> {
    let raw = match raw.map(str::trim) {
        None | Some("") => return Ok(None),
        Some(raw) => raw,
    };
    shortcut::parse(raw).map_err(|reason| {
        AppError::InvalidInput(format!(
            "Le raccourci « {raw} » n'est pas valide : {reason}. Exemple : Ctrl+Alt+Y."
        ))
    })?;
    Ok(Some(raw.to_owned()))
}

/// Adresses des sites préréglés : seulement ceux qui en ont une à régler ([`uses_site_urls`]),
/// une adresse vide ou égale à celle par défaut est retirée (le site reprend sa valeur par
/// défaut), une adresse invalide est refusée.
fn normalize_site_urls(urls: &BTreeMap<String, String>) -> AppResult<BTreeMap<String, String>> {
    let mut normalized = BTreeMap::new();
    for (id, raw) in urls {
        let id = id.trim();
        let Some(preset) = preset_site(id).filter(|preset| uses_site_urls(preset.id)) else {
            continue;
        };
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let url = normalize_site_url(raw).ok_or_else(|| {
            AppError::InvalidInput(format!(
                "L'adresse de {} n'est pas valide : copiez-la depuis la barre d'adresse de votre navigateur (elle commence par https://).",
                preset.name
            ))
        })?;
        if Some(url.as_str()) != preset.default_url {
            normalized.insert(preset.id.to_owned(), url);
        }
    }
    Ok(normalized)
}

/// Sites ajoutés : les entrées invalides (identifiant, nom vide ou de plus de
/// [`MAX_SITE_NAME_CHARS`] caractères, adresse qui n'est pas en `https://`) et les identifiants
/// en double sont retirés, au plus [`MAX_CUSTOM_SITES`] sont gardés. Une icône inconnue devient
/// [`DEFAULT_SITE_ICON`].
fn normalize_custom_sites(sites: &[CustomSite]) -> Vec<CustomSite> {
    let mut normalized: Vec<CustomSite> = Vec::new();
    for site in sites {
        if normalized.len() == MAX_CUSTOM_SITES {
            break;
        }
        let id = site.id.trim();
        if !is_custom_site_id(id) || normalized.iter().any(|kept| kept.id == id) {
            continue;
        }
        let name = site.name.trim();
        let name_chars = name.chars().count();
        if name_chars == 0 || name_chars > MAX_SITE_NAME_CHARS || name.chars().any(char::is_control)
        {
            continue;
        }
        let Some(url) = normalize_site_url(&site.url) else {
            continue;
        };
        let icon = site.icon.trim();
        let icon = if SITE_ICONS.contains(&icon) {
            icon
        } else {
            DEFAULT_SITE_ICON
        };
        normalized.push(CustomSite {
            id: id.to_owned(),
            name: name.to_owned(),
            url,
            icon: icon.to_owned(),
        });
    }
    normalized
}

/// Adresse d'un site intégré : `https://` avec un hôte, sans identifiants, au plus
/// [`MAX_SITE_URL_CHARS`] caractères. Les paramètres et l'ancre sont gardés.
fn normalize_site_url(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.chars().count() > MAX_SITE_URL_CHARS {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    let valid = url.scheme() == "https"
        && url.host_str().is_some_and(|host| !host.is_empty())
        && url.username().is_empty()
        && url.password().is_none();
    valid.then(|| url.into())
}

/// Barre latérale : ordre complet et sans doublon des rubriques principales et des sites ajoutés
/// (routes inconnues retirées, rubriques manquantes ajoutées à la fin dans l'ordre par défaut,
/// puis les sites ajoutés dans leur ordre), rubriques masquées valides (Paramètres ne peut pas
/// l'être, au moins une rubrique reste visible) et page de démarrage visible, sinon l'accueil.
///
/// À appeler après [`normalize_custom_sites`] : la rubrique d'un site supprimé disparaît.
fn normalize_sidebar(settings: &mut Settings) -> AppResult<()> {
    let custom_routes: Vec<String> = settings
        .custom_sites
        .iter()
        .map(|site| custom_site_route(&site.id))
        .collect();
    let is_known = |route: &str| {
        MAIN_NAV_ROUTES.contains(&route) || custom_routes.iter().any(|custom| custom == route)
    };
    let mut order: Vec<String> = Vec::with_capacity(MAIN_NAV_ROUTES.len() + custom_routes.len());
    let known = settings
        .sidebar_order
        .iter()
        .map(|route| route.trim())
        .chain(MAIN_NAV_ROUTES)
        .chain(custom_routes.iter().map(String::as_str));
    for route in known {
        if is_known(route) && !order.iter().any(|seen| seen == route) {
            order.push(route.to_owned());
        }
    }

    let hidden: Vec<String> = order
        .iter()
        .filter(|route| {
            settings
                .hidden_nav_items
                .iter()
                .any(|hidden| hidden.trim() == route.as_str())
        })
        .cloned()
        .collect();
    if hidden.len() == order.len() {
        return Err(AppError::InvalidInput(
            "Au moins une rubrique doit rester visible dans la barre latérale.".into(),
        ));
    }

    let start = settings.start_page.trim();
    let start_visible = start == SETTINGS_ROUTE
        || (order.iter().any(|route| route == start) && !hidden.iter().any(|route| route == start));
    settings.start_page = if start_visible { start } else { HOME_ROUTE }.to_owned();

    settings.sidebar_order = order;
    settings.hidden_nav_items = hidden;
    Ok(())
}

/// Vérifie qu'une URL de base est une adresse web valide et la renvoie sans `/` final.
/// HTTPS est obligatoire, sauf pour `localhost` (tests).
fn normalize_base_url(raw: &str, label: &str) -> AppResult<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(AppError::InvalidInput(format!(
            "L'adresse de {label} est obligatoire."
        )));
    }
    let invalid = || {
        AppError::InvalidInput(format!(
            "L'adresse de {label} n'est pas valide (exemple : https://exemple.fr)."
        ))
    };
    let url = Url::parse(raw).map_err(|_| invalid())?;
    let host = url.host_str().ok_or_else(invalid)?;
    let is_local = matches!(host, "localhost" | "127.0.0.1" | "[::1]");
    match url.scheme() {
        "https" => {}
        "http" if is_local => {}
        _ => {
            return Err(AppError::InvalidInput(format!(
                "L'adresse de {label} doit commencer par https://."
            )))
        }
    }
    if url.query().is_some() || url.fragment().is_some() || !url.username().is_empty() {
        return Err(invalid());
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

/// Adresse de la page Hyperplanning : vide → `None`, sinon une adresse `http(s)://` avec un
/// hôte. Les paramètres (`?identifiant=…`) sont gardés : Hyperplanning en a souvent besoin.
fn normalize_page_url(raw: Option<&str>) -> AppResult<Option<String>> {
    let raw = match raw.map(str::trim) {
        None | Some("") => return Ok(None),
        Some(raw) => raw,
    };
    let invalid = || {
        AppError::InvalidInput(
            "L'adresse de la page Hyperplanning n'est pas valide : copiez-la depuis la barre d'adresse de votre navigateur (elle commence par https://).".into(),
        )
    };
    let url = Url::parse(raw).map_err(|_| invalid())?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none_or(str::is_empty) {
        return Err(invalid());
    }
    Ok(Some(url.into()))
}

fn apply_autostart(app: &AppHandle, enabled: bool) -> AppResult<()> {
    let autolaunch = app.autolaunch();
    let current = autolaunch
        .is_enabled()
        .map_err(|err| AppError::Internal(format!("démarrage automatique : {err}")))?;
    if current == enabled {
        return Ok(());
    }
    let result = if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    result.map_err(|err| AppError::Internal(format!("démarrage automatique : {err}")))
}

/// Ce que [`restore_autostart`] fait au lancement.
#[derive(Debug, PartialEq, Eq)]
enum AutostartCheck {
    /// Déjà vérifié pour ce nom d'application : rien à faire.
    Done,
    /// Réglage désactivé : noter le nom comme vérifié.
    Record,
    /// Réglage activé : enregistrer le démarrage automatique, puis noter le nom.
    Register,
}

fn autostart_check(
    launch_at_startup: bool,
    checked_name: Option<&str>,
    app_name: &str,
) -> AutostartCheck {
    if checked_name == Some(app_name) {
        AutostartCheck::Done
    } else if launch_at_startup {
        AutostartCheck::Register
    } else {
        AutostartCheck::Record
    }
}

/// Au lancement : réenregistre le démarrage automatique quand `launchAtStartup` est enregistré
/// à `true` et que l'application a changé de nom depuis la dernière vérification.
///
/// L'entrée `HKCU\…\CurrentVersion\Run` de Windows porte le nom de l'application. Quand
/// « Ynov Desk » devient « Ynov Desktop », l'installateur supprime l'ancienne entrée, qui visait
/// l'exécutable désinstallé (voir `windows/installer-hooks.nsh`) : l'application crée ici la
/// sienne au premier lancement. Une seule fois par nom, pour ne pas réactiver à chaque lancement
/// un démarrage automatique désactivé ensuite dans le Gestionnaire des tâches.
///
/// Rien en build de développement : elle partage la base de l'application installée (même
/// identifiant) et ferait viser `target\debug` au démarrage automatique, puis noterait le nom,
/// si bien que l'application installée ne se réenregistrerait plus.
pub fn restore_autostart(app: &AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    let db = app.state::<Db>();
    let checked_name = match db.kv_get::<String>(AUTOSTART_NAME_KEY) {
        Ok(checked_name) => checked_name,
        Err(err) => {
            log::warn!("lecture de {AUTOSTART_NAME_KEY} impossible : {err}");
            return;
        }
    };
    let app_name = &app.package_info().name;
    let launch_at_startup = app.state::<SettingsState>().get().launch_at_startup;
    match autostart_check(launch_at_startup, checked_name.as_deref(), app_name) {
        AutostartCheck::Done => return,
        AutostartCheck::Record => {}
        AutostartCheck::Register => {
            // Réessayé au prochain lancement si Windows refuse : le nom n'est pas noté.
            if let Err(err) = app.autolaunch().enable() {
                log::warn!("réenregistrement du démarrage automatique impossible : {err}");
                return;
            }
            log::info!("démarrage automatique enregistré pour {app_name}");
        }
    }
    if let Err(err) = db.kv_set(AUTOSTART_NAME_KEY, app_name.as_str()) {
        log::warn!("écriture de {AUTOSTART_NAME_KEY} impossible : {err}");
    }
}

/// Réglages courants. `launchAtStartup` reflète l'état réel du démarrage automatique de Windows.
#[tauri::command]
pub fn get_settings(app: AppHandle, state: State<'_, SettingsState>) -> AppResult<Settings> {
    let mut settings = state.get();
    match app.autolaunch().is_enabled() {
        Ok(enabled) => settings.launch_at_startup = enabled,
        Err(err) => log::warn!("lecture du démarrage automatique impossible : {err}"),
    }
    Ok(settings)
}

/// Valide, applique (démarrage automatique) et enregistre les réglages. Renvoie les réglages
/// normalisés tels qu'enregistrés.
#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    db: State<'_, Db>,
    state: State<'_, SettingsState>,
    settings: Settings,
) -> AppResult<Settings> {
    let settings = normalize(settings)?;
    apply_autostart(&app, settings.launch_at_startup)?;
    db.kv_set(SETTINGS_KEY, &settings)?;
    let previous = state.get();
    state.replace(settings.clone());
    // Un raccourci refusé par Windows n'empêche pas l'enregistrement : son motif est dans
    // `get_shortcut_status`.
    shortcut::sync(
        &app,
        previous.global_shortcut.as_deref(),
        settings.global_shortcut.as_deref(),
    );
    // Sites supprimés : leur webview est détruite.
    portal::forget_removed_sites(&app, &previous, &settings);
    if let Err(err) = app.emit(SETTINGS_CHANGED_EVENT, &settings) {
        log::warn!("émission de {SETTINGS_CHANGED_EVENT} impossible : {err}");
    }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Density, TextSize, Theme};

    #[test]
    fn defaults_are_valid_and_already_normalized() {
        let defaults = Settings::default();
        assert_eq!(normalize(defaults.clone()).unwrap(), defaults);
        assert_eq!(defaults.moodle_base_url, "https://moodle.learn.ynov.com");
        assert_eq!(defaults.extranet_base_url, "https://extranet.ynov.com");
    }

    #[test]
    fn base_urls_are_trimmed_and_lose_their_trailing_slash() {
        let settings = normalize(Settings {
            moodle_base_url: "  https://moodle.example.com/moodle/  ".into(),
            extranet_base_url: "https://extranet.ynov.com/".into(),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(
            settings.moodle_base_url,
            "https://moodle.example.com/moodle"
        );
        assert_eq!(settings.extranet_base_url, "https://extranet.ynov.com");
    }

    #[test]
    fn rejects_invalid_or_insecure_urls() {
        for url in [
            "",
            "moodle.learn.ynov.com",
            "ftp://moodle.learn.ynov.com",
            "http://moodle.learn.ynov.com",
            "https://moodle.learn.ynov.com/?a=b",
            "https://user@moodle.learn.ynov.com",
        ] {
            let result = normalize(Settings {
                moodle_base_url: url.into(),
                ..Settings::default()
            });
            assert_eq!(
                result.unwrap_err().kind(),
                "invalidInput",
                "URL acceptée à tort : {url:?}"
            );
        }
        let local = normalize(Settings {
            moodle_base_url: "http://localhost:8080/".into(),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(local.moodle_base_url, "http://localhost:8080");
    }

    #[test]
    fn hyperplanning_url_is_optional_and_must_be_a_web_address() {
        let normalize_hp = |url: Option<&str>| {
            normalize(Settings {
                hyperplanning_url: url.map(str::to_owned),
                ..Settings::default()
            })
            .map(|settings| settings.hyperplanning_url)
        };
        assert_eq!(normalize_hp(None).unwrap(), None);
        assert_eq!(normalize_hp(Some("   ")).unwrap(), None);
        assert_eq!(
            normalize_hp(Some(
                "  https://ynov.index-education.net/hp/etudiant?identifiant=ABC  "
            ))
            .unwrap()
            .as_deref(),
            Some("https://ynov.index-education.net/hp/etudiant?identifiant=ABC")
        );
        assert_eq!(
            normalize_hp(Some("http://hp.exemple.fr"))
                .unwrap()
                .as_deref(),
            Some("http://hp.exemple.fr/")
        );
        for url in [
            "hp.exemple.fr",
            "ftp://hp.exemple.fr",
            "javascript:alert(1)",
            "file:///C:/notes.html",
        ] {
            assert_eq!(
                normalize_hp(Some(url)).unwrap_err().kind(),
                "invalidInput",
                "URL acceptée à tort : {url:?}"
            );
        }
    }

    #[test]
    fn validates_sync_interval_and_download_dir() {
        let too_short = normalize(Settings {
            sync_interval_minutes: 1,
            ..Settings::default()
        });
        assert!(too_short.is_err());

        let blank_dir = normalize(Settings {
            download_dir: Some("   ".into()),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(blank_dir.download_dir, None);

        let relative_dir = normalize(Settings {
            download_dir: Some("cours".into()),
            ..Settings::default()
        });
        assert!(relative_dir.is_err());
    }

    fn routes(list: &[&str]) -> Vec<String> {
        list.iter().map(|&route| route.to_owned()).collect()
    }

    #[test]
    fn default_sidebar_shows_every_item_in_order_and_starts_on_home() {
        let defaults = Settings::default();
        assert_eq!(defaults.sidebar_order, routes(&MAIN_NAV_ROUTES));
        assert!(defaults.hidden_nav_items.is_empty());
        assert_eq!(defaults.start_page, HOME_ROUTE);
        assert_eq!(defaults.accent, Accent::Blue);
        assert_eq!(defaults.text_size, TextSize::Normal);
        assert_eq!(defaults.density, Density::Comfortable);
    }

    #[test]
    fn sidebar_order_drops_unknown_and_duplicate_routes_and_appends_missing_ones() {
        let settings = normalize(Settings {
            sidebar_order: routes(&[
                "/calendar",
                "/inconnu",
                " /courses ",
                "/calendar",
                "/settings",
                "/",
            ]),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(
            settings.sidebar_order,
            routes(&[
                "/calendar",
                "/courses",
                "/",
                "/assignments",
                "/grades",
                "/extranet",
                "/site/mail",
                "/site/teams",
                "/site/onedrive",
            ])
        );

        let empty = normalize(Settings {
            sidebar_order: Vec::new(),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(empty.sidebar_order, routes(&MAIN_NAV_ROUTES));
    }

    fn custom(id: &str, name: &str, url: &str, icon: &str) -> CustomSite {
        CustomSite {
            id: id.into(),
            name: name.into(),
            url: url.into(),
            icon: icon.into(),
        }
    }

    fn ids(sites: &[CustomSite]) -> Vec<&str> {
        sites.iter().map(|site| site.id.as_str()).collect()
    }

    #[test]
    fn custom_sites_are_trimmed_and_kept_when_valid() {
        let settings = normalize(Settings {
            custom_sites: vec![
                custom(
                    " custom-a1 ",
                    "  Wiki de la promo ",
                    " https://wiki.example.com/accueil?tab=1#haut ",
                    " book-open ",
                ),
                custom("custom-b2", "Été", "https://b.example.com", "globe"),
            ],
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(
            settings.custom_sites,
            vec![
                custom(
                    "custom-a1",
                    "Wiki de la promo",
                    "https://wiki.example.com/accueil?tab=1#haut",
                    "book-open"
                ),
                custom("custom-b2", "Été", "https://b.example.com/", "globe"),
            ]
        );
        // Déjà normalisés : inchangés.
        assert_eq!(normalize(settings.clone()).unwrap(), settings);
    }

    #[test]
    fn custom_sites_with_a_bad_url_or_scheme_are_dropped() {
        let settings = normalize(Settings {
            custom_sites: vec![
                custom("custom-ok", "Bon", "https://ok.example.com", "globe"),
                custom("custom-http", "HTTP", "http://site.example.com", "globe"),
                custom("custom-local", "Local", "http://localhost:8080", "globe"),
                custom("custom-js", "Script", "javascript:alert(1)", "globe"),
                custom("custom-file", "Fichier", "file:///C:/x.html", "globe"),
                custom("custom-ftp", "FTP", "ftp://site.example.com", "globe"),
                custom("custom-rel", "Relatif", "site.example.com", "globe"),
                custom("custom-empty", "Vide", "   ", "globe"),
                custom(
                    "custom-user",
                    "Compte",
                    "https://moi:secret@site.example.com",
                    "globe",
                ),
                custom(
                    "custom-long",
                    "Longue",
                    &format!(
                        "https://site.example.com/{}",
                        "a".repeat(MAX_SITE_URL_CHARS)
                    ),
                    "globe",
                ),
            ],
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(ids(&settings.custom_sites), ["custom-ok"]);
    }

    #[test]
    fn custom_sites_need_a_name_of_1_to_40_characters_and_a_custom_id() {
        let forty = "é".repeat(MAX_SITE_NAME_CHARS);
        let forty_one = "é".repeat(MAX_SITE_NAME_CHARS + 1);
        let settings = normalize(Settings {
            custom_sites: vec![
                custom("custom-forty", &forty, "https://a.example.com", "globe"),
                custom("custom-long", &forty_one, "https://b.example.com", "globe"),
                custom("custom-blank", "   ", "https://c.example.com", "globe"),
                custom(
                    "custom-ctrl",
                    "Ligne\nsuivante",
                    "https://d.example.com",
                    "globe",
                ),
                // Identifiants : préfixe `custom-`, `[a-z0-9-]` seulement, jamais un préréglé.
                custom("mail", "Messagerie bis", "https://e.example.com", "globe"),
                custom("custom-", "Sans suffixe", "https://f.example.com", "globe"),
                custom("custom-ABC", "Majuscules", "https://g.example.com", "globe"),
                custom("custom-a/b", "Barre", "https://h.example.com", "globe"),
                custom("", "Sans identifiant", "https://i.example.com", "globe"),
            ],
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(ids(&settings.custom_sites), ["custom-forty"]);
        assert_eq!(settings.custom_sites[0].name, forty);
    }

    #[test]
    fn custom_site_icons_come_from_the_list_and_default_to_globe() {
        let settings = normalize(Settings {
            custom_sites: vec![
                custom("custom-a", "A", "https://a.example.com", "headset"),
                custom("custom-b", "B", "https://b.example.com", "inconnue"),
                custom("custom-c", "C", "https://c.example.com", ""),
                custom("custom-d", "D", "https://d.example.com", "Globe"),
            ],
            ..Settings::default()
        })
        .unwrap();
        let icons: Vec<&str> = settings
            .custom_sites
            .iter()
            .map(|site| site.icon.as_str())
            .collect();
        assert_eq!(icons, ["headset", "globe", "globe", "globe"]);
        for icon in SITE_ICONS {
            assert!(
                crate::models::is_valid_site_id(icon),
                "nom d'icône inattendu : {icon}"
            );
        }
    }

    #[test]
    fn duplicate_custom_site_ids_keep_the_first_and_at_most_20_sites_are_kept() {
        let settings = normalize(Settings {
            custom_sites: vec![
                custom("custom-a", "Premier", "https://a.example.com", "globe"),
                custom("custom-a", "Doublon", "https://b.example.com", "globe"),
                custom(
                    " custom-a ",
                    "Doublon espacé",
                    "https://c.example.com",
                    "globe",
                ),
            ],
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(ids(&settings.custom_sites), ["custom-a"]);
        assert_eq!(settings.custom_sites[0].name, "Premier");

        let many: Vec<CustomSite> = (0..MAX_CUSTOM_SITES + 5)
            .map(|index| {
                custom(
                    &format!("custom-{index}"),
                    &format!("Site {index}"),
                    "https://site.example.com",
                    "globe",
                )
            })
            .collect();
        let settings = normalize(Settings {
            custom_sites: many,
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(settings.custom_sites.len(), MAX_CUSTOM_SITES);
        assert_eq!(settings.custom_sites[19].id, "custom-19");

        // Les entrées invalides ne comptent pas dans la limite.
        let mut with_invalid = vec![custom("custom-x", "", "https://x.example.com", "globe")];
        with_invalid.extend((0..MAX_CUSTOM_SITES).map(|index| {
            custom(
                &format!("custom-{index}"),
                "Site",
                "https://site.example.com",
                "globe",
            )
        }));
        let settings = normalize(Settings {
            custom_sites: with_invalid,
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(settings.custom_sites.len(), MAX_CUSTOM_SITES);
        assert_eq!(settings.custom_sites[0].id, "custom-0");
    }

    #[test]
    fn sidebar_order_merges_custom_sites_and_forgets_deleted_ones() {
        let sites = vec![
            custom("custom-a", "A", "https://a.example.com", "globe"),
            custom("custom-b", "B", "https://b.example.com", "globe"),
        ];
        // Ordre enregistré avant l'ajout de « B » ; « A » placé en tête et masqué, page de
        // démarrage sur « A ».
        let settings = normalize(Settings {
            sidebar_order: routes(&["/site/custom-a", "/", "/site/teams", "/extranet"]),
            hidden_nav_items: routes(&["/site/custom-b", "/site/teams"]),
            start_page: "/site/custom-b".into(),
            custom_sites: sites.clone(),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(
            settings.sidebar_order,
            routes(&[
                "/site/custom-a",
                "/",
                "/site/teams",
                "/extranet",
                "/courses",
                "/assignments",
                "/calendar",
                "/grades",
                "/site/mail",
                "/site/onedrive",
                "/site/custom-b",
            ])
        );
        assert_eq!(
            settings.hidden_nav_items,
            routes(&["/site/teams", "/site/custom-b"])
        );
        // Masqué : la page de démarrage redevient l'accueil.
        assert_eq!(settings.start_page, HOME_ROUTE);

        let start_on_a = normalize(Settings {
            start_page: "/site/custom-a".into(),
            ..settings.clone()
        })
        .unwrap();
        assert_eq!(start_on_a.start_page, "/site/custom-a");

        // « A » supprimé : sa rubrique quitte l'ordre, les masquées et la page de démarrage.
        let deleted = normalize(Settings {
            custom_sites: sites[1..].to_vec(),
            hidden_nav_items: routes(&["/site/custom-a"]),
            ..start_on_a
        })
        .unwrap();
        assert!(!deleted.sidebar_order.contains(&"/site/custom-a".to_owned()));
        assert_eq!(deleted.sidebar_order.len(), MAIN_NAV_ROUTES.len() + 1);
        assert!(deleted.hidden_nav_items.is_empty());
        assert_eq!(deleted.start_page, HOME_ROUTE);

        // Rubrique d'un site qui n'existe pas : ignorée.
        let unknown = normalize(Settings {
            sidebar_order: routes(&["/site/custom-zz", "/site/inconnu"]),
            start_page: "/site/custom-zz".into(),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(unknown.sidebar_order, routes(&MAIN_NAV_ROUTES));
        assert_eq!(unknown.start_page, HOME_ROUTE);
    }

    #[test]
    fn preset_site_urls_default_and_reset_and_must_be_https() {
        let normalize_urls = |pairs: &[(&str, &str)]| {
            normalize(Settings {
                site_urls: pairs
                    .iter()
                    .map(|&(id, url)| (id.to_owned(), url.to_owned()))
                    .collect(),
                ..Settings::default()
            })
            .map(|settings| settings.site_urls)
        };
        let urls = normalize_urls(&[
            ("mail", " https://outlook.office.com/mail/inbox "),
            ("onedrive", "https://ynov-my.sharepoint.com/"),
            // Adresse par défaut (Réinitialiser) ou vide : retirée.
            ("teams", "https://teams.microsoft.com/v2/"),
            // Sites sans adresse dans `siteUrls`, inconnus ou retirés : ignorés.
            ("extranet", "https://autre.example.com"),
            ("hyperplanning", "https://hp.example.com"),
            ("inconnu", "https://x.example.com"),
            ("support", "https://support.ynov.com/portail"),
            ("custom-a", "https://x.example.com"),
        ])
        .unwrap();
        assert_eq!(
            urls.into_iter().collect::<Vec<_>>(),
            [
                (
                    "mail".to_owned(),
                    "https://outlook.office.com/mail/inbox".to_owned()
                ),
                (
                    "onedrive".to_owned(),
                    "https://ynov-my.sharepoint.com/".to_owned()
                ),
            ]
        );
        assert!(normalize_urls(&[("teams", "  ")]).unwrap().is_empty());
        for url in [
            "http://outlook.office.com/mail/",
            "outlook.office.com",
            "javascript:alert(1)",
        ] {
            assert_eq!(
                normalize_urls(&[("mail", url)]).unwrap_err().kind(),
                "invalidInput",
                "URL acceptée à tort : {url:?}"
            );
        }
    }

    #[test]
    fn autostart_is_registered_again_once_under_the_new_app_name() {
        // Premier lancement de « Ynov Desktop » après « Ynov Desk » (aucun nom noté).
        assert_eq!(
            autostart_check(true, None, "Ynov Desktop"),
            AutostartCheck::Register
        );
        assert_eq!(
            autostart_check(false, None, "Ynov Desktop"),
            AutostartCheck::Record
        );
        assert_eq!(
            autostart_check(true, Some("Ynov Desk"), "Ynov Desktop"),
            AutostartCheck::Register
        );
        // Lancements suivants : rien, même si le démarrage automatique a été désactivé depuis
        // dans le Gestionnaire des tâches.
        for launch_at_startup in [true, false] {
            assert_eq!(
                autostart_check(launch_at_startup, Some("Ynov Desktop"), "Ynov Desktop"),
                AutostartCheck::Done
            );
        }
    }

    #[test]
    fn settings_saved_by_0_2_0_keep_urls_sidebar_and_start_page_and_get_the_new_presets() {
        // Réglages enregistrés par la version 0.2.0 : barre latérale personnalisée, sans les
        // nouveaux sites préréglés.
        let saved = r#"{
            "theme": "dark",
            "accent": "blue",
            "textSize": "normal",
            "density": "compact",
            "sidebarOrder": ["/extranet", "/", "/grades", "/courses", "/assignments", "/calendar"],
            "hiddenNavItems": ["/calendar"],
            "startPage": "/extranet",
            "launchAtStartup": false,
            "closeToTray": true,
            "moodleBaseUrl": "https://moodle.learn.ynov.com",
            "extranetBaseUrl": "https://extranet.example.com",
            "hyperplanningUrl": "https://ynov.index-education.net/hp/etudiant?identifiant=ABC",
            "notificationsEnabled": true,
            "syncIntervalMinutes": 30,
            "downloadDir": null
        }"#;
        let settings = load_saved(saved);
        assert_eq!(settings.extranet_base_url, "https://extranet.example.com");
        assert_eq!(
            settings.hyperplanning_url.as_deref(),
            Some("https://ynov.index-education.net/hp/etudiant?identifiant=ABC")
        );
        assert_eq!(
            settings.sidebar_order,
            routes(&[
                "/extranet",
                "/",
                "/grades",
                "/courses",
                "/assignments",
                "/calendar",
                "/site/mail",
                "/site/teams",
                "/site/onedrive",
            ])
        );
        assert_eq!(settings.hidden_nav_items, routes(&["/calendar"]));
        assert_eq!(settings.start_page, "/extranet");
        assert_eq!(settings.accent, Accent::Blue);
        assert_eq!(settings.density, Density::Compact);
        assert_eq!(settings.global_shortcut.as_deref(), Some("Ctrl+Alt+Y"));
        assert!(settings.site_urls.is_empty());
        assert!(settings.custom_sites.is_empty());
    }

    /// Réglages enregistrés (JSON écrit par une version précédente), chargés comme au lancement.
    fn load_saved(saved: &str) -> Settings {
        let db = Db::open_in_memory().unwrap();
        db.kv_set(
            SETTINGS_KEY,
            &serde_json::from_str::<serde_json::Value>(saved).unwrap(),
        )
        .unwrap();
        SettingsState::load_with(&db, no_account).unwrap().get()
    }

    #[test]
    fn settings_saved_by_1_0_0_forget_the_support_site() {
        // Support rangé, masqué, page de démarrage et avec une adresse.
        let settings = load_saved(
            r#"{
                "sidebarOrder": ["/site/support", "/", "/site/mail", "/courses", "/assignments",
                    "/calendar", "/grades", "/extranet", "/site/teams", "/site/onedrive",
                    "/site/custom-wiki"],
                "hiddenNavItems": ["/site/support", "/calendar"],
                "startPage": "/site/support",
                "siteUrls": {
                    "support": "https://support.ynov.com/portail",
                    "mail": "https://outlook.office.com/mail/inbox"
                },
                "customSites": [
                    { "id": "custom-wiki", "name": "Wiki", "url": "https://wiki.example.com/", "icon": "book-open" }
                ]
            }"#,
        );
        assert_eq!(
            settings.sidebar_order,
            routes(&[
                "/",
                "/site/mail",
                "/courses",
                "/assignments",
                "/calendar",
                "/grades",
                "/extranet",
                "/site/teams",
                "/site/onedrive",
                "/site/custom-wiki",
            ])
        );
        assert_eq!(settings.hidden_nav_items, routes(&["/calendar"]));
        assert_eq!(settings.start_page, HOME_ROUTE);
        assert_eq!(
            settings.site_urls.into_iter().collect::<Vec<_>>(),
            [(
                "mail".to_owned(),
                "https://outlook.office.com/mail/inbox".to_owned()
            )]
        );
        assert_eq!(ids(&settings.custom_sites), ["custom-wiki"]);

        // Support était la seule rubrique visible : toutes redeviennent visibles.
        let mut hidden: Vec<&str> = MAIN_NAV_ROUTES.to_vec();
        hidden.push("/site/custom-wiki");
        let only_support = load_saved(&format!(
            r#"{{
                "hiddenNavItems": {},
                "startPage": " /site/support ",
                "customSites": [
                    {{ "id": "custom-wiki", "name": "Wiki", "url": "https://wiki.example.com/", "icon": "globe" }}
                ]
            }}"#,
            serde_json::to_string(&hidden).unwrap()
        ));
        assert!(only_support.hidden_nav_items.is_empty());
        assert_eq!(only_support.start_page, HOME_ROUTE);
        assert_eq!(only_support.sidebar_order.len(), MAIN_NAV_ROUTES.len() + 1);

        // Réglages invalides par ailleurs (gardés sans normalisation) : Support disparaît aussi.
        let invalid = load_saved(
            r#"{
                "syncIntervalMinutes": 1,
                "sidebarOrder": ["/", "/site/support"],
                "hiddenNavItems": ["/site/support"],
                "startPage": "/site/support",
                "siteUrls": { "support": "https://support.ynov.com/" }
            }"#,
        );
        assert_eq!(invalid.sync_interval_minutes, 1);
        assert_eq!(invalid.sidebar_order, routes(&["/"]));
        assert!(invalid.hidden_nav_items.is_empty());
        assert_eq!(invalid.start_page, HOME_ROUTE);
        assert!(invalid.site_urls.is_empty());
    }

    #[test]
    fn saved_settings_that_fail_validation_are_loaded_as_they_are() {
        let db = Db::open_in_memory().unwrap();
        let saved = Settings {
            sync_interval_minutes: 1,
            sidebar_order: routes(&["/calendar"]),
            ..Settings::default()
        };
        db.kv_set(SETTINGS_KEY, &saved).unwrap();
        assert_eq!(
            SettingsState::load_with(&db, no_account).unwrap().get(),
            saved
        );
    }

    #[test]
    fn hidden_items_are_valid_main_routes_and_one_stays_visible() {
        let settings = normalize(Settings {
            sidebar_order: routes(&["/extranet", "/grades"]),
            hidden_nav_items: routes(&["/grades", "/settings", "/inconnu", "/extranet", "/grades"]),
            ..Settings::default()
        })
        .unwrap();
        // Paramètres ne peut pas être masqué ; ordre de la barre, sans doublon.
        assert_eq!(settings.hidden_nav_items, routes(&["/extranet", "/grades"]));

        let all_hidden = normalize(Settings {
            hidden_nav_items: routes(&MAIN_NAV_ROUTES),
            ..Settings::default()
        });
        assert_eq!(all_hidden.unwrap_err().kind(), "invalidInput");

        let one_left = normalize(Settings {
            hidden_nav_items: routes(&MAIN_NAV_ROUTES[1..]),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(one_left.hidden_nav_items.len(), MAIN_NAV_ROUTES.len() - 1);
    }

    #[test]
    fn start_page_falls_back_to_home_when_hidden_or_unknown() {
        let start = |page: &str, hidden: &[&str]| {
            normalize(Settings {
                start_page: page.into(),
                hidden_nav_items: routes(hidden),
                ..Settings::default()
            })
            .unwrap()
            .start_page
        };
        assert_eq!(start("/calendar", &[]), "/calendar");
        assert_eq!(start(" /grades ", &[]), "/grades");
        assert_eq!(start("/settings", &["/courses"]), "/settings");
        assert_eq!(start("/calendar", &["/calendar"]), "/");
        assert_eq!(start("/inconnu", &[]), "/");
        assert_eq!(start("", &[]), "/");
        assert_eq!(start("https://exemple.fr", &[]), "/");
        // Accueil masqué : il reste la page de repli.
        assert_eq!(start("/", &["/"]), "/");
    }

    #[test]
    fn global_shortcut_defaults_to_ctrl_alt_y_and_stays_normalized() {
        let defaults = Settings::default();
        assert_eq!(defaults.global_shortcut.as_deref(), Some("Ctrl+Alt+Y"));
        let settings = normalize(Settings {
            global_shortcut: Some("  Ctrl+Shift+K ".into()),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(settings.global_shortcut.as_deref(), Some("Ctrl+Shift+K"));
    }

    #[test]
    fn global_shortcut_null_or_blank_means_off() {
        for value in [None, Some(""), Some("   ")] {
            let settings = normalize(Settings {
                global_shortcut: value.map(str::to_owned),
                ..Settings::default()
            })
            .unwrap();
            assert_eq!(settings.global_shortcut, None, "{value:?}");
        }
    }

    #[test]
    fn global_shortcut_needs_a_modifier_and_a_key_the_plugin_accepts() {
        for value in [
            "Y",
            "F5",
            "Ctrl",
            "Ctrl+Alt",
            "Ctrl+",
            "Ctrl+Y+Z",
            "Ctrl+Alt+Inconnue",
            "n'importe quoi",
        ] {
            let result = normalize(Settings {
                global_shortcut: Some(value.into()),
                ..Settings::default()
            });
            assert_eq!(
                result.unwrap_err().kind(),
                "invalidInput",
                "raccourci accepté à tort : {value:?}"
            );
        }
        for value in ["Ctrl+Alt+Y", "Alt+Space", "Super+Shift+F12", "Ctrl+Comma"] {
            let result = normalize(Settings {
                global_shortcut: Some(value.into()),
                ..Settings::default()
            });
            assert!(result.is_ok(), "raccourci refusé à tort : {value:?}");
        }
    }

    #[test]
    fn notifications_default_to_every_type_15_minutes_and_24_hours() {
        let defaults = Settings::default();
        assert!(defaults.notifications_enabled);
        assert_eq!(
            defaults.notifications,
            NotificationSettings {
                courses: true,
                deadlines: true,
                grades: true,
                moodle: true,
                course_reminder_minutes: 15,
                due_reminder_hours: 24,
            }
        );
        assert_eq!(
            serde_json::to_value(&defaults.notifications).unwrap(),
            serde_json::json!({
                "courses": true,
                "deadlines": true,
                "grades": true,
                "moodle": true,
                "courseReminderMinutes": 15,
                "dueReminderHours": 24,
            })
        );
    }

    #[test]
    fn settings_saved_by_1_0_0_get_the_default_notifications() {
        // Avant la 1.1 : seulement l'interrupteur général.
        let settings = load_saved(r#"{ "notificationsEnabled": false, "theme": "dark" }"#);
        assert!(!settings.notifications_enabled);
        assert_eq!(settings.notifications, NotificationSettings::default());
        assert_eq!(settings.theme, Theme::Dark);

        // Réglages partiels ou écrits par une version plus récente : le reste par défaut.
        let settings = load_saved(
            r#"{ "notifications": { "grades": false, "dueReminderHours": 48, "sound": true } }"#,
        );
        assert!(settings.notifications_enabled);
        assert_eq!(
            settings.notifications,
            NotificationSettings {
                grades: false,
                due_reminder_hours: 48,
                ..NotificationSettings::default()
            }
        );

        // Illisibles : valeurs par défaut, sans perdre les autres réglages.
        let settings = load_saved(r#"{ "notifications": "off", "theme": "dark" }"#);
        assert_eq!(settings.notifications, NotificationSettings::default());
        assert_eq!(settings.theme, Theme::Dark);
    }

    #[test]
    fn reminder_delays_outside_the_proposed_values_fall_back_to_the_defaults() {
        for (minutes, hours) in [(5, 24), (10, 48), (15, 168), (30, 24)] {
            let notifications = NotificationSettings {
                course_reminder_minutes: minutes,
                due_reminder_hours: hours,
                ..NotificationSettings::default()
            };
            let settings = normalize(Settings {
                notifications: notifications.clone(),
                ..Settings::default()
            })
            .unwrap();
            assert_eq!(settings.notifications, notifications);
        }

        let odd = NotificationSettings {
            courses: false,
            course_reminder_minutes: 0,
            due_reminder_hours: 1_000,
            ..NotificationSettings::default()
        };
        assert_eq!(odd.course_reminder_minutes(), 15);
        assert_eq!(odd.due_reminder_hours(), 24);
        let settings = normalize(Settings {
            notifications: odd,
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(
            settings.notifications,
            NotificationSettings {
                courses: false,
                ..NotificationSettings::default()
            }
        );
    }

    #[test]
    fn state_loads_saved_settings() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(
            SettingsState::load_with(&db, no_account).unwrap().get(),
            Settings::default()
        );

        let saved = Settings {
            theme: Theme::Dark,
            ..Settings::default()
        };
        db.kv_set(SETTINGS_KEY, &saved).unwrap();
        let state = SettingsState::load_with(&db, no_account).unwrap();
        assert_eq!(state.get(), saved);

        state.replace(Settings::default());
        assert_eq!(state.get().theme, Theme::System);
    }

    /// Aucun compte YNOV dans le Gestionnaire d'identification.
    fn no_account() -> bool {
        false
    }

    fn saved_settings(db: &Db) -> Option<serde_json::Value> {
        db.kv_get::<serde_json::Value>(SETTINGS_KEY).unwrap()
    }

    #[test]
    fn onboarding_is_not_completed_by_default_and_reads_its_camel_case_field() {
        assert!(!Settings::default().onboarding_completed);
        let json = serde_json::to_value(Settings {
            onboarding_completed: true,
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(json["onboardingCompleted"], serde_json::Value::Bool(true));
        let read: Settings =
            serde_json::from_value(serde_json::json!({ "onboardingCompleted": true })).unwrap();
        assert!(read.onboarding_completed);
        // Réglages d'une version précédente : champ absent → false.
        let old: Settings = serde_json::from_value(serde_json::json!({ "theme": "dark" })).unwrap();
        assert!(!old.onboarding_completed);
    }

    #[test]
    fn accents_of_1_x_become_the_nearest_da_v2_colour() {
        for (saved, expected) in [
            ("violet", Accent::Indigo),
            ("blue", Accent::Blue),
            ("cyan", Accent::Turquoise),
            ("green", Accent::Green),
            ("orange", Accent::Orange),
            ("rose", Accent::Rose),
            ("red", Accent::Rose),
            ("slate", Accent::Blue),
        ] {
            let db = Db::open_in_memory().unwrap();
            db.kv_set(
                SETTINGS_KEY,
                &serde_json::json!({ "theme": "dark", "accent": saved }),
            )
            .unwrap();
            let settings = SettingsState::load_with(&db, no_account).unwrap().get();
            assert_eq!(settings.accent, expected, "accent 1.x « {saved} »");
            assert_eq!(settings.theme, Theme::Dark);
            assert_eq!(
                db.kv_get::<u32>(ACCENT_PALETTE_KEY).unwrap(),
                Some(ACCENT_PALETTE)
            );
            // Relu au lancement suivant : la conversion est faite une fois pour toutes.
            let again = SettingsState::load_with(&db, no_account).unwrap().get();
            assert_eq!(again.accent, expected, "accent 1.x « {saved} », relu");
        }
        // L'ancien violet converti est enregistré sous son nouveau nom.
        let db = Db::open_in_memory().unwrap();
        db.kv_set(SETTINGS_KEY, &serde_json::json!({ "accent": "violet" }))
            .unwrap();
        SettingsState::load_with(&db, no_account).unwrap();
        assert_eq!(saved_settings(&db).unwrap()["accent"], "indigo");
    }

    #[test]
    fn violet_chosen_since_2_0_stays_violet() {
        // Premier lancement : la palette est notée, puis Violet est choisi et enregistré.
        let db = Db::open_in_memory().unwrap();
        SettingsState::load_with(&db, no_account).unwrap();
        db.kv_set(
            SETTINGS_KEY,
            &Settings {
                accent: Accent::Violet,
                ..Settings::default()
            },
        )
        .unwrap();
        let settings = SettingsState::load_with(&db, no_account).unwrap().get();
        assert_eq!(settings.accent, Accent::Violet);
        assert_eq!(saved_settings(&db).unwrap()["accent"], "violet");
    }

    #[test]
    fn accents_default_to_blue_and_use_the_da_v2_names() {
        assert_eq!(Settings::default().accent, Accent::Blue);
        for (accent, name) in [
            (Accent::Blue, "blue"),
            (Accent::Green, "green"),
            (Accent::Turquoise, "turquoise"),
            (Accent::Indigo, "indigo"),
            (Accent::Violet, "violet"),
            (Accent::Rose, "rose"),
            (Accent::Orange, "orange"),
        ] {
            let json = serde_json::to_value(Settings {
                accent,
                ..Settings::default()
            })
            .unwrap();
            assert_eq!(json["accent"], name);
            let read: Settings = serde_json::from_value(json).unwrap();
            assert_eq!(read.accent, accent);
        }
        // Valeur inconnue ou d'un autre type : accent par défaut, le reste est gardé.
        for unknown in [serde_json::json!("chartreuse"), serde_json::json!(3)] {
            let read: Settings =
                serde_json::from_value(serde_json::json!({ "theme": "light", "accent": unknown }))
                    .unwrap();
            assert_eq!(read.accent, Accent::Blue);
            assert_eq!(read.theme, Theme::Light);
        }
    }

    #[test]
    fn first_launch_shows_the_onboarding_and_writes_nothing() {
        let db = Db::open_in_memory().unwrap();
        let settings = SettingsState::load_with(&db, no_account).unwrap().get();
        assert!(!settings.onboarding_completed);
        assert_eq!(saved_settings(&db), None);
    }

    #[test]
    fn existing_user_with_a_moodle_session_skips_the_onboarding() {
        let db = Db::open_in_memory().unwrap();
        // Réglages et session écrits par la 1.0.0 (sans `onboardingCompleted`).
        db.kv_set(
            SETTINGS_KEY,
            &serde_json::json!({ "theme": "dark", "accent": "blue" }),
        )
        .unwrap();
        db.kv_set(
            SESSION_KV_KEY,
            &serde_json::json!({ "siteUrl": "https://moodle.learn.ynov.com", "username": "jdupont" }),
        )
        .unwrap();

        let settings = SettingsState::load_with(&db, no_account).unwrap().get();
        assert!(settings.onboarding_completed);
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.accent, Accent::Blue);
        // Enregistré : une déconnexion de Moodle plus tard ne relance pas l'assistant.
        assert_eq!(
            saved_settings(&db).unwrap()["onboardingCompleted"],
            serde_json::Value::Bool(true)
        );
        db.kv_delete(SESSION_KV_KEY).unwrap();
        assert!(
            SettingsState::load_with(&db, no_account)
                .unwrap()
                .get()
                .onboarding_completed
        );
    }

    #[test]
    fn existing_user_with_a_ynov_account_skips_the_onboarding() {
        let db = Db::open_in_memory().unwrap();
        let settings = SettingsState::load_with(&db, || true).unwrap().get();
        assert!(settings.onboarding_completed);
        assert_eq!(
            saved_settings(&db).unwrap()["onboardingCompleted"],
            serde_json::Value::Bool(true)
        );
    }

    #[test]
    fn saved_settings_without_any_account_still_show_the_onboarding() {
        let db = Db::open_in_memory().unwrap();
        db.kv_set(SETTINGS_KEY, &serde_json::json!({ "theme": "light" }))
            .unwrap();
        let settings = SettingsState::load_with(&db, no_account).unwrap().get();
        assert!(!settings.onboarding_completed);
        assert_eq!(settings.theme, Theme::Light);
    }

    #[test]
    fn completed_onboarding_does_not_read_the_credential_manager() {
        let db = Db::open_in_memory().unwrap();
        db.kv_set(
            SETTINGS_KEY,
            &Settings {
                onboarding_completed: true,
                ..Settings::default()
            },
        )
        .unwrap();
        let settings = SettingsState::load_with(&db, || {
            panic!("le Gestionnaire d'identification ne doit pas être lu")
        })
        .unwrap()
        .get();
        assert!(settings.onboarding_completed);
    }
}
