//! Tâche de fond : toutes les 10 minutes, notifications Windows pour les nouvelles
//! notifications Moodle, les devoirs à rendre bientôt (dans les 24 heures par défaut, 48 heures
//! ou une semaine au choix) et les nouvelles notes.
//!
//! L'état (dernière notification vue, échéances déjà signalées, notes vues) est gardé dans la
//! table `kv` ([`super::POLL_STATE_KV_KEY`]). Au premier passage après une connexion, les
//! notifications et les notes existantes sont marquées comme vues sans être affichées, pour ne
//! pas inonder l'écran.
//!
//! Réglages (Paramètres → Notifications) : `notificationsEnabled` et les interrupteurs par type
//! coupent l'affichage, pas le suivi des notifications et des échéances. Les notes, elles, ne
//! sont lues que si leurs notifications sont affichées (une requête par cours) : désactivées,
//! leur suivi est oublié et le passage suivant leur réactivation est de nouveau silencieux.

use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use super::api::RawEvent;
use super::mapping::{plain_name, timestamp, COURSE_TOTAL_NAME};
use super::service::{self, Api};
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{Grade, MoodleNotification};
use crate::settings::{NotificationSettings, SettingsState};

/// Intervalle entre deux vérifications.
pub const POLL_INTERVAL: Duration = Duration::from_secs(10 * 60);
/// Délai avant la première vérification, pour ne pas ralentir le démarrage.
const FIRST_POLL_DELAY: Duration = Duration::from_secs(60);
/// Au-delà, les nouvelles notifications (ou notes) sont regroupées en une seule.
const MAX_SEPARATE_TOASTS: usize = 3;

/// État persistant de la tâche de fond.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PollState {
    pub initialized: bool,
    pub last_notification_id: i64,
    pub notified_due: Vec<NotifiedDue>,
    /// `false` tant que les notes n'ont pas été lues une première fois (états enregistrés
    /// avant la 1.1 compris) : ce premier passage ne signale rien.
    pub grades_initialized: bool,
    /// Notes déjà vues, par identifiant de note ([`Grade::id`]).
    pub seen_grades: BTreeMap<String, SeenGrade>,
}

/// Note déjà vue : une valeur différente sera signalée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeenGrade {
    pub course_id: Option<i64>,
    pub value: String,
}

/// Échéance déjà signalée (une date limite déplacée sera signalée à nouveau).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotifiedDue {
    pub event_id: i64,
    pub due: i64,
}

/// Devoir à rendre bientôt.
#[derive(Debug, Clone, PartialEq)]
pub struct DueSoon {
    pub title: String,
    pub course: Option<String>,
    pub due: DateTime<Utc>,
}

/// Note apparue ou modifiée depuis la vérification précédente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewGrade {
    pub course: String,
    pub item: String,
    /// Note lisible : « 15,50 / 20 », « A »…
    pub value: String,
}

/// Ce qu'il faut signaler à l'issue d'une vérification.
#[derive(Debug, Default, PartialEq)]
pub struct Alerts {
    pub notifications: Vec<MoodleNotification>,
    pub due_soon: Vec<DueSoon>,
    pub grades: Vec<NewGrade>,
}

impl Alerts {
    /// Seulement les types de notification activés dans les réglages.
    pub fn enabled(mut self, prefs: &NotificationSettings) -> Self {
        if !prefs.moodle {
            self.notifications.clear();
        }
        if !prefs.deadlines {
            self.due_soon.clear();
        }
        if !prefs.grades {
            self.grades.clear();
        }
        self
    }
}

/// Compare la situation à l'état enregistré, met l'état à jour et renvoie les nouveautés
/// (notifications Moodle, devoirs à rendre d'ici `due_horizon`).
pub fn plan_alerts(
    state: &mut PollState,
    notifications: &[MoodleNotification],
    events: &[RawEvent],
    now: DateTime<Utc>,
    due_horizon: chrono::Duration,
) -> Alerts {
    let mut alerts = Alerts::default();

    if state.initialized {
        alerts.notifications = notifications
            .iter()
            .filter(|notification| {
                notification.id > state.last_notification_id && !notification.read
            })
            .cloned()
            .collect();
    }
    state.last_notification_id = notifications
        .iter()
        .map(|notification| notification.id)
        .fold(state.last_notification_id, i64::max);

    let now_seconds = now.timestamp();
    state
        .notified_due
        .retain(|notified| notified.due >= now_seconds);
    for event in events {
        let is_assignment_due = event.modulename.as_deref() == Some("assign")
            && event.eventtype.as_deref().is_none_or(|kind| kind == "due");
        let due = event.sort_time();
        if !is_assignment_due || due < now_seconds || due > now_seconds + due_horizon.num_seconds()
        {
            continue;
        }
        let key = NotifiedDue {
            event_id: event.id,
            due,
        };
        if state.notified_due.contains(&key) {
            continue;
        }
        state.notified_due.push(key);
        let Some(due) = timestamp(Some(due)) else {
            continue;
        };
        let title = event
            .activityname
            .as_deref()
            .map(plain_name)
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| plain_name(&event.name));
        alerts.due_soon.push(DueSoon {
            title,
            course: event
                .course
                .as_ref()
                .and_then(|course| course.fullname.as_deref())
                .map(plain_name)
                .filter(|name| !name.is_empty()),
            due,
        });
    }

    state.initialized = true;
    alerts
}

/// Nombre lisible à la française : `20`, `15,5`.
fn format_number(value: f64) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.replace('.', ",")
}

/// Note lisible, `None` sans note (élément seulement commenté) : la valeur affichée par Moodle,
/// suivie du maximum si c'est un nombre (« 15,50 / 20 »).
pub fn grade_value(grade: &Grade) -> Option<String> {
    let display = grade
        .display_value
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .or_else(|| grade.value.map(format_number))?;
    let numeric = display
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-' | ' '));
    match grade.max {
        Some(max) if numeric && display.chars().any(|c| c.is_ascii_digit()) => {
            Some(format!("{display} / {}", format_number(max)))
        }
        _ => Some(display),
    }
}

/// Compare les notes à celles déjà vues, met l'état à jour et renvoie les notes apparues ou
/// modifiées (rien au premier passage). Les totaux de cours sont ignorés : ils changent avec
/// chaque note. Les notes d'un cours absent de `grades` (carnet momentanément indisponible)
/// restent connues, pour ne pas être signalées de nouveau à son retour.
pub fn plan_grades(state: &mut PollState, grades: &[Grade]) -> Vec<NewGrade> {
    let mut fresh = Vec::new();
    let mut current = BTreeMap::new();
    for grade in grades {
        if grade.item_name == COURSE_TOTAL_NAME {
            continue;
        }
        let Some(value) = grade_value(grade) else {
            continue;
        };
        let changed = state
            .seen_grades
            .get(&grade.id)
            .is_none_or(|seen| seen.value != value);
        if state.grades_initialized && changed {
            fresh.push(NewGrade {
                course: grade.course_name.clone(),
                item: grade.item_name.clone(),
                value: value.clone(),
            });
        }
        current.insert(
            grade.id.clone(),
            SeenGrade {
                course_id: grade.course_id,
                value,
            },
        );
    }
    let courses: HashSet<Option<i64>> = grades.iter().map(|grade| grade.course_id).collect();
    state
        .seen_grades
        .retain(|_, seen| !courses.contains(&seen.course_id));
    state.seen_grades.extend(current);
    state.grades_initialized = true;
    fresh
}

/// Oublie les notes vues : le prochain passage sera de nouveau silencieux.
fn forget_grades(state: &mut PollState) {
    state.grades_initialized = false;
    state.seen_grades.clear();
}

/// Date limite lisible, à l'heure locale : « aujourd'hui à 14:00 », « demain à 09:00 ».
fn format_due(due: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let due = due.with_timezone(&Local);
    let today = now.with_timezone(&Local).date_naive();
    let time = due.format("%H:%M");
    if due.date_naive() == today {
        format!("aujourd'hui à {time}")
    } else if today.succ_opt() == Some(due.date_naive()) {
        format!("demain à {time}")
    } else {
        format!("le {} à {time}", due.format("%d/%m"))
    }
}

/// Notifications Windows à afficher : `(titre, texte)`.
pub fn toasts(alerts: &Alerts, now: DateTime<Utc>) -> Vec<(String, String)> {
    let mut toasts = Vec::new();
    let notifications = &alerts.notifications;
    if notifications.len() > MAX_SEPARATE_TOASTS {
        let subjects: Vec<&str> = notifications
            .iter()
            .take(MAX_SEPARATE_TOASTS)
            .map(|notification| notification.subject.as_str())
            .collect();
        toasts.push((
            format!("{} nouvelles notifications Moodle", notifications.len()),
            format!("{}…", subjects.join("\n")),
        ));
    } else {
        for notification in notifications {
            toasts.push((
                notification.subject.clone(),
                notification
                    .message
                    .clone()
                    .unwrap_or_else(|| "Nouvelle notification Moodle".to_owned()),
            ));
        }
    }
    let grades = &alerts.grades;
    if grades.len() > MAX_SEPARATE_TOASTS {
        let items: Vec<String> = grades
            .iter()
            .take(MAX_SEPARATE_TOASTS)
            .map(|grade| format!("{} : {}", grade.course, grade.item))
            .collect();
        toasts.push((
            format!("{} nouvelles notes", grades.len()),
            format!("{}…", items.join("\n")),
        ));
    } else {
        for grade in grades {
            toasts.push((
                format!("Nouvelle note en {} : {}", grade.course, grade.item),
                grade.value.clone(),
            ));
        }
    }
    for due in &alerts.due_soon {
        let course = due
            .course
            .as_deref()
            .map(|course| format!(" ({course})"))
            .unwrap_or_default();
        toasts.push((
            "Devoir à rendre bientôt".to_owned(),
            format!(
                "{}{course} : à rendre {}",
                due.title,
                format_due(due.due, now)
            ),
        ));
    }
    toasts
}

/// Lance la boucle de vérification (appelée par `moodle::init`).
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_POLL_DELAY).await;
        loop {
            if let Err(err) = poll_once(&app).await {
                log::info!("vérification Moodle en arrière-plan : {err}");
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    });
}

async fn poll_once(app: &AppHandle) -> AppResult<()> {
    let api = match Api::connect(app) {
        Ok(api) => api,
        Err(AppError::NotAuthenticated(_)) => return Ok(()),
        Err(err) => return Err(err),
    };
    let settings = app.state::<SettingsState>().get();
    let prefs = &settings.notifications;
    let notifications = service::notifications_with(&api).await?;
    let now = Utc::now();
    let due_horizon = chrono::Duration::hours(prefs.due_reminder_hours().into());
    let events = match service::refresh_events(&api, now, now + due_horizon).await {
        Ok(events) => events,
        // Hors ligne : on réessaiera au prochain passage.
        Err(AppError::Network(_)) => Vec::new(),
        Err(err) => return Err(err),
    };
    let watch_grades = settings.notifications_enabled && prefs.grades;
    let grades = if watch_grades {
        match service::grades_with(&api, None).await {
            Ok(grades) => Some(grades),
            Err(err) => {
                // Réessayé au prochain passage, sans empêcher les autres notifications.
                log::info!("notes indisponibles pour les notifications : {err}");
                None
            }
        }
    } else {
        None
    };

    let db = app.state::<Db>();
    let mut state: PollState = db.kv_get(super::POLL_STATE_KV_KEY)?.unwrap_or_default();
    let mut alerts = plan_alerts(&mut state, &notifications, &events, now, due_horizon);
    match grades {
        Some(grades) => alerts.grades = plan_grades(&mut state, &grades),
        None if !watch_grades => forget_grades(&mut state),
        None => {}
    }
    db.kv_set(super::POLL_STATE_KV_KEY, &state)?;

    if !settings.notifications_enabled {
        return Ok(());
    }
    for (title, body) in toasts(&alerts.enabled(prefs), now) {
        if let Err(err) = app.notification().builder().title(title).body(body).show() {
            log::warn!("notification Windows impossible : {err}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moodle::api::{GradeItemsResponse, RawEventCourse};
    use crate::moodle::client::parse_ws_response;
    use crate::moodle::mapping::map_grades;
    use chrono::TimeZone;

    /// Horizon par défaut des rappels d'échéance.
    const DAY: i64 = 24 * 60 * 60;

    fn day() -> chrono::Duration {
        chrono::Duration::seconds(DAY)
    }

    fn at(seconds: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(seconds, 0).unwrap()
    }

    fn notification(id: i64, read: bool) -> MoodleNotification {
        MoodleNotification {
            id,
            subject: format!("Notification {id}"),
            message: Some(format!("Texte {id}")),
            url: None,
            component: None,
            read,
            created_at: at(id),
        }
    }

    fn assignment_due(id: i64, due: i64) -> RawEvent {
        RawEvent {
            id,
            name: format!("Devoir {id} est à remettre"),
            description: None,
            location: None,
            modulename: Some("assign".into()),
            activityname: Some(format!("Devoir {id}")),
            eventtype: Some("due".into()),
            timestart: due,
            timeduration: None,
            timesort: Some(due),
            course: Some(RawEventCourse {
                id: 1,
                fullname: Some("Réseaux &amp; sécurité".into()),
            }),
            url: None,
            viewurl: None,
        }
    }

    const NOW: i64 = 1_796_256_000;

    #[test]
    fn first_poll_marks_existing_notifications_as_seen() {
        let mut state = PollState::default();
        let alerts = plan_alerts(
            &mut state,
            &[notification(10, false), notification(9, true)],
            &[],
            at(NOW),
            day(),
        );
        assert!(alerts.notifications.is_empty());
        assert!(state.initialized);
        assert_eq!(state.last_notification_id, 10);

        // Ensuite : seules les nouvelles notifications non lues sont signalées, une fois.
        let list = [
            notification(12, false),
            notification(11, true),
            notification(10, false),
        ];
        let alerts = plan_alerts(&mut state, &list, &[], at(NOW), day());
        assert_eq!(alerts.notifications, vec![notification(12, false)]);
        assert_eq!(state.last_notification_id, 12);
        assert!(plan_alerts(&mut state, &list, &[], at(NOW), day())
            .notifications
            .is_empty());
    }

    #[test]
    fn assignments_due_within_a_day_are_signalled_once() {
        let mut state = PollState {
            initialized: true,
            ..PollState::default()
        };
        let mut quiz = assignment_due(3, NOW + 3_600);
        quiz.modulename = Some("quiz".into());
        let events = [
            assignment_due(1, NOW + 3_600),
            assignment_due(2, NOW + 2 * DAY),
            quiz,
        ];
        let alerts = plan_alerts(&mut state, &[], &events, at(NOW), day());
        assert_eq!(
            alerts.due_soon,
            vec![DueSoon {
                title: "Devoir 1".into(),
                course: Some("Réseaux & sécurité".into()),
                due: at(NOW + 3_600),
            }]
        );
        assert!(plan_alerts(&mut state, &[], &events, at(NOW), day())
            .due_soon
            .is_empty());

        // Date limite repoussée : nouveau rappel.
        let moved = [assignment_due(1, NOW + 7_200)];
        assert_eq!(
            plan_alerts(&mut state, &[], &moved, at(NOW), day())
                .due_soon
                .len(),
            1
        );

        // Les échéances passées sont oubliées.
        plan_alerts(&mut state, &[], &[], at(NOW + DAY), day());
        assert!(state.notified_due.is_empty());
    }

    #[test]
    fn due_reminder_horizon_follows_the_setting() {
        let events = [
            assignment_due(1, NOW + 3_600),
            assignment_due(2, NOW + 2 * DAY - 60),
            assignment_due(3, NOW + 6 * DAY),
            assignment_due(4, NOW + 8 * DAY),
        ];
        let titles = |hours: i64| {
            let mut state = PollState {
                initialized: true,
                ..PollState::default()
            };
            plan_alerts(
                &mut state,
                &[],
                &events,
                at(NOW),
                chrono::Duration::hours(hours),
            )
            .due_soon
            .into_iter()
            .map(|due| due.title)
            .collect::<Vec<_>>()
        };
        assert_eq!(titles(24), ["Devoir 1"]);
        assert_eq!(titles(48), ["Devoir 1", "Devoir 2"]);
        assert_eq!(titles(7 * 24), ["Devoir 1", "Devoir 2", "Devoir 3"]);
    }

    /// Notes du carnet de la fixture `gradereport_user_get_grade_items`.
    fn fixture_grades() -> Vec<Grade> {
        let raw: GradeItemsResponse = parse_ws_response(
            "gradereport_user_get_grade_items",
            200,
            include_str!("fixtures/gradereport_user_get_grade_items.json"),
        )
        .unwrap();
        let user = &raw.usergrades[0];
        map_grades(user.courseid, "Développement Web & API", &user.gradeitems)
    }

    fn grade_in(course_id: i64, item: i64, name: &str, value: f64) -> Grade {
        Grade {
            id: format!("moodle-{course_id}-{item}"),
            course_id: Some(course_id),
            course_name: format!("Cours {course_id}"),
            item_name: name.into(),
            value: Some(value),
            display_value: Some(format_number(value)),
            min: Some(0.0),
            max: Some(20.0),
            ..fixture_grades()[0].clone()
        }
    }

    #[test]
    fn grade_values_are_readable() {
        let grades = fixture_grades();
        assert_eq!(grade_value(&grades[0]).as_deref(), Some("15,50 / 20"));
        // Barème (lettre) : sans maximum.
        assert_eq!(grade_value(&grades[1]).as_deref(), Some("A"));

        let mut grade = grades[0].clone();
        grade.display_value = None;
        grade.value = Some(12.25);
        grade.max = Some(20.5);
        assert_eq!(grade_value(&grade).as_deref(), Some("12,25 / 20,5"));
        grade.display_value = Some("77,50 %".into());
        assert_eq!(grade_value(&grade).as_deref(), Some("77,50 %"));
        // Seulement commenté : pas de note.
        grade.display_value = Some("  ".into());
        grade.value = None;
        assert_eq!(grade_value(&grade), None);
    }

    #[test]
    fn first_grades_pass_is_silent_then_new_and_changed_grades_are_signalled_once() {
        let mut state = PollState {
            // État d'une version précédente : notifications déjà suivies, notes jamais lues.
            initialized: true,
            ..PollState::default()
        };
        let mut grades = fixture_grades();
        assert!(plan_grades(&mut state, &grades).is_empty());
        assert!(state.grades_initialized);
        // Le total du cours n'est pas suivi.
        assert_eq!(
            state.seen_grades.keys().collect::<Vec<_>>(),
            ["moodle-1201-7001", "moodle-1201-7002"]
        );
        assert!(plan_grades(&mut state, &grades).is_empty());

        // Note modifiée, nouvelle note, total recalculé : deux notes signalées.
        grades[0].value = Some(16.0);
        grades[0].display_value = Some("16,00".into());
        grades[2].display_value = Some("15,00".into());
        grades.push(grade_in(1201, 7010, "Partiel", 11.0));
        assert_eq!(
            plan_grades(&mut state, &grades),
            vec![
                NewGrade {
                    course: "Développement Web & API".into(),
                    item: "TP noté : API REST".into(),
                    value: "16,00 / 20".into(),
                },
                NewGrade {
                    course: "Cours 1201".into(),
                    item: "Partiel".into(),
                    value: "11 / 20".into(),
                },
            ]
        );
        assert!(plan_grades(&mut state, &grades).is_empty());
    }

    #[test]
    fn grades_of_a_course_missing_from_one_poll_are_not_signalled_again() {
        let mut state = PollState::default();
        let both = [grade_in(1, 10, "TP 1", 12.0), grade_in(2, 20, "TP 2", 14.0)];
        plan_grades(&mut state, &both);
        // Carnet du cours 2 indisponible : ses notes restent connues.
        assert!(plan_grades(&mut state, &both[..1]).is_empty());
        assert!(state.seen_grades.contains_key("moodle-2-20"));
        assert!(plan_grades(&mut state, &both).is_empty());

        // Note retirée d'un cours lu : oubliée, puis signalée si elle revient.
        let mut only_tp1 = vec![both[0].clone()];
        only_tp1.push(grade_in(2, 21, "TP 3", 10.0));
        let fresh = plan_grades(&mut state, &only_tp1);
        assert_eq!(fresh.len(), 1);
        assert!(!state.seen_grades.contains_key("moodle-2-20"));
        assert_eq!(plan_grades(&mut state, &both).len(), 1);

        // Notes désactivées puis réactivées : de nouveau un premier passage silencieux.
        forget_grades(&mut state);
        assert!(state.seen_grades.is_empty());
        assert!(plan_grades(&mut state, &[grade_in(3, 30, "TP 4", 9.0)]).is_empty());
    }

    #[test]
    fn toasts_group_many_notifications() {
        let alerts = Alerts {
            notifications: (1..=5).rev().map(|id| notification(id, false)).collect(),
            due_soon: vec![DueSoon {
                title: "Rapport".into(),
                course: Some("Réseaux".into()),
                due: at(NOW + 3_600),
            }],
            grades: (1..=4)
                .map(|n| NewGrade {
                    course: format!("Cours {n}"),
                    item: format!("TP {n}"),
                    value: "12 / 20".into(),
                })
                .collect(),
        };
        let toasts = toasts(&alerts, at(NOW));
        assert_eq!(toasts.len(), 3);
        assert_eq!(toasts[0].0, "5 nouvelles notifications Moodle");
        assert!(toasts[0].1.starts_with("Notification 5\nNotification 4"));
        assert_eq!(toasts[1].0, "4 nouvelles notes");
        assert_eq!(
            toasts[1].1,
            "Cours 1 : TP 1\nCours 2 : TP 2\nCours 3 : TP 3…"
        );
        assert_eq!(toasts[2].0, "Devoir à rendre bientôt");
        assert!(
            toasts[2].1.starts_with("Rapport (Réseaux) : à rendre "),
            "{}",
            toasts[2].1
        );

        let few = Alerts {
            notifications: vec![notification(1, false)],
            grades: vec![NewGrade {
                course: "Réseaux".into(),
                item: "Partiel".into(),
                value: "14,50 / 20".into(),
            }],
            ..Alerts::default()
        };
        assert_eq!(
            super::toasts(&few, at(NOW)),
            vec![
                ("Notification 1".to_owned(), "Texte 1".to_owned()),
                (
                    "Nouvelle note en Réseaux : Partiel".to_owned(),
                    "14,50 / 20".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn disabled_notification_types_are_not_shown() {
        let alerts = || Alerts {
            notifications: vec![notification(1, false)],
            due_soon: vec![DueSoon {
                title: "Rapport".into(),
                course: None,
                due: at(NOW + 3_600),
            }],
            grades: vec![NewGrade {
                course: "Réseaux".into(),
                item: "Partiel".into(),
                value: "A".into(),
            }],
        };
        let all = NotificationSettings::default();
        assert_eq!(alerts().enabled(&all), alerts());

        let only_grades = NotificationSettings {
            moodle: false,
            deadlines: false,
            ..NotificationSettings::default()
        };
        let shown = alerts().enabled(&only_grades);
        assert!(shown.notifications.is_empty() && shown.due_soon.is_empty());
        assert_eq!(shown.grades.len(), 1);

        let no_grades = NotificationSettings {
            grades: false,
            ..NotificationSettings::default()
        };
        let shown = alerts().enabled(&no_grades);
        assert!(shown.grades.is_empty());
        assert_eq!(shown.notifications.len(), 1);
        assert_eq!(shown.due_soon.len(), 1);
    }

    #[test]
    fn poll_state_survives_serialization() {
        let state = PollState {
            initialized: true,
            last_notification_id: 42,
            notified_due: vec![NotifiedDue {
                event_id: 1,
                due: NOW,
            }],
            grades_initialized: true,
            seen_grades: BTreeMap::from([(
                "moodle-1-2".to_owned(),
                SeenGrade {
                    course_id: Some(1),
                    value: "12 / 20".into(),
                },
            )]),
        };
        let json = serde_json::to_string(&state).unwrap();
        assert!(json.contains("lastNotificationId"));
        assert!(json.contains("seenGrades"));
        assert_eq!(serde_json::from_str::<PollState>(&json).unwrap(), state);
        assert_eq!(
            serde_json::from_str::<PollState>("{}").unwrap(),
            PollState::default()
        );

        // État enregistré avant la 1.1 : les notes n'ont jamais été lues.
        let old: PollState = serde_json::from_str(
            r#"{"initialized":true,"lastNotificationId":42,"notifiedDue":[]}"#,
        )
        .unwrap();
        assert!(old.initialized);
        assert_eq!(old.last_notification_id, 42);
        assert!(!old.grades_initialized);
        assert!(old.seen_grades.is_empty());
    }
}
