//! Page « emploi du temps ».
//!
//! JSON (le cas le plus probable : flux d'un calendrier type FullCalendar) : liste d'objets
//! `{ id, title, start, end, allDay, location, … }` (racine ou sous `events` / `data` /
//! `items`), dates ISO 8601 avec ou sans décalage (sans décalage = heure de Paris).
//! HTML : tableau avec une colonne date, une colonne début et une colonne intitulé.

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use scraper::Html;

use super::records::{has_empty_message, json_records, looks_like_json, table_records, Record};
use super::text::{paris_to_utc, parse_date, parse_time, parse_yes_no, stable_id};
use crate::calendar::service::EXTRANET_COLOR;
use crate::calendar::tz::{date_start_utc, DEFAULT_TZ};
use crate::models::{CalendarEvent, EventSource};

const TITLE: &[&str] = &[
    "title",
    "titre",
    "matiere",
    "cours",
    "intitule",
    "libelle",
    "module",
    "enseignement",
    "summary",
    "name",
];
const DATE: &[&str] = &["date", "jour"];
const START: &[&str] = &[
    "start",
    "debut",
    "heure debut",
    "date debut",
    "start date",
    "horaire",
    "heure",
    "de",
];
const END: &[&str] = &["end", "fin", "heure fin", "date fin", "end date", "a"];
const ALL_DAY: &[&str] = &["all day", "journee entiere", "journee"];
const LOCATION: &[&str] = &[
    "location",
    "salle",
    "salles",
    "lieu",
    "room",
    "rooms",
    "classroom",
];
const TEACHER: &[&str] = &[
    "intervenant",
    "intervenants",
    "enseignant",
    "professeur",
    "formateur",
    "teacher",
];
const KIND: &[&str] = &["type", "nature", "type de cours", "category"];
const DESCRIPTION: &[&str] = &["description", "commentaire", "details", "remarque"];
const ID: &[&str] = &["id", "uid", "identifiant"];
const URL: &[&str] = &["url", "lien", "link"];
const EMPTY: &[&str] = &[
    "aucun cours",
    "aucun evenement",
    "aucune seance",
    "pas de cours",
];

/// Lit la page de l'emploi du temps.
pub fn parse_schedule(body: &str) -> Result<Vec<CalendarEvent>, String> {
    let records = if looks_like_json(body) {
        json_records(body, &["events", "data", "items", "cours", "seances"])?
    } else {
        let document = Html::parse_document(body);
        match table_records(&document, &[DATE, START, TITLE]) {
            Some(records) => records,
            None if has_empty_message(&document, EMPTY) => return Ok(Vec::new()),
            None => {
                return Err(
                    "emploi du temps introuvable (colonnes « Date », « Début » et « Matière » attendues)"
                        .into(),
                )
            }
        }
    };
    let events: Vec<CalendarEvent> = records.iter().filter_map(event_from).collect();
    if events.len() < records.len() {
        return Err(format!(
            "{} cours sans intitulé ou date lisible",
            records.len() - events.len()
        ));
    }
    Ok(events)
}

/// Date-heure : ISO 8601 avec décalage, ISO sans décalage (Paris), ou date + heure
/// françaises (`07/09/2026 08:30`). Une heure seule utilise `day`. Renvoie l'instant et
/// `true` si une heure était présente.
fn parse_moment(raw: &str, day: Option<NaiveDate>) -> Option<(DateTime<Utc>, bool)> {
    let raw = raw.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Some((dt.with_timezone(&Utc), true));
    }
    for format in [
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
    ] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(raw, format) {
            return Some((paris_to_utc(naive.date(), naive.time()), true));
        }
    }
    let date = parse_date(raw).or(day)?;
    let time = raw
        .split(|c: char| c.is_whitespace() || c == 'T')
        .filter(|token| !token.contains(['/', '-', '.']))
        .find_map(parse_time);
    Some(match time {
        Some(time) => (paris_to_utc(date, time), true),
        None => (date_start_utc(DEFAULT_TZ, date), false),
    })
}

fn split_range(raw: &str) -> Option<(String, String)> {
    [" - ", "–", " à "].iter().find_map(|separator| {
        raw.split_once(separator)
            .map(|(start, end)| (start.trim().to_owned(), end.trim().to_owned()))
    })
}

fn event_from(record: &Record) -> Option<CalendarEvent> {
    let title = record.get(TITLE)?;
    let day = record.get(DATE).as_deref().and_then(parse_date);
    let mut start_raw = record.get(START).or_else(|| record.get(DATE))?;
    let mut end_raw = record.get(END);
    if end_raw.is_none() {
        if let Some((start, end)) = split_range(&start_raw) {
            start_raw = start;
            end_raw = Some(end);
        }
    }
    let (start, has_time) = parse_moment(&start_raw, day)?;
    let start_day = day.or_else(|| Some(start.with_timezone(&DEFAULT_TZ).date_naive()));
    let end = end_raw
        .as_deref()
        .and_then(|raw| parse_moment(raw, start_day))
        .map(|(end, _)| end)
        .filter(|end| *end >= start);
    let all_day = record
        .get(ALL_DAY)
        .and_then(|raw| parse_yes_no(&raw))
        .unwrap_or(!has_time);

    let mut details = Vec::new();
    if let Some(kind) = record.get(KIND) {
        details.push(kind);
    }
    if let Some(teacher) = record.get(TEACHER) {
        details.push(format!("Intervenant : {teacher}"));
    }
    if let Some(description) = record.get(DESCRIPTION) {
        details.push(description);
    }
    let location = record.get(LOCATION);
    let id = record.get_exact(ID).unwrap_or_else(|| {
        stable_id(
            "seance",
            &[
                &start.to_rfc3339(),
                &title,
                location.as_deref().unwrap_or_default(),
            ],
        )
    });
    Some(CalendarEvent {
        id: format!("extranet:{id}"),
        source: EventSource::Extranet,
        subscription_id: None,
        title,
        description: (!details.is_empty()).then(|| details.join("\n")),
        location,
        start,
        end,
        all_day,
        color: Some(EXTRANET_COLOR.to_owned()),
        url: record.get(URL),
        course_id: None,
    })
}

/// Paramètres de requête de l'emploi du temps : jours (heure de Paris) de `from` à `to` inclus.
pub fn window_query(from: DateTime<Utc>, to: DateTime<Utc>) -> (String, String) {
    let day = |instant: DateTime<Utc>| instant.with_timezone(&DEFAULT_TZ).date_naive();
    let last = day(to - chrono::Duration::seconds(1)).max(day(from));
    (
        day(from).format("%Y-%m-%d").to_string(),
        (last + chrono::Duration::days(1))
            .format("%Y-%m-%d")
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_json_fixture() {
        let events = parse_schedule(include_str!("../fixtures/schedule.json")).unwrap();
        assert_eq!(events.len(), 3, "{events:#?}");

        let first = &events[0];
        assert_eq!(first.id, "extranet:84512");
        assert_eq!(first.title, "Développement web");
        assert_eq!(first.start.to_rfc3339(), "2026-09-07T07:00:00+00:00");
        assert_eq!(
            first.end.map(|d| d.to_rfc3339()).as_deref(),
            Some("2026-09-07T10:00:00+00:00")
        );
        assert_eq!(first.location.as_deref(), Some("Salle 204"));
        assert_eq!(
            first.description.as_deref(),
            Some("Cours\nIntervenant : M. Martin")
        );
        assert_eq!(first.source, EventSource::Extranet);
        assert_eq!(first.color.as_deref(), Some(EXTRANET_COLOR));
        assert!(!first.all_day);

        // Décalage explicite.
        assert_eq!(events[1].start.to_rfc3339(), "2026-09-07T12:00:00+00:00");
        // Journée entière.
        assert!(events[2].all_day);
        assert_eq!(events[2].start.to_rfc3339(), "2026-09-08T22:00:00+00:00");
    }

    #[test]
    fn parses_the_html_fixture() {
        let events = parse_schedule(include_str!("../fixtures/schedule.html")).unwrap();
        assert_eq!(events.len(), 2, "{events:#?}");
        assert_eq!(events[0].title, "Algorithmique");
        assert_eq!(events[0].start.to_rfc3339(), "2026-11-02T08:00:00+00:00");
        assert_eq!(
            events[0].end.map(|d| d.to_rfc3339()).as_deref(),
            Some("2026-11-02T10:00:00+00:00")
        );
        assert_eq!(events[0].location.as_deref(), Some("Amphi A"));
        assert!(events[0].id.starts_with("extranet:seance-"));
        // Plage horaire dans une seule cellule.
        assert_eq!(events[1].start.to_rfc3339(), "2026-11-02T13:30:00+00:00");
        assert_eq!(
            events[1].end.map(|d| d.to_rfc3339()).as_deref(),
            Some("2026-11-02T16:30:00+00:00")
        );
        assert_eq!(
            events[1].description.as_deref(),
            Some("Intervenant : Mme Durand")
        );
    }

    #[test]
    fn empty_and_unknown_pages() {
        assert!(parse_schedule("<p>Aucun cours cette semaine</p>")
            .unwrap()
            .is_empty());
        assert!(parse_schedule("[]").unwrap().is_empty());
        assert!(parse_schedule("<html><body><div id='app'></div></body></html>").is_err());
        assert!(parse_schedule(r#"[{"title": "X", "start": "bientôt"}]"#).is_err());
    }

    #[test]
    fn window_query_uses_paris_days() {
        let from = DateTime::parse_from_rfc3339("2026-09-06T22:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let to = DateTime::parse_from_rfc3339("2026-09-13T22:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(
            window_query(from, to),
            ("2026-09-07".to_owned(), "2026-09-14".to_owned())
        );
    }
}
