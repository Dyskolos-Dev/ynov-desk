//! Tâche de fond : toutes les 10 minutes, notifications Windows pour les nouvelles
//! notifications Moodle et pour les devoirs à rendre dans les 24 heures.
//!
//! L'état (dernière notification vue, échéances déjà signalées) est gardé dans la table `kv`
//! ([`super::POLL_STATE_KV_KEY`]). Au premier passage après une connexion, les notifications
//! existantes sont marquées comme vues sans être affichées, pour ne pas inonder l'écran.
//! Le réglage `notificationsEnabled` coupe l'affichage, pas le suivi.

use std::time::Duration;

use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use super::api::RawEvent;
use super::mapping::{plain_name, timestamp};
use super::service::{self, Api};
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::MoodleNotification;
use crate::settings::SettingsState;

/// Intervalle entre deux vérifications.
pub const POLL_INTERVAL: Duration = Duration::from_secs(10 * 60);
/// Délai avant la première vérification, pour ne pas ralentir le démarrage.
const FIRST_POLL_DELAY: Duration = Duration::from_secs(60);
/// Horizon des rappels d'échéance.
const DUE_SOON_SECONDS: i64 = 24 * 60 * 60;
/// Au-delà, les nouvelles notifications sont regroupées en une seule.
const MAX_SEPARATE_TOASTS: usize = 3;

/// État persistant de la tâche de fond.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PollState {
    pub initialized: bool,
    pub last_notification_id: i64,
    pub notified_due: Vec<NotifiedDue>,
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

/// Ce qu'il faut signaler à l'issue d'une vérification.
#[derive(Debug, Default, PartialEq)]
pub struct Alerts {
    pub notifications: Vec<MoodleNotification>,
    pub due_soon: Vec<DueSoon>,
}

/// Compare la situation à l'état enregistré, met l'état à jour et renvoie les nouveautés.
pub fn plan_alerts(
    state: &mut PollState,
    notifications: &[MoodleNotification],
    events: &[RawEvent],
    now: DateTime<Utc>,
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
        if !is_assignment_due || due < now_seconds || due > now_seconds + DUE_SOON_SECONDS {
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
    let notifications = service::notifications_with(&api).await?;
    let now = Utc::now();
    let horizon = now + chrono::Duration::seconds(DUE_SOON_SECONDS);
    let events = match service::refresh_events(&api, now, horizon).await {
        Ok(events) => events,
        // Hors ligne : on réessaiera au prochain passage.
        Err(AppError::Network(_)) => Vec::new(),
        Err(err) => return Err(err),
    };

    let db = app.state::<Db>();
    let mut state: PollState = db.kv_get(super::POLL_STATE_KV_KEY)?.unwrap_or_default();
    let alerts = plan_alerts(&mut state, &notifications, &events, now);
    db.kv_set(super::POLL_STATE_KV_KEY, &state)?;

    if !app.state::<SettingsState>().get().notifications_enabled {
        return Ok(());
    }
    for (title, body) in toasts(&alerts, now) {
        if let Err(err) = app.notification().builder().title(title).body(body).show() {
            log::warn!("notification Windows impossible : {err}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moodle::api::RawEventCourse;
    use chrono::TimeZone;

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
        let alerts = plan_alerts(&mut state, &list, &[], at(NOW));
        assert_eq!(alerts.notifications, vec![notification(12, false)]);
        assert_eq!(state.last_notification_id, 12);
        assert!(plan_alerts(&mut state, &list, &[], at(NOW))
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
            assignment_due(2, NOW + 2 * DUE_SOON_SECONDS),
            quiz,
        ];
        let alerts = plan_alerts(&mut state, &[], &events, at(NOW));
        assert_eq!(
            alerts.due_soon,
            vec![DueSoon {
                title: "Devoir 1".into(),
                course: Some("Réseaux & sécurité".into()),
                due: at(NOW + 3_600),
            }]
        );
        assert!(plan_alerts(&mut state, &[], &events, at(NOW))
            .due_soon
            .is_empty());

        // Date limite repoussée : nouveau rappel.
        let moved = [assignment_due(1, NOW + 7_200)];
        assert_eq!(
            plan_alerts(&mut state, &[], &moved, at(NOW)).due_soon.len(),
            1
        );

        // Les échéances passées sont oubliées.
        plan_alerts(&mut state, &[], &[], at(NOW + DUE_SOON_SECONDS));
        assert!(state.notified_due.is_empty());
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
        };
        let toasts = toasts(&alerts, at(NOW));
        assert_eq!(toasts.len(), 2);
        assert_eq!(toasts[0].0, "5 nouvelles notifications Moodle");
        assert!(toasts[0].1.starts_with("Notification 5\nNotification 4"));
        assert_eq!(toasts[1].0, "Devoir à rendre bientôt");
        assert!(
            toasts[1].1.starts_with("Rapport (Réseaux) : à rendre "),
            "{}",
            toasts[1].1
        );

        let few = Alerts {
            notifications: vec![notification(1, false)],
            due_soon: Vec::new(),
        };
        assert_eq!(
            super::toasts(&few, at(NOW)),
            vec![("Notification 1".to_owned(), "Texte 1".to_owned())]
        );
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
        };
        let json = serde_json::to_string(&state).unwrap();
        assert!(json.contains("lastNotificationId"));
        assert_eq!(serde_json::from_str::<PollState>(&json).unwrap(), state);
        assert_eq!(
            serde_json::from_str::<PollState>("{}").unwrap(),
            PollState::default()
        );
    }
}
