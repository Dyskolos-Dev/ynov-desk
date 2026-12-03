//! Page « absences et retards ».
//!
//! HTML : tableaux avec une colonne date (`Date`, `Jour`) et au moins une colonne horaire,
//! durée, matière ou type. Heures en heure de Paris.
//! JSON : liste d'objets (racine ou sous `absences` / `data` / `items`).

use chrono::{Duration, NaiveTime};
use scraper::Html;

use super::records::{has_empty_message, json_records, looks_like_json, table_records, Record};
use super::text::{
    normalize_label, paris_to_utc, parse_date, parse_minutes, parse_time, parse_yes_no, stable_id,
};
use crate::models::{Absence, AbsenceKind};

const DATE: &[&str] = &["date", "jour", "le", "date de l absence", "start date"];
const START: &[&str] = &[
    "debut",
    "heure debut",
    "heure de debut",
    "de",
    "horaire",
    "heure",
    "start",
    "start time",
];
const END: &[&str] = &[
    "fin",
    "heure fin",
    "heure de fin",
    "a",
    "jusqu a",
    "end",
    "end time",
];
const DURATION: &[&str] = &[
    "duree",
    "nb heures",
    "nombre d heures",
    "heures",
    "duration",
    "minutes",
];
const COURSE: &[&str] = &[
    "matiere",
    "cours",
    "module",
    "enseignement",
    "seance",
    "course",
    "course name",
    "subject",
];
const KIND: &[&str] = &["type", "nature", "categorie", "kind"];
const JUSTIFIED: &[&str] = &[
    "justifiee",
    "justifie",
    "justification",
    "justificatif",
    "statut",
    "etat",
    "justified",
    "status",
];
const REASON: &[&str] = &[
    "motif",
    "raison",
    "commentaire",
    "observation",
    "reason",
    "comment",
];
/// Au moins une de ces colonnes doit accompagner la date (sinon ce n'est pas le bon tableau).
const DETAIL: &[&str] = &[
    "debut",
    "horaire",
    "heure",
    "duree",
    "matiere",
    "cours",
    "type",
    "nature",
    "justifiee",
    "statut",
];
const EMPTY: &[&str] = &[
    "aucune absence",
    "aucun retard",
    "pas d absence",
    "aucune donnee",
];

/// Lit la page des absences.
pub fn parse_absences(body: &str) -> Result<Vec<Absence>, String> {
    let records = if looks_like_json(body) {
        json_records(body, &["absences", "data", "items", "results"])?
    } else {
        let document = Html::parse_document(body);
        match table_records(&document, &[DATE, DETAIL]) {
            Some(records) => records,
            None if has_empty_message(&document, EMPTY) => return Ok(Vec::new()),
            None => return Err("tableau des absences introuvable (colonnes « Date » et « Horaire », « Durée » ou « Matière » attendues)".into()),
        }
    };
    let absences: Vec<Absence> = records.iter().filter_map(absence_from).collect();
    if absences.len() < records.len() {
        return Err(format!(
            "{} ligne(s) d'absence sans date lisible",
            records.len() - absences.len()
        ));
    }
    Ok(absences)
}

/// Sépare une plage horaire écrite dans une seule cellule (`08:30 - 10:30`, `8h30 à 10h30`).
fn split_range(raw: &str) -> (Option<NaiveTime>, Option<NaiveTime>) {
    for separator in [" - ", "-", "–", " à ", " a "] {
        if let Some((start, end)) = raw.split_once(separator) {
            if let (Some(start), Some(end)) = (parse_time(start), parse_time(end)) {
                return (Some(start), Some(end));
            }
        }
    }
    (parse_time(raw), None)
}

fn absence_from(record: &Record) -> Option<Absence> {
    let date_text = record.get(DATE)?;
    let date = parse_date(&date_text)?;
    let (mut start, mut end) = record
        .get(START)
        .map_or((None, None), |raw| split_range(&raw));
    if start.is_none() {
        // Date et heure dans la même cellule (`07/09/2026 08:30`).
        start = date_text.split_whitespace().skip(1).find_map(parse_time);
    }
    if let Some(raw_end) = record.get(END) {
        end = parse_time(&raw_end).or(end);
    }
    let starts_at = paris_to_utc(date, start.unwrap_or(NaiveTime::MIN));
    let mut duration_minutes = record.get(DURATION).and_then(|raw| parse_minutes(&raw));
    let ends_at = match (start, end) {
        (Some(_), Some(end)) => Some(paris_to_utc(date, end)).filter(|ends| *ends > starts_at),
        _ => duration_minutes.map(|minutes| starts_at + Duration::minutes(i64::from(minutes))),
    };
    if duration_minutes.is_none() {
        duration_minutes =
            ends_at.and_then(|ends| u32::try_from((ends - starts_at).num_minutes()).ok());
    }

    let kind_text = record.get(KIND).unwrap_or_default();
    let kind = if normalize_label(&kind_text).contains("retard") {
        AbsenceKind::Late
    } else {
        AbsenceKind::Absence
    };
    let course_name = record.get(COURSE);
    let justified = record
        .get(JUSTIFIED)
        .and_then(|raw| parse_yes_no(&raw))
        .unwrap_or(false);
    Some(Absence {
        id: stable_id(
            "extranet-absence",
            &[
                &starts_at.to_rfc3339(),
                course_name.as_deref().unwrap_or_default(),
                &kind_text,
            ],
        ),
        kind,
        course_name,
        starts_at,
        ends_at,
        duration_minutes,
        justified,
        reason: record.get(REASON),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_html_fixture() {
        let absences = parse_absences(include_str!("../fixtures/absences.html")).unwrap();
        assert_eq!(absences.len(), 3, "{absences:#?}");

        let first = &absences[0];
        assert_eq!(first.kind, AbsenceKind::Absence);
        assert_eq!(first.course_name.as_deref(), Some("Algorithmique"));
        assert_eq!(first.starts_at.to_rfc3339(), "2026-09-14T07:00:00+00:00");
        assert_eq!(
            first.ends_at.map(|d| d.to_rfc3339()).as_deref(),
            Some("2026-09-14T10:00:00+00:00")
        );
        assert_eq!(first.duration_minutes, Some(180));
        assert!(first.justified);
        assert_eq!(first.reason.as_deref(), Some("Certificat médical"));

        let late = &absences[1];
        assert_eq!(late.kind, AbsenceKind::Late);
        assert_eq!(late.duration_minutes, Some(15));
        assert!(!late.justified);
        assert_eq!(late.reason, None);
        assert_eq!(late.starts_at.to_rfc3339(), "2026-09-21T12:00:00+00:00");
        assert_eq!(
            late.ends_at.map(|d| d.to_rfc3339()).as_deref(),
            Some("2026-09-21T12:15:00+00:00")
        );

        // Plage horaire dans une seule cellule, heure d'hiver (UTC+1).
        let winter = &absences[2];
        assert_eq!(winter.starts_at.to_rfc3339(), "2026-11-03T13:30:00+00:00");
        assert_eq!(winter.duration_minutes, Some(120));
        assert!(!winter.justified);
    }

    #[test]
    fn parses_json_empty_pages_and_rejects_unknown_layouts() {
        let absences = parse_absences(
            r#"[{"date": "2026-10-05", "start": "09:00", "duration": "1h", "type": "Absence", "justified": true}]"#,
        )
        .unwrap();
        assert_eq!(absences.len(), 1);
        assert_eq!(
            absences[0].starts_at.to_rfc3339(),
            "2026-10-05T07:00:00+00:00"
        );
        assert_eq!(absences[0].duration_minutes, Some(60));
        assert!(absences[0].justified);

        assert!(
            parse_absences("<div class='empty'>Aucune absence enregistrée</div>")
                .unwrap()
                .is_empty()
        );
        assert!(parse_absences("<table><tr><th>Date</th><th>Heure</th></tr><tr><td>bientôt</td><td>9h</td></tr></table>").is_err());
        assert!(parse_absences("<html><body>Maintenance</body></html>").is_err());
    }
}
