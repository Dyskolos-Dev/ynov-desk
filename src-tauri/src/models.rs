//! Types partagés entre le backend et le frontend (contrat IPC).
//!
//! Règles :
//! - tous les types sont sérialisés en camelCase ;
//! - `Option<T>` devient `T | null` côté TypeScript ;
//! - les dates `DateTime<Utc>` sont des chaînes ISO 8601 (RFC 3339) en UTC ;
//! - toute modification ici doit être reportée à l'identique dans `src/lib/api/types.ts`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Authentification
// ---------------------------------------------------------------------------

/// Service distant auquel l'utilisateur peut se connecter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuthService {
    Moodle,
    Extranet,
}

/// Session ouverte sur un service. Les jetons et cookies ne transitent jamais vers le
/// frontend : ils restent dans le coffre de secrets (voir `secrets.rs`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub service: AuthService,
    /// URL de base du site sur lequel la session est ouverte.
    pub site_url: String,
    pub user_id: Option<String>,
    pub username: Option<String>,
    pub full_name: Option<String>,
    pub avatar_url: Option<String>,
    pub authenticated_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}

/// État de connexion global : `null` = non connecté au service.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthState {
    pub moodle: Option<Session>,
    /// Toujours `null` : l'extranet s'affiche dans l'application (voir `crate::portal`) et sa
    /// connexion se fait sur le site lui-même, sans session gérée par Ynov Desk.
    pub extranet: Option<Session>,
}

// ---------------------------------------------------------------------------
// Moodle
// ---------------------------------------------------------------------------

/// Cours Moodle auquel l'utilisateur est inscrit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Course {
    pub id: i64,
    pub short_name: String,
    pub full_name: String,
    /// Résumé HTML fourni par Moodle (à assainir avant affichage).
    pub summary: Option<String>,
    pub category_name: Option<String>,
    pub image_url: Option<String>,
    /// Lien vers le cours dans Moodle.
    pub view_url: String,
    /// Progression en pourcentage (0 à 100), si le suivi d'achèvement est actif.
    pub progress: Option<f64>,
    pub start_date: Option<DateTime<Utc>>,
    pub end_date: Option<DateTime<Utc>>,
    pub last_access: Option<DateTime<Utc>>,
    pub is_favourite: bool,
    pub hidden: bool,
}

/// Section (thème, semaine…) d'un cours.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CourseSection {
    pub id: i64,
    /// Position de la section dans le cours (0 = section générale).
    pub number: u32,
    pub name: String,
    /// Résumé HTML de la section.
    pub summary: Option<String>,
    pub visible: bool,
    pub modules: Vec<CourseModule>,
}

/// Activité ou ressource d'une section (fichier, devoir, lien, dossier…).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CourseModule {
    pub id: i64,
    pub name: String,
    /// Type de module Moodle (`resource`, `folder`, `url`, `assign`, `page`, `forum`, `quiz`…).
    pub mod_name: String,
    pub url: Option<String>,
    /// Description HTML du module.
    pub description: Option<String>,
    pub visible: bool,
    /// État d'achèvement, si le suivi est actif pour ce module.
    pub completed: Option<bool>,
    pub files: Vec<MoodleFile>,
}

/// Fichier attaché à un module Moodle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoodleFile {
    pub file_name: String,
    /// Chemin du fichier dans le module (`/` ou `/sous-dossier/`).
    pub file_path: String,
    /// Taille en octets.
    pub file_size: u64,
    pub file_url: String,
    pub mime_type: Option<String>,
    pub time_modified: Option<DateTime<Utc>>,
    /// Chemin local absolu si le fichier a déjà été téléchargé.
    pub local_path: Option<String>,
}

/// Statut de remise d'un devoir, tel que renvoyé par Moodle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SubmissionStatus {
    /// Rien n'a encore été remis.
    New,
    /// Brouillon enregistré, non envoyé.
    Draft,
    Submitted,
    /// Remise rouverte par l'enseignant.
    Reopened,
    #[serde(other)]
    Unknown,
}

/// Devoir Moodle (`mod_assign`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    pub id: i64,
    pub course_id: i64,
    pub course_name: Option<String>,
    pub name: String,
    /// Consignes HTML.
    pub description: Option<String>,
    pub due_date: Option<DateTime<Utc>>,
    pub cutoff_date: Option<DateTime<Utc>>,
    pub submission_status: SubmissionStatus,
    pub graded: bool,
    /// Note affichable (ex. `15,5 / 20`), si notée.
    pub grade: Option<String>,
    pub url: Option<String>,
}

/// Notification Moodle (messages, devoirs notés, annonces…).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoodleNotification {
    pub id: i64,
    pub subject: String,
    /// Contenu texte court.
    pub message: Option<String>,
    pub url: Option<String>,
    /// Composant Moodle émetteur (ex. `mod_assign`).
    pub component: Option<String>,
    pub read: bool,
    pub created_at: DateTime<Utc>,
}

// ---------------------------------------------------------------------------
// Notes Moodle (les notes officielles se consultent sur Hyperplanning, voir `crate::portal`)
// ---------------------------------------------------------------------------

/// Provenance d'une note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GradeSource {
    Moodle,
}

/// Note d'une évaluation Moodle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Grade {
    /// Identifiant unique, stable pour une même source.
    pub id: String,
    pub source: GradeSource,
    pub course_id: Option<i64>,
    pub course_name: String,
    pub item_name: String,
    /// Période (semestre, bloc…), si connue.
    pub period: Option<String>,
    /// Valeur numérique, si la note est numérique.
    pub value: Option<f64>,
    /// Texte affiché tel quel (ex. `A`, `Absent`, `14,50`).
    pub display_value: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub percentage: Option<f64>,
    pub coefficient: Option<f64>,
    pub feedback: Option<String>,
    pub graded_at: Option<DateTime<Utc>>,
}

// ---------------------------------------------------------------------------
// Calendrier
// ---------------------------------------------------------------------------

/// Origine d'un événement de calendrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EventSource {
    Moodle,
    Ical,
}

/// Événement affiché dans le calendrier unifié.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    /// Identifiant unique, stable pour une même source.
    pub id: String,
    pub source: EventSource,
    /// Abonnement iCal d'origine quand `source` vaut `ical`.
    pub subscription_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub start: DateTime<Utc>,
    pub end: Option<DateTime<Utc>>,
    pub all_day: bool,
    /// Couleur CSS (ex. `#6366f1`).
    pub color: Option<String>,
    pub url: Option<String>,
    pub course_id: Option<i64>,
}

/// Abonnement à un calendrier iCal externe (Hyperplanning, Google Agenda…).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IcalSubscription {
    pub id: String,
    pub name: String,
    pub url: String,
    /// Couleur CSS (ex. `#6366f1`).
    pub color: String,
    pub enabled: bool,
    pub last_sync_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
}

// ---------------------------------------------------------------------------
// Sites intégrés (extranet, Hyperplanning)
// ---------------------------------------------------------------------------

/// Site affiché dans la fenêtre principale (voir `crate::portal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PortalKind {
    /// Extranet YNOV (`Settings::extranet_base_url`).
    Extranet,
    /// Page Hyperplanning des notes (`Settings::hyperplanning_url`).
    Hyperplanning,
}

/// Zone occupée par un site intégré, en pixels logiques (CSS) depuis le coin haut gauche de
/// la zone cliente de la fenêtre principale.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Charge utile de l'événement `portal-page-load` : début ou fin du chargement d'une page
/// dans un site intégré.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalPageLoad {
    pub kind: PortalKind,
    pub url: String,
    /// `true` au début du chargement, `false` à la fin.
    pub loading: bool,
}

/// Compte YNOV enregistré pour remplir la connexion `sso.ynov.com` des sites intégrés (voir
/// `crate::portal::sso`). Ne contient jamais le mot de passe.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YnovSsoStatus {
    /// Adresse e-mail enregistrée, `null` sans compte.
    pub email: Option<String>,
    /// `true` si un mot de passe est enregistré.
    pub has_password: bool,
}

// ---------------------------------------------------------------------------
// Réglages, synchronisation, mises à jour
// ---------------------------------------------------------------------------

/// Thème de l'interface.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    /// Suit le thème de Windows.
    #[default]
    System,
    Light,
    Dark,
}

/// Couleur d'accent de l'interface (boutons, liens, badges, anneau de focus).
///
/// Comme `TextSize` et `Density`, une valeur inconnue (réglages écrits par une version plus
/// récente) redevient la valeur par défaut au chargement (voir [`unknown_as_default`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Accent {
    #[default]
    Violet,
    Blue,
    Cyan,
    Green,
    Orange,
    Rose,
    Red,
    Slate,
}

/// Taille du texte de l'interface (échelle de la taille de police racine).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextSize {
    Small,
    #[default]
    Normal,
    Large,
}

/// Densité de l'interface : marges et espacements.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

/// Rubriques principales de la barre latérale, dans l'ordre par défaut (miroir de `MAIN_NAV`
/// dans `src/lib/components/layout/nav.ts`). Paramètres n'en fait pas partie : il reste
/// toujours visible, en bas de la barre.
pub const MAIN_NAV_ROUTES: [&str; 6] = [
    "/",
    "/courses",
    "/assignments",
    "/calendar",
    "/grades",
    "/extranet",
];
/// Rubrique Paramètres (ne peut pas être masquée).
pub const SETTINGS_ROUTE: &str = "/settings";
/// Page d'accueil, page de démarrage par défaut et de repli.
pub const HOME_ROUTE: &str = "/";

/// Raccourci global par défaut qui affiche ou masque la fenêtre (miroir de
/// `DEFAULT_GLOBAL_SHORTCUT` dans `src/lib/components/settings/shortcut.ts`).
pub const DEFAULT_GLOBAL_SHORTCUT: &str = "Ctrl+Alt+Y";

/// État du raccourci global : `registered` vaut `false` s'il est désactivé ou si Windows ne l'a
/// pas accepté (alors `error` explique pourquoi, en français).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutStatus {
    pub registered: bool,
    pub error: Option<String>,
}

/// Réglages de l'application, persistés en base (voir `settings.rs`).
///
/// Les champs absents à la désérialisation prennent leur valeur par défaut, ce qui
/// permet d'ajouter des réglages sans casser les données existantes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: Theme,
    #[serde(deserialize_with = "unknown_as_default")]
    pub accent: Accent,
    #[serde(deserialize_with = "unknown_as_default")]
    pub text_size: TextSize,
    #[serde(deserialize_with = "unknown_as_default")]
    pub density: Density,
    /// Ordre des rubriques principales de la barre latérale (routes de [`MAIN_NAV_ROUTES`]).
    pub sidebar_order: Vec<String>,
    /// Rubriques principales masquées dans la barre latérale (au moins une reste visible).
    pub hidden_nav_items: Vec<String>,
    /// Page ouverte au lancement : une rubrique visible ou Paramètres, sinon l'accueil (`/`).
    pub start_page: String,
    /// Lancer l'application à l'ouverture de session Windows (réduite dans la zone de notification).
    pub launch_at_startup: bool,
    /// Fermer la fenêtre la réduit dans la zone de notification au lieu de quitter.
    pub close_to_tray: bool,
    /// Raccourci clavier global qui affiche ou masque la fenêtre (ex. `Ctrl+Alt+Y`) ;
    /// `null` = désactivé. Voir `crate::shortcut`.
    pub global_shortcut: Option<String>,
    /// URL de base de Moodle, sans `/` final.
    pub moodle_base_url: String,
    /// URL de base de l'extranet, sans `/` final. Page d'accueil du site intégré « Extranet ».
    pub extranet_base_url: String,
    /// Adresse de la page Hyperplanning des notes (`http(s)://…`, paramètres compris) ;
    /// `null` tant que l'utilisateur ne l'a pas renseignée.
    pub hyperplanning_url: Option<String>,
    pub notifications_enabled: bool,
    /// Intervalle de synchronisation en arrière-plan, en minutes (5 à 1440).
    pub sync_interval_minutes: u32,
    /// Dossier de téléchargement des fichiers de cours ; `null` = dossier par défaut.
    pub download_dir: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            accent: Accent::Violet,
            text_size: TextSize::Normal,
            density: Density::Comfortable,
            sidebar_order: MAIN_NAV_ROUTES
                .iter()
                .map(|&route| route.to_owned())
                .collect(),
            hidden_nav_items: Vec::new(),
            start_page: HOME_ROUTE.to_owned(),
            launch_at_startup: false,
            close_to_tray: true,
            global_shortcut: Some(DEFAULT_GLOBAL_SHORTCUT.to_owned()),
            moodle_base_url: "https://moodle.learn.ynov.com".to_owned(),
            extranet_base_url: "https://extranet.ynov.com".to_owned(),
            hyperplanning_url: None,
            notifications_enabled: true,
            sync_interval_minutes: 30,
            download_dir: None,
        }
    }
}

/// Lit une valeur de réglage d'apparence ; une valeur inconnue (réglages écrits par une version
/// plus récente) donne la valeur par défaut au lieu de faire échouer le chargement de tous les
/// réglages.
fn unknown_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).unwrap_or_default())
}

/// État d'une synchronisation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncState {
    #[default]
    Idle,
    Running,
    Success,
    Error,
}

/// Avancement ou résultat d'une synchronisation (fichiers de cours, calendriers…).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub state: SyncState,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub items_total: u32,
    pub items_done: u32,
    /// Message d'information ou d'erreur.
    pub message: Option<String>,
}

/// Charge utile de l'événement `sync-progress` : avancement de la synchronisation
/// des fichiers d'un cours.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncProgress {
    pub course_id: i64,
    pub status: SyncStatus,
    /// Fichier en cours de téléchargement, s'il y en a un.
    pub current_file: Option<String>,
}

/// Résultat d'une recherche de mise à jour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    /// Version disponible, si `available`.
    pub version: Option<String>,
    /// Notes de version (Markdown).
    pub notes: Option<String>,
    /// Date de publication (ISO 8601), si fournie par le serveur.
    pub date: Option<String>,
}

/// Progression du téléchargement d'une mise à jour, émise avec l'événement
/// [`crate::updater::UPDATE_PROGRESS_EVENT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    /// Octets téléchargés.
    pub downloaded: u64,
    /// Taille totale en octets, si connue.
    pub total: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn enums_use_camel_case() {
        assert_eq!(serde_json::to_value(EventSource::Ical).unwrap(), "ical");
        assert_eq!(
            serde_json::to_value(PortalKind::Hyperplanning).unwrap(),
            "hyperplanning"
        );
        assert_eq!(serde_json::to_value(SyncState::Running).unwrap(), "running");
        assert_eq!(serde_json::to_value(Theme::System).unwrap(), "system");
        assert_eq!(
            serde_json::to_value(SubmissionStatus::Reopened).unwrap(),
            "reopened"
        );
        let unknown: SubmissionStatus = serde_json::from_value("marked".into()).unwrap();
        assert_eq!(unknown, SubmissionStatus::Unknown);
    }

    #[test]
    fn structs_use_camel_case_and_iso_dates() {
        let event = CalendarEvent {
            id: "e1".into(),
            source: EventSource::Ical,
            subscription_id: Some("s1".into()),
            title: "Cours".into(),
            description: None,
            location: None,
            start: Utc.with_ymd_and_hms(2026, 9, 1, 8, 30, 0).unwrap(),
            end: None,
            all_day: false,
            color: None,
            url: None,
            course_id: None,
        };
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["subscriptionId"], "s1");
        assert_eq!(json["allDay"], false);
        assert_eq!(json["start"], "2026-09-01T08:30:00Z");
        assert!(json["courseId"].is_null());
    }

    #[test]
    fn settings_fill_missing_fields_with_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(
            settings.moodle_base_url,
            Settings::default().moodle_base_url
        );
        assert!(settings.close_to_tray);
        assert_eq!(settings.hyperplanning_url, None);
    }

    #[test]
    fn global_shortcut_defaults_when_absent_and_null_means_off() {
        // Réglages enregistrés avant le raccourci global : valeur par défaut.
        let old: Settings = serde_json::from_str(r#"{"theme":"dark","closeToTray":true}"#).unwrap();
        assert_eq!(old.global_shortcut.as_deref(), Some("Ctrl+Alt+Y"));
        assert_eq!(Settings::default().global_shortcut, old.global_shortcut);

        let off: Settings = serde_json::from_str(r#"{"globalShortcut":null}"#).unwrap();
        assert_eq!(off.global_shortcut, None);
        let json = serde_json::to_value(&off).unwrap();
        assert!(json["globalShortcut"].is_null());

        let custom: Settings =
            serde_json::from_str(r#"{"globalShortcut":"Ctrl+Shift+K"}"#).unwrap();
        assert_eq!(custom.global_shortcut.as_deref(), Some("Ctrl+Shift+K"));
    }

    #[test]
    fn settings_saved_before_hyperplanning_still_load() {
        // Réglages enregistrés par la version 0.1.0, sans `hyperplanningUrl`.
        let saved = r#"{
            "theme": "light",
            "launchAtStartup": true,
            "closeToTray": false,
            "moodleBaseUrl": "https://moodle.example.com",
            "extranetBaseUrl": "https://extranet.example.com",
            "notificationsEnabled": false,
            "syncIntervalMinutes": 60,
            "downloadDir": null
        }"#;
        let settings: Settings = serde_json::from_str(saved).unwrap();
        assert_eq!(settings.extranet_base_url, "https://extranet.example.com");
        assert_eq!(settings.sync_interval_minutes, 60);
        assert_eq!(settings.hyperplanning_url, None);
        let json = serde_json::to_value(&settings).unwrap();
        assert!(json["hyperplanningUrl"].is_null());
    }

    #[test]
    fn settings_saved_before_personalisation_get_default_appearance_and_sidebar() {
        // Réglages enregistrés avant l'accent, la taille du texte, la densité et la barre latérale.
        let saved = r#"{
            "theme": "dark",
            "launchAtStartup": false,
            "closeToTray": true,
            "moodleBaseUrl": "https://moodle.learn.ynov.com",
            "extranetBaseUrl": "https://extranet.ynov.com",
            "hyperplanningUrl": null,
            "notificationsEnabled": true,
            "syncIntervalMinutes": 30,
            "downloadDir": null
        }"#;
        let settings: Settings = serde_json::from_str(saved).unwrap();
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.accent, Accent::Violet);
        assert_eq!(settings.text_size, TextSize::Normal);
        assert_eq!(settings.density, Density::Comfortable);
        assert_eq!(settings.sidebar_order, MAIN_NAV_ROUTES);
        assert!(settings.hidden_nav_items.is_empty());
        assert_eq!(settings.start_page, "/");
    }

    #[test]
    fn appearance_settings_use_camel_case_and_tolerate_unknown_values() {
        let settings = Settings {
            accent: Accent::Orange,
            text_size: TextSize::Large,
            density: Density::Compact,
            ..Settings::default()
        };
        let json = serde_json::to_value(&settings).unwrap();
        assert_eq!(json["accent"], "orange");
        assert_eq!(json["textSize"], "large");
        assert_eq!(json["density"], "compact");
        assert_eq!(json["sidebarOrder"][1], "/courses");
        assert_eq!(json["hiddenNavItems"], serde_json::json!([]));
        assert_eq!(json["startPage"], "/");

        // Valeurs écrites par une version plus récente : on retombe sur les valeurs par défaut
        // au lieu de perdre tous les réglages.
        let newer: Settings = serde_json::from_str(
            r#"{"accent":"turquoise","textSize":"huge","density":"spacious"}"#,
        )
        .unwrap();
        assert_eq!(newer.accent, Accent::Violet);
        assert_eq!(newer.text_size, TextSize::Normal);
        assert_eq!(newer.density, Density::Comfortable);
    }

    #[test]
    fn portal_types_use_camel_case() {
        let bounds: PortalBounds =
            serde_json::from_str(r#"{"x":240,"y":96.5,"width":960,"height":640}"#).unwrap();
        assert_eq!(bounds.y, 96.5);
        let load = PortalPageLoad {
            kind: PortalKind::Extranet,
            url: "https://extranet.ynov.com/".into(),
            loading: true,
        };
        assert_eq!(
            serde_json::to_value(load).unwrap(),
            serde_json::json!({
                "kind": "extranet",
                "url": "https://extranet.ynov.com/",
                "loading": true
            })
        );
    }

    #[test]
    fn auth_state_defaults_to_disconnected() {
        let json = serde_json::to_value(AuthState::default()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "moodle": null, "extranet": null })
        );
    }
}
