//! Fonctions du service Web Moodle utilisées par l'application et structure brute de leurs
//! réponses. Les champs sont tolérants (valeurs par défaut, booléens en `0`/`1`, nombres en
//! chaînes) car leur forme varie selon les versions de Moodle ; la conversion vers les types
//! de `models.rs` est dans `mapping.rs`.

use chrono::{DateTime, Utc};
use serde::Deserialize;

use super::client::MoodleClient;
use crate::error::AppResult;

/// Désérialiseurs tolérants.
pub(crate) mod de {
    use serde::{Deserialize, Deserializer};
    use serde_json::Value;

    /// `true`/`false`, `1`/`0`, `"1"`/`"0"`, `null` → `None`.
    pub fn opt_bool<'de, D: Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
        Ok(match Option::<Value>::deserialize(d)? {
            Some(Value::Bool(value)) => Some(value),
            Some(Value::Number(number)) => number.as_f64().map(|n| n != 0.0),
            Some(Value::String(text)) => match text.trim() {
                "1" | "true" => Some(true),
                "0" | "false" | "" => Some(false),
                _ => None,
            },
            _ => None,
        })
    }

    /// Nombre ou chaîne numérique (virgule décimale acceptée), `null`/`""` → `None`.
    pub fn opt_f64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
        Ok(match Option::<Value>::deserialize(d)? {
            Some(Value::Number(number)) => number.as_f64(),
            Some(Value::String(text)) => text.trim().replace(',', ".").parse().ok(),
            _ => None,
        })
    }

    /// Entier ou chaîne d'entier, `null`/`""` → `None`.
    pub fn opt_i64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
        Ok(match Option::<Value>::deserialize(d)? {
            Some(Value::Number(number)) => number
                .as_i64()
                .or_else(|| number.as_f64().map(|n| n as i64)),
            Some(Value::String(text)) => text.trim().parse().ok(),
            _ => None,
        })
    }
}

// ---------------------------------------------------------------------------
// core_webservice_get_site_info
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct SiteInfo {
    #[serde(default)]
    pub sitename: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub fullname: String,
    pub userid: i64,
    /// `$CFG->wwwroot`.
    pub siteurl: String,
    #[serde(default)]
    pub userpictureurl: Option<String>,
}

pub async fn site_info(client: &MoodleClient) -> AppResult<SiteInfo> {
    client.call("core_webservice_get_site_info", &[]).await
}

// ---------------------------------------------------------------------------
// Cours
// ---------------------------------------------------------------------------

/// Fichier tel que décrit par Moodle (fichiers de présentation, contenus de modules).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawFile {
    /// `file`, `url` ou `content` dans `core_course_get_contents`.
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub filepath: Option<String>,
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub filesize: Option<i64>,
    #[serde(default)]
    pub fileurl: Option<String>,
    #[serde(default)]
    pub mimetype: Option<String>,
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub timemodified: Option<i64>,
}

/// Élément de `core_enrol_get_users_courses`.
#[derive(Debug, Clone, Deserialize)]
pub struct RawEnrolledCourse {
    pub id: i64,
    #[serde(default)]
    pub shortname: String,
    #[serde(default)]
    pub fullname: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default, deserialize_with = "de::opt_f64")]
    pub progress: Option<f64>,
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub startdate: Option<i64>,
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub enddate: Option<i64>,
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub lastaccess: Option<i64>,
    #[serde(default, deserialize_with = "de::opt_bool")]
    pub isfavourite: Option<bool>,
    #[serde(default, deserialize_with = "de::opt_bool")]
    pub hidden: Option<bool>,
    #[serde(default, deserialize_with = "de::opt_bool")]
    pub showgrades: Option<bool>,
    #[serde(default)]
    pub overviewfiles: Vec<RawFile>,
}

pub async fn users_courses(
    client: &MoodleClient,
    user_id: i64,
) -> AppResult<Vec<RawEnrolledCourse>> {
    client
        .call(
            "core_enrol_get_users_courses",
            &[("userid".into(), user_id.to_string())],
        )
        .await
}

/// Élément de `core_course_get_courses_by_field` (complète la catégorie et l'image).
#[derive(Debug, Clone, Deserialize)]
pub struct RawCourseDetails {
    pub id: i64,
    #[serde(default)]
    pub categoryname: Option<String>,
    /// Image du cours ou motif généré (`data:image/svg+xml…`), Moodle 3.6+.
    #[serde(default)]
    pub courseimage: Option<String>,
    #[serde(default)]
    pub overviewfiles: Vec<RawFile>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CoursesByField {
    #[serde(default)]
    pub courses: Vec<RawCourseDetails>,
}

pub async fn courses_by_ids(client: &MoodleClient, ids: &[i64]) -> AppResult<CoursesByField> {
    let ids = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    client
        .call(
            "core_course_get_courses_by_field",
            &[("field".into(), "ids".into()), ("value".into(), ids)],
        )
        .await
}

// ---------------------------------------------------------------------------
// core_course_get_contents
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct RawSection {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default, deserialize_with = "de::opt_bool")]
    pub visible: Option<bool>,
    #[serde(default, deserialize_with = "de::opt_bool")]
    pub uservisible: Option<bool>,
    #[serde(default)]
    pub summary: Option<String>,
    /// Numéro de la section dans le cours.
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub section: Option<i64>,
    #[serde(default)]
    pub modules: Vec<RawModule>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawModule {
    pub id: i64,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, deserialize_with = "de::opt_bool")]
    pub visible: Option<bool>,
    #[serde(default, deserialize_with = "de::opt_bool")]
    pub uservisible: Option<bool>,
    #[serde(default)]
    pub modname: String,
    /// 0 : pas de suivi, 1 : manuel, 2 : automatique.
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub completion: Option<i64>,
    #[serde(default)]
    pub completiondata: Option<RawCompletionData>,
    #[serde(default)]
    pub contents: Vec<RawFile>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawCompletionData {
    /// 0 : incomplet, 1 : terminé, 2 : réussi, 3 : échoué.
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub state: Option<i64>,
}

pub async fn course_contents(client: &MoodleClient, course_id: i64) -> AppResult<Vec<RawSection>> {
    client
        .call(
            "core_course_get_contents",
            &[("courseid".into(), course_id.to_string())],
        )
        .await
}

// ---------------------------------------------------------------------------
// Devoirs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AssignmentsResponse {
    #[serde(default)]
    pub courses: Vec<RawAssignmentCourse>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawAssignmentCourse {
    pub id: i64,
    #[serde(default)]
    pub fullname: String,
    #[serde(default)]
    pub assignments: Vec<RawAssignment>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawAssignment {
    pub id: i64,
    /// Identifiant du module de cours (lien `mod/assign/view.php?id=`).
    pub cmid: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub duedate: Option<i64>,
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub cutoffdate: Option<i64>,
    #[serde(default)]
    pub intro: Option<String>,
}

/// Devoirs de tous les cours où l'utilisateur est inscrit.
pub async fn assignments(client: &MoodleClient) -> AppResult<AssignmentsResponse> {
    client.call("mod_assign_get_assignments", &[]).await
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SubmissionStatusResponse {
    #[serde(default)]
    pub lastattempt: Option<RawLastAttempt>,
    #[serde(default)]
    pub feedback: Option<RawFeedback>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawLastAttempt {
    #[serde(default)]
    pub submission: Option<RawSubmission>,
    /// Remise de groupe, pour les devoirs en équipe.
    #[serde(default)]
    pub teamsubmission: Option<RawSubmission>,
    #[serde(default, deserialize_with = "de::opt_bool")]
    pub graded: Option<bool>,
    /// Prolongation accordée à l'utilisateur (remplace la date limite).
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub extensionduedate: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawSubmission {
    /// `new`, `draft`, `submitted`, `reopened`.
    #[serde(default)]
    pub status: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawFeedback {
    /// Note mise en forme, en HTML (ex. `15,50&nbsp;/&nbsp;20,00`).
    #[serde(default)]
    pub gradefordisplay: Option<String>,
}

pub async fn submission_status(
    client: &MoodleClient,
    assignment_id: i64,
) -> AppResult<SubmissionStatusResponse> {
    client
        .call(
            "mod_assign_get_submission_status",
            &[("assignid".into(), assignment_id.to_string())],
        )
        .await
}

// ---------------------------------------------------------------------------
// Notifications
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PopupNotifications {
    #[serde(default)]
    pub notifications: Vec<RawNotification>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawNotification {
    pub id: i64,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub fullmessage: Option<String>,
    #[serde(default)]
    pub smallmessage: Option<String>,
    #[serde(default)]
    pub contexturl: Option<String>,
    #[serde(default)]
    pub component: Option<String>,
    #[serde(default, deserialize_with = "de::opt_bool")]
    pub read: Option<bool>,
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub timeread: Option<i64>,
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub timecreated: Option<i64>,
}

/// Nombre de notifications demandées à Moodle.
pub const NOTIFICATIONS_LIMIT: u32 = 50;

pub async fn popup_notifications(
    client: &MoodleClient,
    user_id: i64,
) -> AppResult<PopupNotifications> {
    client
        .call(
            "message_popup_get_popup_notifications",
            &[
                ("useridto".into(), user_id.to_string()),
                ("newestfirst".into(), "1".into()),
                ("limit".into(), NOTIFICATIONS_LIMIT.to_string()),
                ("offset".into(), "0".into()),
            ],
        )
        .await
}

// ---------------------------------------------------------------------------
// Notes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
pub struct GradeItemsResponse {
    #[serde(default)]
    pub usergrades: Vec<RawUserGrades>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawUserGrades {
    pub courseid: i64,
    #[serde(default)]
    pub gradeitems: Vec<RawGradeItem>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawGradeItem {
    pub id: i64,
    #[serde(default)]
    pub itemname: Option<String>,
    /// `course` (total du cours), `category`, `mod` ou `manual`.
    #[serde(default)]
    pub itemtype: String,
    #[serde(default, deserialize_with = "de::opt_f64")]
    pub graderaw: Option<f64>,
    #[serde(default)]
    pub gradeformatted: Option<String>,
    #[serde(default, deserialize_with = "de::opt_f64")]
    pub grademin: Option<f64>,
    #[serde(default, deserialize_with = "de::opt_f64")]
    pub grademax: Option<f64>,
    #[serde(default)]
    pub percentageformatted: Option<String>,
    #[serde(default)]
    pub feedback: Option<String>,
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub gradedategraded: Option<i64>,
    #[serde(default, deserialize_with = "de::opt_bool")]
    pub gradeishidden: Option<bool>,
}

pub async fn grade_items(
    client: &MoodleClient,
    course_id: i64,
    user_id: i64,
) -> AppResult<GradeItemsResponse> {
    client
        .call(
            "gradereport_user_get_grade_items",
            &[
                ("courseid".into(), course_id.to_string()),
                ("userid".into(), user_id.to_string()),
            ],
        )
        .await
}

// ---------------------------------------------------------------------------
// Calendrier (événements d'action : échéances de devoirs, quiz…)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ActionEvents {
    #[serde(default)]
    pub events: Vec<RawEvent>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawEvent {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    /// Module à l'origine de l'événement (`assign`, `quiz`…).
    #[serde(default)]
    pub modulename: Option<String>,
    /// Nom de l'activité (ex. le nom du devoir, sans « est à remettre »).
    #[serde(default)]
    pub activityname: Option<String>,
    /// Type d'événement (`due`, `close`, `expectcompletionon`…).
    #[serde(default)]
    pub eventtype: Option<String>,
    pub timestart: i64,
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub timeduration: Option<i64>,
    #[serde(default, deserialize_with = "de::opt_i64")]
    pub timesort: Option<i64>,
    #[serde(default)]
    pub course: Option<RawEventCourse>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub viewurl: Option<String>,
}

impl RawEvent {
    /// Date de tri utilisée par Moodle (échéance), à défaut la date de début.
    pub fn sort_time(&self) -> i64 {
        self.timesort.unwrap_or(self.timestart)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawEventCourse {
    pub id: i64,
    #[serde(default)]
    pub fullname: Option<String>,
}

/// Taille de page maximale acceptée par Moodle.
const EVENTS_PAGE_SIZE: usize = 50;
/// Garde-fou contre une pagination qui ne progresserait pas.
const EVENTS_MAX_PAGES: usize = 40;

/// Événements d'action dont l'échéance est entre `from` et `to`, toutes pages confondues.
pub async fn action_events(
    client: &MoodleClient,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<RawEvent>> {
    let mut events: Vec<RawEvent> = Vec::new();
    let mut after_id: Option<i64> = None;
    for _ in 0..EVENTS_MAX_PAGES {
        let mut params = vec![
            ("timesortfrom".to_owned(), from.timestamp().to_string()),
            ("timesortto".to_owned(), to.timestamp().to_string()),
            ("limitnum".to_owned(), EVENTS_PAGE_SIZE.to_string()),
        ];
        if let Some(after_id) = after_id {
            params.push(("aftereventid".to_owned(), after_id.to_string()));
        }
        let page: ActionEvents = client
            .call("core_calendar_get_action_events_by_timesort", &params)
            .await?;
        let count = page.events.len();
        let last_id = page.events.last().map(|event| event.id);
        events.extend(page.events);
        match last_id {
            Some(last_id) if count >= EVENTS_PAGE_SIZE && Some(last_id) != after_id => {
                after_id = Some(last_id);
            }
            _ => break,
        }
    }
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moodle::client::parse_ws_response;

    #[test]
    fn tolerant_fields_accept_moodle_variants() {
        #[derive(Deserialize)]
        struct Probe {
            #[serde(default, deserialize_with = "de::opt_bool")]
            a: Option<bool>,
            #[serde(default, deserialize_with = "de::opt_bool")]
            b: Option<bool>,
            #[serde(default, deserialize_with = "de::opt_f64")]
            c: Option<f64>,
            #[serde(default, deserialize_with = "de::opt_i64")]
            d: Option<i64>,
            #[serde(default, deserialize_with = "de::opt_f64")]
            e: Option<f64>,
            #[serde(default, deserialize_with = "de::opt_i64")]
            missing: Option<i64>,
        }
        let probe: Probe =
            serde_json::from_str(r#"{"a":1,"b":"0","c":"15,50","d":"1700000000","e":null}"#)
                .unwrap();
        assert_eq!(probe.a, Some(true));
        assert_eq!(probe.b, Some(false));
        assert_eq!(probe.c, Some(15.5));
        assert_eq!(probe.d, Some(1_700_000_000));
        assert_eq!(probe.e, None);
        assert_eq!(probe.missing, None);
    }

    #[test]
    fn fixtures_deserialize() {
        let courses: Vec<RawEnrolledCourse> = parse_ws_response(
            "core_enrol_get_users_courses",
            200,
            include_str!("fixtures/core_enrol_get_users_courses.json"),
        )
        .unwrap();
        assert_eq!(courses.len(), 3);

        let sections: Vec<RawSection> = parse_ws_response(
            "core_course_get_contents",
            200,
            include_str!("fixtures/core_course_get_contents.json"),
        )
        .unwrap();
        assert_eq!(sections.len(), 3);

        let events: ActionEvents = parse_ws_response(
            "core_calendar_get_action_events_by_timesort",
            200,
            include_str!("fixtures/core_calendar_get_action_events_by_timesort.json"),
        )
        .unwrap();
        assert_eq!(events.events.len(), 2);
        assert_eq!(events.events[0].sort_time(), 1_796_896_800);
    }
}
