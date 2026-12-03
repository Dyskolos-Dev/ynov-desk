//! Petits analyseurs de texte français : libellés, nombres, dates, heures, durées, oui/non.

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, Utc};
use scraper::ElementRef;

use crate::calendar::tz::{local_to_utc, DEFAULT_TZ};

/// Libellé normalisé pour comparer des en-têtes : minuscules, sans accents, ponctuation
/// remplacée par des espaces (`« Prénom : »` → `prenom`, `N° étudiant` → `n etudiant`).
pub fn normalize_label(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars().flat_map(char::to_lowercase) {
        let ch = match ch {
            'à' | 'á' | 'â' | 'ä' | 'ã' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ÿ' => 'y',
            'œ' => {
                out.push_str("oe");
                continue;
            }
            ch if ch.is_alphanumeric() => ch,
            _ => ' ',
        };
        out.push(ch);
    }
    clean(&out)
}

/// Espaces (y compris insécables) réduits à un seul, sans espaces autour.
pub fn clean(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Texte visible d'un élément, nœuds séparés par des espaces.
pub fn element_text(element: ElementRef<'_>) -> String {
    clean(&element.text().collect::<Vec<_>>().join(" "))
}

/// `Some(texte)` si non vide (après nettoyage) et différent d'un tiret de remplissage.
pub fn non_empty(raw: &str) -> Option<String> {
    let cleaned = clean(raw);
    match cleaned.as_str() {
        "" | "-" | "–" | "—" | "/" | "N/A" | "n/a" => None,
        _ => Some(cleaned),
    }
}

/// Nombre à la française (`14,50`, `14.5`, `1 234,5`).
pub fn parse_number(raw: &str) -> Option<f64> {
    let compact: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{202f}')
        .collect();
    let compact = compact.replace(',', ".");
    if compact.is_empty() || !compact.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    compact
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

/// Note éventuellement suivie de son barème : `14,5/20` → (14.5, Some(20)), `15` → (15, None).
/// Une note non numérique (`ABS`, `A`) donne `(None, None)`.
pub fn parse_grade(raw: &str) -> (Option<f64>, Option<f64>) {
    match raw.split_once('/') {
        Some((value, max)) => (parse_number(value), parse_number(max)),
        None => (parse_number(raw), None),
    }
}

/// Première date trouvée dans le texte : `07/09/2026`, `7/9/26`, `2026-09-07`, `07-09-2026`,
/// `07.09.2026`, éventuellement précédée du jour (`lun. 07/09/2026`).
pub fn parse_date(raw: &str) -> Option<NaiveDate> {
    raw.split(|c: char| c.is_whitespace() || c == ',' || c == 'T')
        .filter(|token| !token.is_empty())
        .find_map(|token| {
            let token = token.trim_matches(|c: char| !c.is_ascii_digit());
            ["%d/%m/%Y", "%Y-%m-%d", "%d-%m-%Y", "%d.%m.%Y", "%d/%m/%y"]
                .iter()
                .find_map(|format| {
                    NaiveDate::parse_from_str(token, format)
                        .ok()
                        // `%Y` lit aussi « 26 » (an 26) : on passe alors au format `%y`.
                        .filter(|date| date.year() >= 1900)
                })
        })
}

/// Heure : `08:30`, `8h30`, `08h`, `8 h 30`, `08:30:00`.
pub fn parse_time(raw: &str) -> Option<NaiveTime> {
    let compact: String = raw
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let compact = compact.replace('h', ":");
    let mut parts = compact.split(':');
    let hours: u32 = parts.next()?.parse().ok()?;
    let minutes: u32 = match parts.next() {
        None | Some("") => 0,
        Some(minutes) => minutes.parse().ok()?,
    };
    let seconds: u32 = match parts.next() {
        None | Some("") => 0,
        Some(seconds) => seconds.parse().ok()?,
    };
    NaiveTime::from_hms_opt(hours, minutes, seconds)
}

/// Durée en minutes : `1h30`, `2h`, `90 min`, `01:30`, `45` (minutes).
pub fn parse_minutes(raw: &str) -> Option<u32> {
    let compact: String = raw
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if compact.is_empty() {
        return None;
    }
    if let Some(minutes) = compact
        .strip_suffix("minutes")
        .or_else(|| compact.strip_suffix("min"))
        .or_else(|| compact.strip_suffix("mn"))
    {
        return minutes.parse().ok();
    }
    if compact.contains('h') || compact.contains(':') {
        let time = compact.replace('h', ":");
        let (hours, minutes) = time.split_once(':')?;
        let hours: u32 = hours.parse().ok()?;
        let minutes: u32 = if minutes.is_empty() {
            0
        } else {
            minutes.parse().ok()?
        };
        return Some(hours * 60 + minutes);
    }
    compact.parse().ok()
}

/// Oui / non : `Oui`, `Justifiée`, `✓`, `X` → vrai ; `Non`, `Non justifiée`, `✗` → faux.
pub fn parse_yes_no(raw: &str) -> Option<bool> {
    let label = normalize_label(raw);
    if label.starts_with("non") || label.starts_with("no ") || label == "no" || label == "false" {
        return Some(false);
    }
    match label.as_str() {
        "oui" | "yes" | "true" | "1" | "x" | "justifiee" | "justifie" | "justifiees" => Some(true),
        "0" => Some(false),
        _ => match raw.trim() {
            "✓" | "✔" | "☑" => Some(true),
            "✗" | "✘" | "☐" => Some(false),
            _ => None,
        },
    }
}

/// Date et heure locales (heure de Paris) en UTC.
pub fn paris_to_utc(date: NaiveDate, time: NaiveTime) -> DateTime<Utc> {
    local_to_utc(DEFAULT_TZ, date.and_time(time))
}

/// Identifiant stable dérivé de plusieurs champs.
pub fn stable_id(prefix: &str, parts: &[&str]) -> String {
    format!(
        "{prefix}-{:016x}",
        crate::calendar::ical::fnv1a(&parts.join("\u{1f}"))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_labels() {
        assert_eq!(normalize_label("  Prénom : "), "prenom");
        assert_eq!(normalize_label("N° étudiant"), "n etudiant");
        assert_eq!(normalize_label("Coeff."), "coeff");
        assert_eq!(normalize_label("Note /20"), "note 20");
        assert_eq!(normalize_label("Œuvre"), "oeuvre");
    }

    #[test]
    fn parses_numbers_and_grades() {
        assert_eq!(parse_number("14,50"), Some(14.5));
        assert_eq!(parse_number(" 1 234,5 "), Some(1234.5));
        assert_eq!(parse_number("ABS"), None);
        assert_eq!(parse_number("-"), None);
        assert_eq!(parse_grade("14,5 / 20"), (Some(14.5), Some(20.0)));
        assert_eq!(parse_grade("8"), (Some(8.0), None));
        assert_eq!(parse_grade("Absent"), (None, None));
    }

    #[test]
    fn parses_dates_times_and_durations() {
        let date = NaiveDate::from_ymd_opt(2026, 9, 7);
        assert_eq!(parse_date("07/09/2026"), date);
        assert_eq!(parse_date("lun. 07/09/2026"), date);
        assert_eq!(parse_date("2026-09-07"), date);
        assert_eq!(parse_date("2026-09-07T08:30:00"), date);
        assert_eq!(parse_date("7/9/26"), date);
        assert_eq!(parse_date("demain"), None);

        assert_eq!(parse_time("08:30"), NaiveTime::from_hms_opt(8, 30, 0));
        assert_eq!(parse_time("8h30"), NaiveTime::from_hms_opt(8, 30, 0));
        assert_eq!(parse_time("14 h"), NaiveTime::from_hms_opt(14, 0, 0));
        assert_eq!(parse_time("10:15:00"), NaiveTime::from_hms_opt(10, 15, 0));
        assert_eq!(parse_time("matin"), None);
        assert_eq!(parse_time("25:00"), None);

        assert_eq!(parse_minutes("1h30"), Some(90));
        assert_eq!(parse_minutes("2h"), Some(120));
        assert_eq!(parse_minutes("90 min"), Some(90));
        assert_eq!(parse_minutes("01:30"), Some(90));
        assert_eq!(parse_minutes("45"), Some(45));
        assert_eq!(parse_minutes(""), None);
    }

    #[test]
    fn parses_yes_no() {
        assert_eq!(parse_yes_no("Oui"), Some(true));
        assert_eq!(parse_yes_no("Justifiée"), Some(true));
        assert_eq!(parse_yes_no("Non justifiée"), Some(false));
        assert_eq!(parse_yes_no("NON"), Some(false));
        assert_eq!(parse_yes_no("✓"), Some(true));
        assert_eq!(parse_yes_no("En attente"), None);
    }

    #[test]
    fn converts_paris_time_and_builds_stable_ids() {
        let date = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
        let time = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        assert_eq!(
            paris_to_utc(date, time).to_rfc3339(),
            "2026-09-07T07:00:00+00:00"
        );
        assert_eq!(stable_id("g", &["a", "b"]), stable_id("g", &["a", "b"]));
        assert_ne!(stable_id("g", &["ab", ""]), stable_id("g", &["a", "b"]));
    }
}
