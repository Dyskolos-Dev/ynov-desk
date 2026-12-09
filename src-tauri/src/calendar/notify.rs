//! Rappels : une notification Windows quelques minutes avant un cours.
//!
//! Sont concernés les événements horaires qui ont un lieu (les cours d'un emploi du temps
//! iCal). Le délai se règle dans Paramètres → Notifications (5, 10, 15 ou 30 minutes, 15 par
//! défaut) ; les rappels suivent l'interrupteur général `notificationsEnabled` et celui des
//! cours (`notifications.courses`). La source lue est locale (cache iCal) : la vérification,
//! chaque minute, ne fait aucune requête réseau.

use std::collections::HashMap;
use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, Local, Utc};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use super::service;
use crate::db::Db;
use crate::models::CalendarEvent;
use crate::settings::SettingsState;

/// Fréquence de vérification.
const TICK: StdDuration = StdDuration::from_secs(60);

/// `true` si l'événement mérite un rappel : horaire et avec un lieu (un cours).
pub fn should_notify(event: &CalendarEvent) -> bool {
    !event.all_day
        && event
            .location
            .as_deref()
            .is_some_and(|location| !location.trim().is_empty())
}

/// Événements à annoncer maintenant : début dans `(now, now + lead]`, pas encore annoncés
/// (`notified`, clé = id + début, pour réannoncer un cours déplacé).
pub fn due_reminders(
    events: Vec<CalendarEvent>,
    now: DateTime<Utc>,
    lead: Duration,
    notified: &mut HashMap<String, DateTime<Utc>>,
) -> Vec<CalendarEvent> {
    notified.retain(|_, start| *start > now - Duration::hours(1));
    let horizon = now + lead;
    events
        .into_iter()
        .filter(|event| event.start > now && event.start <= horizon && should_notify(event))
        .filter(|event| {
            let key = format!("{}@{}", event.id, event.start.timestamp());
            notified.insert(key, event.start).is_none()
        })
        .collect()
}

/// Texte de la notification.
pub fn reminder_body(event: &CalendarEvent, now: DateTime<Utc>) -> String {
    let minutes = (event.start - now).num_minutes().max(1);
    let at = event.start.with_timezone(&Local).format("%H:%M");
    match event.location.as_deref().map(str::trim) {
        Some(location) if !location.is_empty() => {
            format!("Dans {minutes} min ({at}) · {location}")
        }
        _ => format!("Dans {minutes} min ({at})"),
    }
}

/// Lance la boucle des rappels.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut notified = HashMap::new();
        loop {
            tick(&app, &mut notified).await;
            tokio::time::sleep(TICK).await;
        }
    });
}

async fn tick(app: &AppHandle, notified: &mut HashMap<String, DateTime<Utc>>) {
    let Some(settings) = app.try_state::<SettingsState>().map(|state| state.get()) else {
        return;
    };
    if !settings.notifications_enabled || !settings.notifications.courses {
        return;
    }
    let lead = Duration::minutes(settings.notifications.course_reminder_minutes().into());
    let now = Utc::now();
    let horizon = now + lead + Duration::minutes(1);
    let mut events = Vec::new();
    if let Some(db) = app.try_state::<Db>() {
        match service::ical_events(&db, now, horizon) {
            Ok(ical) => events.extend(ical),
            Err(err) => log::warn!("rappels : calendriers iCal illisibles : {err}"),
        }
    }
    let events = service::merge_events(events, Vec::new());

    for event in due_reminders(events, now, lead, notified) {
        let result = app
            .notification()
            .builder()
            .title(&event.title)
            .body(reminder_body(&event, now))
            .show();
        if let Err(err) = result {
            log::warn!("notification impossible : {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::EventSource;

    fn event(
        id: &str,
        start: DateTime<Utc>,
        location: Option<&str>,
        source: EventSource,
    ) -> CalendarEvent {
        CalendarEvent {
            id: id.into(),
            source,
            subscription_id: None,
            title: id.into(),
            description: None,
            location: location.map(Into::into),
            start,
            end: None,
            all_day: false,
            color: None,
            url: None,
            course_id: None,
        }
    }

    #[test]
    fn notifies_courses_and_located_events_once() {
        let now = DateTime::parse_from_rfc3339("2026-09-07T06:50:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let in10 = now + Duration::minutes(10);
        let mut all_day = event("ferie", in10, Some("Campus"), EventSource::Ical);
        all_day.all_day = true;
        let events = vec![
            event("salle", in10, Some("Salle 204"), EventSource::Ical),
            event("cours", in10, Some("Amphi B"), EventSource::Ical),
            event("devoir", in10, None, EventSource::Moodle),
            event("sans-lieu", in10, Some("  "), EventSource::Ical),
            event(
                "trop-tard",
                now + Duration::minutes(20),
                Some("Salle 1"),
                EventSource::Ical,
            ),
            event(
                "passe",
                now - Duration::minutes(1),
                Some("Salle 1"),
                EventSource::Ical,
            ),
            all_day,
        ];
        let lead = Duration::minutes(15);
        let mut notified = HashMap::new();
        let due = due_reminders(events.clone(), now, lead, &mut notified);
        assert_eq!(
            due.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["salle", "cours"]
        );
        // Une minute plus tard : déjà annoncés.
        assert!(due_reminders(
            events.clone(),
            now + Duration::minutes(1),
            lead,
            &mut notified
        )
        .is_empty());

        // Rappel 30 minutes avant : le cours dans 20 minutes est annoncé aussi.
        let due = due_reminders(events, now, Duration::minutes(30), &mut HashMap::new());
        assert_eq!(
            due.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["salle", "cours", "trop-tard"]
        );

        assert_eq!(
            reminder_body(&due[0], now).split(" (").next(),
            Some("Dans 10 min")
        );
        assert!(reminder_body(&due[0], now).ends_with("· Salle 204"));
    }
}
