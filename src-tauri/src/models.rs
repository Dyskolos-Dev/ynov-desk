//! Types partagés entre le backend et le frontend (contrat IPC).
//!
//! Règles :
//! - tous les types sont sérialisés en camelCase ;
//! - `Option<T>` devient `T | null` côté TypeScript ;
//! - les dates `DateTime<Utc>` sont des chaînes ISO 8601 (RFC 3339) en UTC ;
//! - toute modification ici doit être reportée à l'identique dans `src/lib/api/types.ts`.

use std::collections::BTreeMap;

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
    /// connexion se fait sur le site lui-même, sans session gérée par Ynov Desktop.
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
// Notes Moodle (les notes officielles viennent d'Hyperplanning, voir plus bas)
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
// Notes Hyperplanning (lues dans la page Hyperplanning, voir `crate::hyperplanning`)
// ---------------------------------------------------------------------------

/// Sorte de note Hyperplanning : une note chiffrée ou une mention (« Abs », « Disp »…).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HyperplanningMarkKind {
    /// Note chiffrée (`value` renseigné).
    #[default]
    Grade,
    /// Absent (« Abs ») : ne compte pas dans la moyenne.
    Absent,
    /// Dispensé (« Disp ») : ne compte pas dans la moyenne.
    Exempted,
    /// Non noté (« N.Not »).
    NotGraded,
    /// Inapte (« Inap »).
    Unfit,
    /// Non rendu (« N.Rdu »).
    NotReturned,
    /// Absent, compté 0 (`value` vaut 0).
    AbsentZero,
    /// Non rendu, compté 0 (`value` vaut 0).
    NotReturnedZero,
    /// Félicitations.
    Congratulations,
    /// Autre texte, affiché tel quel.
    Other,
}

/// Note d'un devoir ou d'une évaluation, lue dans Hyperplanning.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HyperplanningGrade {
    /// Identifiant stable d'une lecture à l'autre (dérivé de la matière, de la date et de
    /// l'intitulé : les identifiants d'Hyperplanning changent à chaque session).
    pub id: String,
    /// Matière (ou unité d'enseignement).
    pub subject: String,
    /// Intitulé du devoir (commentaire de l'enseignant), si renseigné.
    pub description: Option<String>,
    /// Période (semestre…), si connue.
    pub period: Option<String>,
    /// Date du devoir (`AAAA-MM-JJ`).
    pub date: Option<chrono::NaiveDate>,
    pub kind: HyperplanningMarkKind,
    /// Valeur numérique (0 pour « Abs (0) » et « N.Rdu (0) ») ; `null` pour une mention.
    pub value: Option<f64>,
    /// Note telle qu'Hyperplanning l'affiche : « 15,50 », « Abs », « Disp »…
    pub display_value: String,
    /// Barème (20 le plus souvent).
    pub out_of: Option<f64>,
    pub coefficient: Option<f64>,
    /// Moyenne de la classe (promotion) au devoir.
    pub class_average: Option<f64>,
    /// Plus basse et plus haute note de la classe.
    pub class_min: Option<f64>,
    pub class_max: Option<f64>,
    /// Note bonus (seuls les points au-dessus de la moyenne comptent).
    pub is_bonus: bool,
    /// Note facultative (comptée seulement si elle augmente la moyenne).
    pub is_optional: bool,
}

/// Moyenne d'une matière, telle qu'Hyperplanning la calcule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HyperplanningSubject {
    pub name: String,
    /// Couleur CSS de la matière dans Hyperplanning (ex. `#3f8fd2`).
    pub color: Option<String>,
    /// Moyenne de l'étudiant ; `null` si Hyperplanning n'en donne pas (ou une mention).
    pub average: Option<f64>,
    /// Barème de la moyenne (20 le plus souvent).
    pub out_of: Option<f64>,
    pub class_average: Option<f64>,
    pub class_min: Option<f64>,
    pub class_max: Option<f64>,
}

/// Relevé des notes Hyperplanning : notes (les plus récentes d'abord), moyennes par matière
/// et moyenne générale quand Hyperplanning les donne.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HyperplanningReport {
    /// Période affichée (« Semestre 1 »), si connue.
    pub period: Option<String>,
    pub grades: Vec<HyperplanningGrade>,
    /// Matières dans l'ordre d'Hyperplanning ; vide si Hyperplanning ne donne pas de moyennes.
    pub subjects: Vec<HyperplanningSubject>,
    pub overall_average: Option<f64>,
    pub overall_out_of: Option<f64>,
    pub overall_class_average: Option<f64>,
}

/// Résultat de la dernière lecture des notes Hyperplanning.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HyperplanningStatus {
    /// Pas encore lues depuis le lancement : le dernier relevé connu est affiché.
    #[default]
    Idle,
    /// Lues avec succès.
    Ok,
    /// Adresse Hyperplanning non renseignée dans les paramètres.
    NotConfigured,
    /// Pas connecté (ou session expirée) : il faut ouvrir Hyperplanning pour se connecter.
    SignedOut,
    /// Page connectée, mais aucune note reconnue (page ou format inattendu).
    Unrecognized,
    /// Hyperplanning ne répond pas (hors ligne, site indisponible).
    Unavailable,
}

/// Notes Hyperplanning : réponse de `hyperplanning_grades` et charge utile de l'événement
/// `hyperplanning-grades`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HyperplanningGrades {
    pub status: HyperplanningStatus,
    /// Explication affichable quand `status` n'est ni `idle` ni `ok`.
    pub message: Option<String>,
    /// Dernier relevé connu (gardé en base), même si la dernière lecture a échoué ; `null`
    /// s'il n'a jamais été lu.
    pub report: Option<HyperplanningReport>,
    /// Date de lecture de `report`.
    pub fetched_at: Option<DateTime<Utc>>,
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
// Sites intégrés (extranet, Hyperplanning, Messagerie, Teams, OneDrive, sites ajoutés)
// ---------------------------------------------------------------------------

/// Longueur maximale d'un identifiant de site (octets).
pub const MAX_SITE_ID_LEN: usize = 48;

/// Identifiant d'un site intégré (voir `crate::portal`) : celui d'un site préréglé
/// ([`PRESET_SITES`]) ou `custom-<identifiant aléatoire>` pour un site ajouté ([`CustomSite`]).
///
/// Lettres minuscules ASCII, chiffres et `-` seulement, 1 à [`MAX_SITE_ID_LEN`] caractères : il
/// entre dans le libellé de la webview du site (`portal-<id>`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SiteId(String);

impl SiteId {
    /// Identifiant valide, sinon `None`.
    pub fn parse(raw: &str) -> Option<Self> {
        is_valid_site_id(raw).then(|| Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for SiteId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for SiteId {
    type Error = String;

    fn try_from(raw: String) -> Result<Self, Self::Error> {
        if is_valid_site_id(&raw) {
            Ok(Self(raw))
        } else {
            Err(format!("identifiant de site invalide : {raw:?}"))
        }
    }
}

impl From<SiteId> for String {
    fn from(site: SiteId) -> Self {
        site.0
    }
}

/// `true` si `raw` peut servir d'identifiant de site (`[a-z0-9-]`, 1 à [`MAX_SITE_ID_LEN`]).
pub fn is_valid_site_id(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= MAX_SITE_ID_LEN
        && raw
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// Préfixe des identifiants des sites ajoutés par l'utilisateur.
pub const CUSTOM_SITE_PREFIX: &str = "custom-";

/// `true` si `raw` est l'identifiant d'un site ajouté : `custom-` suivi d'au moins un caractère.
pub fn is_custom_site_id(raw: &str) -> bool {
    is_valid_site_id(raw)
        && raw
            .strip_prefix(CUSTOM_SITE_PREFIX)
            .is_some_and(|rest| !rest.is_empty())
}

/// Préfixe des rubriques des sites sans page à eux : `/site/<id>`.
pub const SITE_ROUTE_PREFIX: &str = "/site/";

/// Rubrique de la barre latérale d'un site ajouté.
pub fn custom_site_route(id: &str) -> String {
    format!("{SITE_ROUTE_PREFIX}{id}")
}

/// Identifiant de l'extranet : adresse dans `Settings::extranet_base_url`.
pub const EXTRANET_SITE: &str = "extranet";
/// Identifiant de la page Hyperplanning des notes : adresse dans `Settings::hyperplanning_url`.
pub const HYPERPLANNING_SITE: &str = "hyperplanning";

/// Adresse par défaut de l'extranet.
pub const DEFAULT_EXTRANET_URL: &str = "https://extranet.ynov.com";

/// Site intégré livré avec l'application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresetSite {
    pub id: &'static str,
    /// Nom dans les messages, ex. « l'adresse de **la messagerie** ».
    pub name: &'static str,
    /// Rubrique de la barre latérale (dans [`MAIN_NAV_ROUTES`]).
    pub route: &'static str,
    /// Adresse par défaut ; `None` : l'utilisateur la colle dans la page du site.
    pub default_url: Option<&'static str>,
}

/// Sites préréglés (miroir de `PRESET_SITES` dans `src/lib/components/portal/sites.ts`).
/// L'adresse de l'extranet et d'Hyperplanning vit dans leurs propres réglages, celle des autres
/// dans `Settings::site_urls` (absente : [`PresetSite::default_url`]).
pub const PRESET_SITES: [PresetSite; 5] = [
    PresetSite {
        id: HYPERPLANNING_SITE,
        name: "la page Hyperplanning",
        route: "/grades",
        default_url: None,
    },
    PresetSite {
        id: EXTRANET_SITE,
        name: "l'extranet",
        route: "/extranet",
        default_url: Some(DEFAULT_EXTRANET_URL),
    },
    PresetSite {
        id: "mail",
        name: "la messagerie",
        route: "/site/mail",
        default_url: Some("https://outlook.office.com/mail/"),
    },
    PresetSite {
        id: "teams",
        name: "Teams",
        route: "/site/teams",
        default_url: Some("https://teams.microsoft.com/v2/"),
    },
    PresetSite {
        id: "onedrive",
        name: "OneDrive",
        route: "/site/onedrive",
        default_url: Some("https://www.office.com/launch/onedrive"),
    },
];

/// Site préréglé d'identifiant `id`.
pub fn preset_site(id: &str) -> Option<&'static PresetSite> {
    PRESET_SITES.iter().find(|preset| preset.id == id)
}

/// `true` si l'adresse du site préréglé `id` se règle dans `Settings::site_urls` : tous sauf
/// l'extranet et Hyperplanning, qui ont leurs propres réglages.
pub fn uses_site_urls(id: &str) -> bool {
    preset_site(id).is_some() && id != EXTRANET_SITE && id != HYPERPLANNING_SITE
}

/// Icônes proposées pour un site ajouté : noms d'icônes Lucide (miroir de `SITE_ICONS` dans
/// `src/lib/components/portal/sites.ts`).
pub const SITE_ICONS: [&str; 20] = [
    "globe",
    "link",
    "star",
    "book-open",
    "graduation-cap",
    "school",
    "library",
    "newspaper",
    "file-text",
    "folder",
    "calendar",
    "mail",
    "message-square",
    "users",
    "video",
    "briefcase",
    "building",
    "code",
    "cloud",
    "headset",
];
/// Icône par défaut d'un site ajouté (et de celui dont l'icône est inconnue).
pub const DEFAULT_SITE_ICON: &str = "globe";
/// Nombre maximal de sites ajoutés.
pub const MAX_CUSTOM_SITES: usize = 20;
/// Longueur maximale du nom d'un site ajouté (caractères).
pub const MAX_SITE_NAME_CHARS: usize = 40;

/// Site ajouté par l'utilisateur (bouton « + » de la barre latérale ou Paramètres → Sites).
/// Validé par `settings::normalize` : nom de 1 à [`MAX_SITE_NAME_CHARS`] caractères, adresse
/// `https://`, icône de [`SITE_ICONS`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomSite {
    /// `custom-<identifiant aléatoire>` (voir [`is_custom_site_id`]).
    pub id: String,
    pub name: String,
    /// Page d'accueil du site.
    pub url: String,
    /// Nom d'icône Lucide, parmi [`SITE_ICONS`].
    pub icon: String,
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
    pub site: SiteId,
    pub url: String,
    /// `true` au début du chargement, `false` à la fin.
    pub loading: bool,
}

/// Messages non lus de Messagerie et Teams, lus dans leur page (voir `crate::portal::unread`) :
/// charge utile de l'événement `portal-unread` et réponse de `portal_unread_counts`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalUnread {
    /// Nombre de non-lus par site ; un site sans non-lu (ou jamais lu) est absent.
    pub counts: BTreeMap<SiteId, u32>,
    /// Somme des nombres (barre des tâches).
    pub total: u32,
}

/// Compte YNOV enregistré pour remplir la connexion `sso.ynov.com` des sites intégrés et la
/// connexion Microsoft de Messagerie, Teams et OneDrive (voir `crate::portal::sso`). Ne contient
/// jamais le mot de passe.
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

/// Couleur d'accent de l'interface (boutons, liens, badges, anneau de focus) : une des sept
/// couleurs de la direction artistique v2, bleu par défaut.
///
/// Les réglages enregistrés passent par [`crate::settings::saved_accent`] : les couleurs
/// retirées en 2.0 prennent la plus proche, une valeur inconnue (réglages écrits par une
/// version plus récente) redevient la valeur par défaut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Accent {
    #[default]
    Blue,
    Green,
    Turquoise,
    Indigo,
    Violet,
    Rose,
    Orange,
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
/// dans `src/lib/components/layout/nav.ts`), dont les sites préréglés ([`PRESET_SITES`]). Les
/// sites ajoutés ([`CustomSite`], rubrique [`custom_site_route`]) viennent après. Paramètres
/// n'en fait pas partie : il reste toujours visible, en bas de la barre.
pub const MAIN_NAV_ROUTES: [&str; 9] = [
    "/",
    "/courses",
    "/assignments",
    "/calendar",
    "/grades",
    "/extranet",
    "/site/mail",
    "/site/teams",
    "/site/onedrive",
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
    #[serde(deserialize_with = "crate::settings::saved_accent")]
    pub accent: Accent,
    #[serde(deserialize_with = "unknown_as_default")]
    pub text_size: TextSize,
    #[serde(deserialize_with = "unknown_as_default")]
    pub density: Density,
    /// Ordre des rubriques principales de la barre latérale (routes de [`MAIN_NAV_ROUTES`] et
    /// des sites ajoutés).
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
    /// Adresses choisies pour les sites préréglés Messagerie, Teams et OneDrive, par identifiant
    /// (voir [`uses_site_urls`]) ; absente = adresse par défaut du site.
    #[serde(deserialize_with = "unknown_as_default")]
    pub site_urls: BTreeMap<String, String>,
    /// Sites ajoutés par l'utilisateur, au plus [`MAX_CUSTOM_SITES`]. Une entrée illisible est
    /// ignorée au chargement au lieu de faire perdre tous les réglages.
    #[serde(deserialize_with = "readable_entries")]
    pub custom_sites: Vec<CustomSite>,
    pub notifications_enabled: bool,
    /// Notifications Windows par type et délais des rappels (sous l'interrupteur général
    /// `notifications_enabled`). Illisible : valeurs par défaut.
    #[serde(deserialize_with = "unknown_as_default")]
    pub notifications: crate::settings::NotificationSettings,
    /// Intervalle de synchronisation en arrière-plan, en minutes (5 à 1440).
    pub sync_interval_minutes: u32,
    /// Dossier de téléchargement des fichiers de cours ; `null` = dossier par défaut.
    pub download_dir: Option<String>,
    /// L'assistant de configuration du premier lancement a été terminé (ou passé). Absent des
    /// réglages d'une version précédente : `false`, puis `true` au chargement si une session
    /// Moodle ou un compte YNOV est déjà enregistré (voir `SettingsState::load`).
    pub onboarding_completed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            accent: Accent::Blue,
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
            extranet_base_url: DEFAULT_EXTRANET_URL.to_owned(),
            hyperplanning_url: None,
            site_urls: BTreeMap::new(),
            custom_sites: Vec::new(),
            notifications_enabled: true,
            notifications: crate::settings::NotificationSettings::default(),
            sync_interval_minutes: 30,
            download_dir: None,
            onboarding_completed: false,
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

/// Lit une liste en ignorant les entrées illisibles (et une valeur qui n'est pas une liste).
fn readable_entries<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let serde_json::Value::Array(entries) = value else {
        return Ok(Vec::new());
    };
    Ok(entries
        .into_iter()
        .filter_map(|entry| T::deserialize(entry).ok())
        .collect())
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
        assert_eq!(settings.accent, Accent::Blue);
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
            r#"{"accent":"chartreuse","textSize":"huge","density":"spacious"}"#,
        )
        .unwrap();
        assert_eq!(newer.accent, Accent::Blue);
        assert_eq!(newer.text_size, TextSize::Normal);
        assert_eq!(newer.density, Density::Comfortable);
    }

    #[test]
    fn portal_types_use_camel_case() {
        let bounds: PortalBounds =
            serde_json::from_str(r#"{"x":240,"y":96.5,"width":960,"height":640}"#).unwrap();
        assert_eq!(bounds.y, 96.5);
        let load = PortalPageLoad {
            site: SiteId::parse(EXTRANET_SITE).unwrap(),
            url: "https://extranet.ynov.com/".into(),
            loading: true,
        };
        assert_eq!(
            serde_json::to_value(load).unwrap(),
            serde_json::json!({
                "site": "extranet",
                "url": "https://extranet.ynov.com/",
                "loading": true
            })
        );

        let unread = PortalUnread {
            counts: BTreeMap::from([(SiteId::parse("teams").unwrap(), 2)]),
            total: 2,
        };
        assert_eq!(
            serde_json::to_value(unread).unwrap(),
            serde_json::json!({ "counts": { "teams": 2 }, "total": 2 })
        );
    }

    #[test]
    fn site_ids_are_lowercase_ascii_digits_and_dashes() {
        for valid in [
            "extranet",
            "hyperplanning",
            "mail",
            "onedrive",
            "custom-k3x9q2",
            "custom-0",
            "a",
        ] {
            assert_eq!(
                SiteId::parse(valid).map(String::from).as_deref(),
                Some(valid)
            );
        }
        let too_long = "a".repeat(MAX_SITE_ID_LEN + 1);
        for invalid in [
            "",
            "Extranet",
            "custom_1",
            "custom 1",
            "portal/extranet",
            "../x",
            "é",
            "custom-ü",
            too_long.as_str(),
        ] {
            assert_eq!(SiteId::parse(invalid), None, "{invalid:?}");
        }
        assert!(SiteId::parse(&"a".repeat(MAX_SITE_ID_LEN)).is_some());

        // Désérialisation (commandes, événements) : même validation.
        let site: SiteId = serde_json::from_str(r#""teams""#).unwrap();
        assert_eq!(site.as_str(), "teams");
        assert_eq!(serde_json::to_value(&site).unwrap(), "teams");
        assert!(serde_json::from_str::<SiteId>(r#""Teams!""#).is_err());
    }

    #[test]
    fn custom_site_ids_need_the_prefix_and_a_suffix() {
        assert!(is_custom_site_id("custom-k3x9q2"));
        assert!(!is_custom_site_id("custom-"));
        assert!(!is_custom_site_id("custom"));
        assert!(!is_custom_site_id("mail"));
        assert!(!is_custom_site_id("custom-K3X"));
        assert_eq!(custom_site_route("custom-k3x9q2"), "/site/custom-k3x9q2");
    }

    #[test]
    fn presets_are_in_the_sidebar_with_valid_ids_and_https_defaults() {
        let ids: Vec<&str> = PRESET_SITES.iter().map(|preset| preset.id).collect();
        assert_eq!(
            ids,
            ["hyperplanning", "extranet", "mail", "teams", "onedrive"]
        );
        // Dans l'ordre de la barre latérale, après les pages de l'application.
        let routes: Vec<&str> = PRESET_SITES.iter().map(|preset| preset.route).collect();
        assert_eq!(routes, MAIN_NAV_ROUTES[4..]);
        for preset in PRESET_SITES {
            assert!(is_valid_site_id(preset.id), "{}", preset.id);
            assert!(!is_custom_site_id(preset.id), "{}", preset.id);
            assert!(MAIN_NAV_ROUTES.contains(&preset.route), "{}", preset.route);
            if let Some(url) = preset.default_url {
                assert!(url.starts_with("https://"), "{url}");
            }
        }
        // Support a été retiré en 1.1.0.
        assert_eq!(preset_site("support"), None);
        assert!(uses_site_urls("mail") && !uses_site_urls("support"));
        assert!(!uses_site_urls(EXTRANET_SITE) && !uses_site_urls(HYPERPLANNING_SITE));
        assert!(!uses_site_urls("custom-k3x9q2"));
        assert!(SITE_ICONS.contains(&DEFAULT_SITE_ICON));
    }

    #[test]
    fn settings_saved_before_custom_sites_load_with_no_custom_site() {
        // Réglages enregistrés par la version 0.2.0 (barre latérale personnalisée).
        let saved = r#"{
            "theme": "dark",
            "sidebarOrder": ["/extranet", "/", "/grades", "/courses", "/assignments", "/calendar"],
            "hiddenNavItems": ["/calendar"],
            "startPage": "/extranet",
            "globalShortcut": "Ctrl+Alt+Y",
            "extranetBaseUrl": "https://extranet.example.com",
            "hyperplanningUrl": "https://hp.example.com/hp/etudiant?id=1"
        }"#;
        let settings: Settings = serde_json::from_str(saved).unwrap();
        assert_eq!(settings.extranet_base_url, "https://extranet.example.com");
        assert_eq!(
            settings.hyperplanning_url.as_deref(),
            Some("https://hp.example.com/hp/etudiant?id=1")
        );
        assert_eq!(settings.sidebar_order[0], "/extranet");
        assert_eq!(settings.hidden_nav_items, ["/calendar"]);
        assert_eq!(settings.start_page, "/extranet");
        assert!(settings.site_urls.is_empty());
        assert!(settings.custom_sites.is_empty());

        let json = serde_json::to_value(&settings).unwrap();
        assert_eq!(json["siteUrls"], serde_json::json!({}));
        assert_eq!(json["customSites"], serde_json::json!([]));
    }

    #[test]
    fn unreadable_custom_sites_are_skipped_without_losing_the_settings() {
        let saved = r#"{
            "theme": "dark",
            "siteUrls": {"mail": "https://outlook.office.com/mail/inbox"},
            "customSites": [
                {"id": "custom-a1", "name": "Wiki", "url": "https://wiki.example.com", "icon": "book-open"},
                42,
                {"id": "custom-b2", "name": ["pas", "un", "nom"]},
                {"id": "custom-c3", "name": "Sans icône", "url": "https://c.example.com"}
            ]
        }"#;
        let settings: Settings = serde_json::from_str(saved).unwrap();
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(
            settings.site_urls.get("mail").map(String::as_str),
            Some("https://outlook.office.com/mail/inbox")
        );
        assert_eq!(
            settings
                .custom_sites
                .iter()
                .map(|site| site.id.as_str())
                .collect::<Vec<_>>(),
            ["custom-a1", "custom-c3"]
        );
        assert_eq!(settings.custom_sites[1].icon, "");

        // Valeurs d'un autre type : listes vides plutôt qu'une erreur.
        let odd: Settings =
            serde_json::from_str(r#"{"siteUrls": [1, 2], "customSites": {"a": 1}}"#).unwrap();
        assert!(odd.site_urls.is_empty());
        assert!(odd.custom_sites.is_empty());

        let site = CustomSite {
            id: "custom-a1".into(),
            name: "Wiki".into(),
            url: "https://wiki.example.com/".into(),
            icon: "book-open".into(),
        };
        assert_eq!(
            serde_json::to_value(&site).unwrap(),
            serde_json::json!({
                "id": "custom-a1",
                "name": "Wiki",
                "url": "https://wiki.example.com/",
                "icon": "book-open"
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
