//! Logique du calendrier indépendante de Tauri : abonnements, synchronisation des flux iCal,
//! occurrences d'une fenêtre et fusion des sources.

use std::collections::HashSet;

use chrono::{DateTime, Duration, Utc};

use super::fetch::{default_name, fetch_calendar, parse_source};
use super::ical::expand;
use super::store;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{CalendarEvent, EventSource, IcalSubscription};

/// Couleur des cours de l'extranet.
pub const EXTRANET_COLOR: &str = "#0ea5e9";
/// Couleur des échéances Moodle.
pub const MOODLE_COLOR: &str = "#f97316";
/// Couleurs proposées aux nouveaux abonnements quand aucune n'est choisie.
const PALETTE: &[&str] = &[
    "#6366f1", "#10b981", "#f59e0b", "#ef4444", "#8b5cf6", "#ec4899", "#14b8a6", "#84cc16",
];
/// Fenêtre maximale d'une requête d'événements.
pub const MAX_WINDOW_DAYS: i64 = 400;

/// Vérifie qu'une fenêtre `[from, to)` est exploitable.
pub fn validate_window(from: DateTime<Utc>, to: DateTime<Utc>) -> AppResult<()> {
    if to <= from {
        return Err(AppError::InvalidInput(
            "La fin de la période doit être après son début.".into(),
        ));
    }
    if to - from > Duration::days(MAX_WINDOW_DAYS) {
        return Err(AppError::InvalidInput(format!(
            "La période demandée ne peut pas dépasser {MAX_WINDOW_DAYS} jours."
        )));
    }
    Ok(())
}

/// Couleur CSS hexadécimale (`#rgb`, `#rrggbb`, `#rrggbbaa`), normalisée en minuscules.
fn normalize_color(raw: &str, existing: usize) -> AppResult<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(PALETTE[existing % PALETTE.len()].to_owned());
    }
    let valid = raw.strip_prefix('#').is_some_and(|hex| {
        matches!(hex.len(), 3 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit())
    });
    if !valid {
        return Err(AppError::InvalidInput(
            "Couleur invalide : utilisez un code hexadécimal (ex. #6366f1).".into(),
        ));
    }
    Ok(raw.to_ascii_lowercase())
}

fn new_subscription_id() -> String {
    format!("ical-{:016x}", rand::random::<u64>())
}

/// Ajoute un abonnement : le flux est téléchargé et analysé tout de suite, pour refuser une
/// adresse qui ne renvoie pas de calendrier et afficher les événements sans attendre.
pub async fn add_subscription(
    db: &Db,
    name: &str,
    url: &str,
    color: &str,
) -> AppResult<IcalSubscription> {
    let url = url.trim();
    let source = parse_source(url)?;
    if store::url_exists(db, url)? {
        return Err(AppError::InvalidInput(
            "Vous êtes déjà abonné à ce calendrier.".into(),
        ));
    }
    let existing = store::list(db)?.len();
    let color = normalize_color(color, existing)?;
    let calendar = fetch_calendar(&source).await?;

    let name = match name.trim() {
        "" => calendar
            .name
            .clone()
            .unwrap_or_else(|| default_name(&source)),
        name => name.to_owned(),
    };
    if name.chars().count() > 100 {
        return Err(AppError::InvalidInput(
            "Le nom du calendrier ne peut pas dépasser 100 caractères.".into(),
        ));
    }
    let subscription = IcalSubscription {
        id: new_subscription_id(),
        name,
        url: url.to_owned(),
        color,
        enabled: true,
        last_sync_at: Some(Utc::now()),
        last_error: None,
    };
    store::insert(db, &subscription, &calendar)?;
    Ok(subscription)
}

/// Supprime un abonnement et ses événements.
pub fn remove_subscription(db: &Db, id: &str) -> AppResult<()> {
    if store::delete(db, id)? {
        Ok(())
    } else {
        Err(AppError::InvalidInput(
            "Cet abonnement n'existe pas.".into(),
        ))
    }
}

/// Résultat de la synchronisation des flux iCal.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct IcalSyncReport {
    pub total: u32,
    pub succeeded: u32,
    /// `nom : message` pour chaque abonnement en échec.
    pub errors: Vec<String>,
}

/// Recharge tous les abonnements actifs. Un échec n'empêche pas les autres et garde les
/// événements déjà en cache ; il est enregistré dans `last_error`.
pub async fn refresh_subscriptions(db: &Db) -> AppResult<IcalSyncReport> {
    let mut report = IcalSyncReport::default();
    for subscription in store::list(db)?.into_iter().filter(|s| s.enabled) {
        report.total += 1;
        let result = match parse_source(&subscription.url) {
            Ok(source) => fetch_calendar(&source).await,
            Err(err) => Err(err),
        };
        match result {
            Ok(calendar) => {
                store::save_sync_success(db, &subscription.id, &calendar)?;
                report.succeeded += 1;
            }
            Err(err) => {
                log::warn!("synchronisation de « {} » : {err}", subscription.name);
                store::save_sync_error(db, &subscription.id, &err.to_string())?;
                report.errors.push(format!("{} : {err}", subscription.name));
            }
        }
    }
    Ok(report)
}

/// Occurrences iCal (abonnements actifs, depuis le cache) qui chevauchent `[from, to)`.
pub fn ical_events(
    db: &Db,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<CalendarEvent>> {
    let mut events = Vec::new();
    for (subscription, calendar) in store::enabled_calendars(db)? {
        for occurrence in expand(&calendar, from, to) {
            let event = occurrence.event;
            events.push(CalendarEvent {
                id: format!("ical:{}:{}", subscription.id, occurrence.key),
                source: EventSource::Ical,
                subscription_id: Some(subscription.id.clone()),
                title: if event.summary.is_empty() {
                    "(Sans titre)".to_owned()
                } else {
                    event.summary.clone()
                },
                description: event.description.clone(),
                location: event.location.clone(),
                start: occurrence.start,
                end: occurrence.end,
                all_day: occurrence.all_day,
                color: Some(subscription.color.clone()),
                url: event.url.clone(),
                course_id: None,
            });
        }
    }
    Ok(events)
}

/// Fusionne les événements des trois sources : chaque événement est étiqueté avec sa source
/// et une couleur par défaut, les doublons (même `id`) sont retirés, le tout est trié par début.
pub fn merge_events(
    ical: Vec<CalendarEvent>,
    extranet: Vec<CalendarEvent>,
    moodle: Vec<CalendarEvent>,
) -> Vec<CalendarEvent> {
    let tag = |events: Vec<CalendarEvent>, source: EventSource, color: &'static str| {
        events.into_iter().map(move |mut event| {
            event.source = source;
            if event.color.is_none() {
                event.color = Some(color.to_owned());
            }
            event
        })
    };
    let mut seen = HashSet::new();
    let mut merged: Vec<CalendarEvent> = ical
        .into_iter()
        .chain(tag(extranet, EventSource::Extranet, EXTRANET_COLOR))
        .chain(tag(moodle, EventSource::Moodle, MOODLE_COLOR))
        .filter(|event| seen.insert(event.id.clone()))
        .collect();
    merged.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then_with(|| b.all_day.cmp(&a.all_day))
            .then_with(|| a.title.cmp(&b.title))
    });
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(raw: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(raw)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn db() -> Db {
        let db = Db::open_in_memory().unwrap();
        db.migrate(crate::calendar::NAMESPACE, crate::calendar::MIGRATIONS)
            .unwrap();
        db
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ynov-desk-calendar-{tag}-{}-{}",
            std::process::id(),
            rand::random::<u32>()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn event(id: &str, start: &str, color: Option<&str>) -> CalendarEvent {
        CalendarEvent {
            id: id.into(),
            source: EventSource::Ical,
            subscription_id: None,
            title: id.into(),
            description: None,
            location: None,
            start: utc(start),
            end: None,
            all_day: false,
            color: color.map(Into::into),
            url: None,
            course_id: None,
        }
    }

    /// Critère d'acceptation : un abonnement ajouté apparaît dans les événements de la fenêtre,
    /// avec sa source et sa couleur.
    #[tokio::test]
    async fn added_subscription_events_show_up_in_the_window() {
        let db = db();
        let dir = temp_dir("add");
        let file = dir.join("hyperplanning.ics");
        std::fs::write(&file, include_str!("fixtures/hyperplanning.ics")).unwrap();

        let subscription = add_subscription(&db, "  ", file.to_str().unwrap(), "#ABCDEF")
            .await
            .unwrap();
        assert_eq!(subscription.name, "B3 Informatique - Groupe 2");
        assert_eq!(subscription.color, "#abcdef");
        assert!(subscription.last_sync_at.is_some());
        assert_eq!(store::list(&db).unwrap(), vec![subscription.clone()]);

        let events = ical_events(
            &db,
            utc("2026-09-07T00:00:00Z"),
            utc("2026-09-14T00:00:00Z"),
        )
        .unwrap();
        assert_eq!(events.len(), 2);
        assert!(events.iter().all(|e| e.source == EventSource::Ical
            && e.subscription_id.as_deref() == Some(subscription.id.as_str())
            && e.color.as_deref() == Some("#abcdef")));
        assert_eq!(events[0].title, "Développement web - Cours");
        assert_eq!(
            events[0].id,
            format!("ical:{}:Cours-1@1788764400", subscription.id)
        );

        // Même adresse : refusée.
        let duplicate = add_subscription(&db, "Bis", file.to_str().unwrap(), "")
            .await
            .unwrap_err();
        assert_eq!(duplicate.kind(), "invalidInput");

        // Rafraîchissement : le fichier a changé, puis disparaît (erreur enregistrée, cache gardé).
        std::fs::write(&file, include_str!("fixtures/allday.ics")).unwrap();
        let report = refresh_subscriptions(&db).await.unwrap();
        assert_eq!((report.total, report.succeeded), (1, 1));
        let events = ical_events(
            &db,
            utc("2026-10-31T00:00:00Z"),
            utc("2026-11-02T00:00:00Z"),
        )
        .unwrap();
        assert_eq!(events.len(), 1);
        assert!(events[0].all_day);

        std::fs::remove_file(&file).unwrap();
        let report = refresh_subscriptions(&db).await.unwrap();
        assert_eq!((report.total, report.succeeded), (1, 0));
        assert_eq!(report.errors.len(), 1);
        assert!(store::get(&db, &subscription.id)
            .unwrap()
            .unwrap()
            .last_error
            .is_some());
        assert_eq!(
            ical_events(
                &db,
                utc("2026-10-31T00:00:00Z"),
                utc("2026-11-02T00:00:00Z")
            )
            .unwrap()
            .len(),
            1
        );

        remove_subscription(&db, &subscription.id).unwrap();
        assert!(ical_events(
            &db,
            utc("2026-01-01T00:00:00Z"),
            utc("2027-01-01T00:00:00Z")
        )
        .unwrap()
        .is_empty());
        assert_eq!(
            remove_subscription(&db, &subscription.id)
                .unwrap_err()
                .kind(),
            "invalidInput"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn rejects_invalid_subscriptions_without_storing_them() {
        let db = db();
        let dir = temp_dir("invalid");
        let file = dir.join("page.ics");
        std::fs::write(&file, "<html>Connexion requise</html>").unwrap();

        let not_ical = add_subscription(&db, "X", file.to_str().unwrap(), "")
            .await
            .unwrap_err();
        assert_eq!(not_ical.kind(), "parse");
        let bad_color = add_subscription(&db, "X", file.to_str().unwrap(), "bleu")
            .await
            .unwrap_err();
        assert_eq!(bad_color.kind(), "invalidInput");
        let bad_url = add_subscription(&db, "X", "ftp://exemple.fr/a.ics", "")
            .await
            .unwrap_err();
        assert_eq!(bad_url.kind(), "invalidInput");
        assert!(store::list(&db).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn colors_are_validated_or_picked_from_the_palette() {
        assert_eq!(normalize_color("", 0).unwrap(), PALETTE[0]);
        assert_eq!(normalize_color(" ", 9).unwrap(), PALETTE[1]);
        assert_eq!(normalize_color("#FFF", 0).unwrap(), "#fff");
        assert!(normalize_color("#12345", 0).is_err());
        assert!(normalize_color("red", 0).is_err());
    }

    #[test]
    fn windows_are_validated() {
        let from = utc("2026-09-01T00:00:00Z");
        assert!(validate_window(from, from + Duration::days(7)).is_ok());
        assert!(validate_window(from, from).is_err());
        assert!(validate_window(from, from - Duration::days(1)).is_err());
        assert!(validate_window(from, from + Duration::days(MAX_WINDOW_DAYS + 1)).is_err());
    }

    #[test]
    fn merge_tags_sources_dedupes_and_sorts() {
        let merged = merge_events(
            vec![event("ical:s:b", "2026-09-07T10:00:00Z", Some("#111111"))],
            vec![
                event("extranet:a", "2026-09-07T08:00:00Z", None),
                event("extranet:a", "2026-09-07T08:00:00Z", None),
            ],
            vec![event("moodle:c", "2026-09-07T09:00:00Z", None)],
        );
        let summary: Vec<_> = merged
            .iter()
            .map(|e| (e.id.as_str(), e.source, e.color.as_deref().unwrap()))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("extranet:a", EventSource::Extranet, EXTRANET_COLOR),
                ("moodle:c", EventSource::Moodle, MOODLE_COLOR),
                ("ical:s:b", EventSource::Ical, "#111111"),
            ]
        );
    }
}
