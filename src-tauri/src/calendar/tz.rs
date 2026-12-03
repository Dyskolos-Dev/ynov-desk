//! Fuseaux horaires : conversion heure locale → UTC et résolution des `TZID` iCal.
//!
//! Les flux iCal réels utilisent des identifiants très variés : IANA (`Europe/Paris`),
//! entre guillemets, préfixés (`/mozilla.org/20050126_1/Europe/Paris`) ou Windows
//! (`Romance Standard Time`, `(UTC+01:00) Bruxelles, Copenhague, Madrid, Paris`).

use chrono::{DateTime, Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

/// Fuseau par défaut : celui des campus YNOV. Sert pour les heures « flottantes » et les
/// événements sur la journée.
pub const DEFAULT_TZ: Tz = chrono_tz::Europe::Paris;

/// Convertit une heure locale de `tz` en UTC. Une heure ambiguë (passage à l'heure d'hiver)
/// prend la première occurrence ; une heure inexistante (passage à l'heure d'été) est décalée
/// d'une heure, comme le font les agendas courants.
pub fn local_to_utc(tz: Tz, naive: NaiveDateTime) -> DateTime<Utc> {
    match tz.from_local_datetime(&naive) {
        LocalResult::Single(dt) => dt.with_timezone(&Utc),
        LocalResult::Ambiguous(earliest, _) => earliest.with_timezone(&Utc),
        LocalResult::None => tz
            .from_local_datetime(&(naive + Duration::hours(1)))
            .earliest()
            .map_or_else(
                || Utc.from_utc_datetime(&naive),
                |dt| dt.with_timezone(&Utc),
            ),
    }
}

/// Minuit du jour `date` dans `tz`, en UTC (début d'un événement sur la journée).
pub fn date_start_utc(tz: Tz, date: NaiveDate) -> DateTime<Utc> {
    local_to_utc(tz, date.and_time(NaiveTime::MIN))
}

/// Correspondance des principaux noms de fuseaux Windows (Outlook, Exchange) vers IANA.
const WINDOWS_ZONES: &[(&str, Tz)] = &[
    ("romance standard time", chrono_tz::Europe::Paris),
    ("romance daylight time", chrono_tz::Europe::Paris),
    ("w. europe standard time", chrono_tz::Europe::Berlin),
    ("w. europe daylight time", chrono_tz::Europe::Berlin),
    ("central europe standard time", chrono_tz::Europe::Budapest),
    ("central european standard time", chrono_tz::Europe::Warsaw),
    ("gmt standard time", chrono_tz::Europe::London),
    ("greenwich standard time", chrono_tz::Atlantic::Reykjavik),
    ("morocco standard time", chrono_tz::Africa::Casablanca),
    ("e. europe standard time", chrono_tz::Europe::Chisinau),
    ("eastern standard time", chrono_tz::America::New_York),
    ("pacific standard time", chrono_tz::America::Los_Angeles),
    ("utc", chrono_tz::UTC),
    ("coordinated universal time", chrono_tz::UTC),
];

/// Villes reconnues dans les libellés longs de Windows (`(UTC+01:00) …, Paris`).
const CITY_HINTS: &[(&str, Tz)] = &[
    ("paris", chrono_tz::Europe::Paris),
    ("brussels", chrono_tz::Europe::Brussels),
    ("bruxelles", chrono_tz::Europe::Brussels),
    ("berlin", chrono_tz::Europe::Berlin),
    ("london", chrono_tz::Europe::London),
    ("londres", chrono_tz::Europe::London),
    ("casablanca", chrono_tz::Africa::Casablanca),
];

/// Résout un `TZID` iCal en fuseau IANA. `None` si l'identifiant n'est pas reconnu.
pub fn resolve_tzid(raw: &str) -> Option<Tz> {
    let cleaned = raw.trim().trim_matches('"').trim();
    if cleaned.is_empty() {
        return None;
    }
    if let Ok(tz) = cleaned.parse::<Tz>() {
        return Some(tz);
    }
    // Préfixes de type `/mozilla.org/20050126_1/Europe/Paris` : on essaie chaque suffixe.
    let parts: Vec<&str> = cleaned.split('/').filter(|p| !p.is_empty()).collect();
    for start in 0..parts.len() {
        if let Ok(tz) = parts[start..].join("/").parse::<Tz>() {
            return Some(tz);
        }
    }
    let lower = cleaned.to_lowercase();
    if let Some((_, tz)) = WINDOWS_ZONES.iter().find(|(name, _)| *name == lower) {
        return Some(*tz);
    }
    CITY_HINTS
        .iter()
        .find(|(city, _)| lower.contains(city))
        .map(|(_, tz)| *tz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_common_tzid_spellings() {
        let paris = Some(chrono_tz::Europe::Paris);
        assert_eq!(resolve_tzid("Europe/Paris"), paris);
        assert_eq!(resolve_tzid("\"Europe/Paris\""), paris);
        assert_eq!(resolve_tzid("/mozilla.org/20050126_1/Europe/Paris"), paris);
        assert_eq!(resolve_tzid("Romance Standard Time"), paris);
        assert_eq!(
            resolve_tzid("(UTC+01:00) Bruxelles, Copenhague, Madrid, Paris"),
            paris
        );
        assert_eq!(resolve_tzid("UTC"), Some(chrono_tz::UTC));
        assert_eq!(resolve_tzid("Mars/Olympus_Mons"), None);
        assert_eq!(resolve_tzid(""), None);
    }

    #[test]
    fn converts_local_times_across_dst() {
        let summer = NaiveDate::from_ymd_opt(2026, 7, 1)
            .unwrap()
            .and_hms_opt(8, 30, 0)
            .unwrap();
        assert_eq!(
            local_to_utc(DEFAULT_TZ, summer).to_rfc3339(),
            "2026-07-01T06:30:00+00:00"
        );
        let winter = NaiveDate::from_ymd_opt(2026, 12, 1)
            .unwrap()
            .and_hms_opt(8, 30, 0)
            .unwrap();
        assert_eq!(
            local_to_utc(DEFAULT_TZ, winter).to_rfc3339(),
            "2026-12-01T07:30:00+00:00"
        );
        // 29 mars 2026, 02:30 n'existe pas à Paris : décalé à 03:30 (UTC+2).
        let gap = NaiveDate::from_ymd_opt(2026, 3, 29)
            .unwrap()
            .and_hms_opt(2, 30, 0)
            .unwrap();
        assert_eq!(
            local_to_utc(DEFAULT_TZ, gap).to_rfc3339(),
            "2026-03-29T01:30:00+00:00"
        );
    }
}
