//! Lecture des flux iCal (RFC 5545) et expansion des récurrences sur une fenêtre de temps.
//!
//! Le flux est d'abord réduit à une liste de [`IcalEvent`] (forme sérialisable, mise en
//! cache en base par abonnement), puis [`expand`] calcule les occurrences d'une fenêtre :
//! - fuseaux : `TZID` (IANA, Windows, préfixés), heures UTC (`Z`), heures flottantes
//!   (fuseau du calendrier `X-WR-TIMEZONE`, sinon Europe/Paris) ;
//! - événements sur la journée (`VALUE=DATE`) : début à minuit dans le fuseau du calendrier ;
//! - récurrences : `RRULE` (via le crate `rrule`), `RDATE`, `EXDATE`, exceptions
//!   `RECURRENCE-ID` (occurrence déplacée ou annulée) ;
//! - `STATUS:CANCELLED` : l'événement n'est pas affiché.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use icalendar::parser::{read_components, unfold, Component, Property};
use icalendar::rrule::{RRule, Tz as RruleTz, Unvalidated};
use serde::{Deserialize, Serialize};

use super::tz::{date_start_utc, local_to_utc, resolve_tzid, DEFAULT_TZ};

/// Nombre maximal d'occurrences calculées par événement récurrent et par fenêtre.
const MAX_OCCURRENCES: u16 = 5000;

/// Date de début ou de fin d'un événement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EventTime {
    /// Instant précis, avec le fuseau IANA dans lequel il a été exprimé (pour les récurrences).
    DateTime { utc: DateTime<Utc>, tz: String },
    /// Journée entière.
    Date { date: NaiveDate },
}

impl EventTime {
    fn is_date(&self) -> bool {
        matches!(self, Self::Date { .. })
    }

    /// Instant correspondant ; une date est prise à minuit dans `display_tz`.
    pub fn instant(&self, display_tz: Tz) -> DateTime<Utc> {
        match self {
            Self::DateTime { utc, .. } => *utc,
            Self::Date { date } => date_start_utc(display_tz, *date),
        }
    }

    /// Jour correspondant dans `display_tz`.
    fn date(&self, display_tz: Tz) -> NaiveDate {
        match self {
            Self::DateTime { utc, .. } => utc.with_timezone(&display_tz).date_naive(),
            Self::Date { date } => *date,
        }
    }
}

/// Événement (`VEVENT`) tel que lu dans le flux, avant expansion des récurrences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IcalEvent {
    pub uid: String,
    pub summary: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub url: Option<String>,
    pub start: EventTime,
    pub end: Option<EventTime>,
    /// Règle `RRULE` brute (sans le préfixe `RRULE:`).
    pub rrule: Option<String>,
    pub rdates: Vec<EventTime>,
    pub exdates: Vec<EventTime>,
    /// Occurrence d'origine remplacée par cet événement (exception d'une série).
    pub recurrence_id: Option<EventTime>,
    pub cancelled: bool,
}

/// Contenu utile d'un flux iCal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedCalendar {
    /// Nom du calendrier (`X-WR-CALNAME`).
    pub name: Option<String>,
    /// Fuseau IANA du calendrier (`X-WR-TIMEZONE`), Europe/Paris par défaut.
    pub timezone: String,
    pub events: Vec<IcalEvent>,
}

impl ParsedCalendar {
    /// Fuseau du calendrier.
    pub fn tz(&self) -> Tz {
        self.timezone.parse().unwrap_or(DEFAULT_TZ)
    }
}

/// Occurrence d'un événement dans une fenêtre.
#[derive(Debug, Clone, PartialEq)]
pub struct Occurrence<'a> {
    pub event: &'a IcalEvent,
    /// Clé stable : UID + instant de l'occurrence d'origine.
    pub key: String,
    pub start: DateTime<Utc>,
    pub end: Option<DateTime<Utc>>,
    pub all_day: bool,
}

// ---------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------

/// Lit un flux iCal. L'erreur est un message lisible (en français).
pub fn parse_ics(text: &str) -> Result<ParsedCalendar, String> {
    let text = text.trim_start_matches('\u{feff}');
    if !text.to_ascii_uppercase().contains("BEGIN:VCALENDAR") {
        return Err("le document n'est pas un calendrier iCal (BEGIN:VCALENDAR absent)".into());
    }
    let unfolded = unfold(text);
    let roots = read_components(&unfolded).map_err(|err| {
        let detail = err.lines().take(3).collect::<Vec<_>>().join(" ");
        format!("calendrier iCal invalide ({detail})")
    })?;

    let calendars: Vec<&Component<'_>> =
        roots.iter().filter(|root| is(root, "VCALENDAR")).collect();
    let mut name = None;
    let mut timezone = None;
    for calendar in &calendars {
        name = name.or_else(|| text_prop(calendar, "X-WR-CALNAME"));
        timezone = timezone
            .or_else(|| text_prop(calendar, "X-WR-TIMEZONE").and_then(|raw| resolve_tzid(&raw)));
    }
    let default_tz = timezone.unwrap_or(DEFAULT_TZ);

    let mut events = Vec::new();
    let vevents = calendars
        .iter()
        .flat_map(|calendar| calendar.components.iter())
        .chain(roots.iter())
        .filter(|component| is(component, "VEVENT"));
    for component in vevents {
        if let Some(event) = parse_event(component, default_tz) {
            events.push(event);
        }
    }
    Ok(ParsedCalendar {
        name,
        timezone: default_tz.name().to_owned(),
        events,
    })
}

fn is(component: &Component<'_>, name: &str) -> bool {
    component.name.as_str().eq_ignore_ascii_case(name)
}

fn props<'c, 'a>(
    component: &'c Component<'a>,
    name: &'c str,
) -> impl Iterator<Item = &'c Property<'a>> + 'c {
    component
        .properties
        .iter()
        .filter(move |prop| prop.name.as_str().eq_ignore_ascii_case(name))
}

fn param(prop: &Property<'_>, key: &str) -> Option<String> {
    prop.params
        .iter()
        .find(|param| param.key.as_str().eq_ignore_ascii_case(key))
        .and_then(|param| param.val.as_ref())
        .map(|val| val.as_str().trim_matches('"').to_owned())
}

/// Valeur texte (déjà déséchappée par le parseur), sans espaces autour, `None` si vide.
fn text_prop(component: &Component<'_>, name: &str) -> Option<String> {
    props(component, name)
        .next()
        .map(|prop| prop.val.as_str().trim().replace("\r\n", "\n"))
        .filter(|value| !value.is_empty())
}

fn parse_event(component: &Component<'_>, default_tz: Tz) -> Option<IcalEvent> {
    let start = props(component, "DTSTART")
        .next()
        .and_then(|prop| parse_times(prop, default_tz).into_iter().next())?;

    let end = props(component, "DTEND")
        .next()
        .and_then(|prop| parse_times(prop, default_tz).into_iter().next())
        .or_else(|| {
            let duration = props(component, "DURATION")
                .next()
                .and_then(|prop| parse_duration(prop.val.as_str()))?;
            Some(match &start {
                EventTime::Date { date } => EventTime::Date {
                    date: *date + Duration::days(duration.num_days()),
                },
                EventTime::DateTime { utc, tz } => EventTime::DateTime {
                    utc: *utc + duration,
                    tz: tz.clone(),
                },
            })
        })
        .filter(|end| end.instant(default_tz) >= start.instant(default_tz));

    let summary = text_prop(component, "SUMMARY").unwrap_or_default();
    let uid = text_prop(component, "UID").unwrap_or_else(|| {
        format!(
            "{:016x}",
            fnv1a(&format!("{summary}|{}", start.instant(default_tz)))
        )
    });
    let all_times = |name: &str| -> Vec<EventTime> {
        props(component, name)
            .flat_map(|prop| parse_times(prop, default_tz))
            .collect()
    };

    Some(IcalEvent {
        uid,
        summary,
        description: text_prop(component, "DESCRIPTION"),
        location: text_prop(component, "LOCATION"),
        url: text_prop(component, "URL"),
        rrule: props(component, "RRULE")
            .next()
            .map(|prop| prop.val.as_str().trim().to_owned())
            .filter(|rule| !rule.is_empty()),
        rdates: all_times("RDATE"),
        exdates: all_times("EXDATE"),
        recurrence_id: props(component, "RECURRENCE-ID")
            .next()
            .and_then(|prop| parse_times(prop, default_tz).into_iter().next()),
        cancelled: text_prop(component, "STATUS")
            .is_some_and(|status| status.eq_ignore_ascii_case("CANCELLED")),
        start,
        end,
    })
}

/// Lit une propriété de date (éventuellement une liste séparée par des virgules).
fn parse_times(prop: &Property<'_>, default_tz: Tz) -> Vec<EventTime> {
    let is_date = param(prop, "VALUE").is_some_and(|value| value.eq_ignore_ascii_case("DATE"));
    let tzid = param(prop, "TZID");
    prop.val
        .as_str()
        .split(',')
        .filter_map(|raw| parse_time_value(raw, is_date, tzid.as_deref(), default_tz))
        .collect()
}

fn parse_time_value(
    raw: &str,
    is_date: bool,
    tzid: Option<&str>,
    default_tz: Tz,
) -> Option<EventTime> {
    // Une période (`VALUE=PERIOD`) commence par son instant de début.
    let raw = raw.trim().split('/').next()?.trim();
    if is_date || (raw.len() == 8 && raw.bytes().all(|b| b.is_ascii_digit())) {
        return NaiveDate::parse_from_str(raw, "%Y%m%d")
            .ok()
            .map(|date| EventTime::Date { date });
    }
    if let Some(utc) = raw.strip_suffix(['Z', 'z']) {
        return parse_naive(utc).map(|naive| EventTime::DateTime {
            utc: Utc.from_utc_datetime(&naive),
            tz: "UTC".to_owned(),
        });
    }
    let naive = parse_naive(raw)?;
    let tz = match tzid {
        Some(tzid) => resolve_tzid(tzid).unwrap_or_else(|| {
            log::debug!("fuseau iCal inconnu {tzid:?} : {default_tz} utilisé");
            default_tz
        }),
        None => default_tz,
    };
    Some(EventTime::DateTime {
        utc: local_to_utc(tz, naive),
        tz: tz.name().to_owned(),
    })
}

fn parse_naive(raw: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(raw, "%Y%m%dT%H%M%S")
        .or_else(|_| NaiveDateTime::parse_from_str(raw, "%Y%m%dT%H%M"))
        .ok()
}

/// Durée iCal (`P1D`, `PT1H30M`, `P2W`, `-PT15M`…).
pub fn parse_duration(raw: &str) -> Option<Duration> {
    let raw = raw.trim();
    let (negative, rest) = match raw.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, raw.strip_prefix('+').unwrap_or(raw)),
    };
    let rest = rest.strip_prefix(['P', 'p'])?;
    let mut total = Duration::zero();
    let mut number = String::new();
    let mut in_time = false;
    for ch in rest.chars() {
        if ch.is_ascii_digit() {
            number.push(ch);
            continue;
        }
        let ch = ch.to_ascii_uppercase();
        if ch == 'T' {
            in_time = true;
            continue;
        }
        let value: i64 = number.parse().ok()?;
        number.clear();
        total += match (ch, in_time) {
            ('W', false) => Duration::weeks(value),
            ('D', false) => Duration::days(value),
            ('H', true) => Duration::hours(value),
            ('M', true) => Duration::minutes(value),
            ('S', true) => Duration::seconds(value),
            _ => return None,
        };
    }
    if !number.is_empty() {
        return None;
    }
    Some(if negative { -total } else { total })
}

/// Hachage FNV-1a 64 bits : stable d'une version de Rust à l'autre (identifiants dérivés).
pub fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

// ---------------------------------------------------------------------------
// Expansion
// ---------------------------------------------------------------------------

/// Occurrences des événements de `calendar` qui chevauchent `[from, to)`, triées par début.
pub fn expand(
    calendar: &ParsedCalendar,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Vec<Occurrence<'_>> {
    let display_tz = calendar.tz();

    // Occurrences d'origine remplacées par une exception, par UID.
    let mut overridden: HashMap<&str, HashSet<i64>> = HashMap::new();
    for event in &calendar.events {
        if let Some(rid) = &event.recurrence_id {
            overridden
                .entry(event.uid.as_str())
                .or_default()
                .insert(rid.instant(display_tz).timestamp());
        }
    }

    let mut occurrences = Vec::new();
    for event in &calendar.events {
        if event.cancelled {
            continue;
        }
        if let Some(rid) = &event.recurrence_id {
            // Exception : une seule occurrence, identifiée par l'occurrence qu'elle remplace.
            let start = event.start.instant(display_tz);
            let end = event.end.as_ref().map(|end| end.instant(display_tz));
            if overlaps(start, end, from, to) {
                occurrences.push(Occurrence {
                    event,
                    key: format!("{}@{}", event.uid, rid.instant(display_tz).timestamp()),
                    start,
                    end,
                    all_day: event.start.is_date(),
                });
            }
            continue;
        }
        let skipped = overridden.get(event.uid.as_str());
        if event.start.is_date() {
            expand_all_day(event, display_tz, skipped, from, to, &mut occurrences);
        } else {
            expand_timed(event, display_tz, skipped, from, to, &mut occurrences);
        }
    }
    occurrences.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| a.key.cmp(&b.key)));
    occurrences
}

fn overlaps(
    start: DateTime<Utc>,
    end: Option<DateTime<Utc>>,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> bool {
    let end = end.unwrap_or(start).max(start);
    start < to && (end > from || start >= from)
}

fn expand_timed<'a>(
    event: &'a IcalEvent,
    display_tz: Tz,
    skipped: Option<&HashSet<i64>>,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    out: &mut Vec<Occurrence<'a>>,
) {
    let EventTime::DateTime { utc: base, tz } = &event.start else {
        return;
    };
    let length = event
        .end
        .as_ref()
        .map(|end| end.instant(display_tz) - *base);
    let mut starts = match &event.rrule {
        Some(rule) => {
            let tz = tz.parse::<Tz>().unwrap_or(display_tz);
            let after = from - length.unwrap_or_else(Duration::zero) - Duration::seconds(1);
            expand_rrule_timed(rule, *base, tz, after, to).unwrap_or_else(|err| {
                log::warn!("récurrence iCal ignorée ({}) : {err}", event.uid);
                vec![*base]
            })
        }
        None => vec![*base],
    };
    starts.extend(event.rdates.iter().map(|rdate| rdate.instant(display_tz)));
    let excluded: HashSet<i64> = event
        .exdates
        .iter()
        .map(|exdate| exdate.instant(display_tz).timestamp())
        .collect();
    starts.sort();
    starts.dedup();
    for start in starts {
        let ts = start.timestamp();
        if excluded.contains(&ts) || skipped.is_some_and(|skipped| skipped.contains(&ts)) {
            continue;
        }
        let end = length.map(|length| start + length);
        if overlaps(start, end, from, to) {
            out.push(Occurrence {
                event,
                key: format!("{}@{ts}", event.uid),
                start,
                end,
                all_day: false,
            });
        }
    }
}

fn expand_all_day<'a>(
    event: &'a IcalEvent,
    display_tz: Tz,
    skipped: Option<&HashSet<i64>>,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    out: &mut Vec<Occurrence<'a>>,
) {
    let EventTime::Date { date: base } = &event.start else {
        return;
    };
    let days = match &event.end {
        Some(end) => (end.date(display_tz) - *base).num_days().max(1),
        None => 1,
    };
    let mut dates = match &event.rrule {
        Some(rule) => {
            let after = from.with_timezone(&display_tz).date_naive() - Duration::days(days + 1);
            let before = to.with_timezone(&display_tz).date_naive() + Duration::days(1);
            expand_rrule_dates(rule, *base, after, before).unwrap_or_else(|err| {
                log::warn!("récurrence iCal ignorée ({}) : {err}", event.uid);
                vec![*base]
            })
        }
        None => vec![*base],
    };
    dates.extend(event.rdates.iter().map(|rdate| rdate.date(display_tz)));
    let excluded: HashSet<NaiveDate> = event
        .exdates
        .iter()
        .map(|exdate| exdate.date(display_tz))
        .collect();
    dates.sort();
    dates.dedup();
    for date in dates {
        let start = date_start_utc(display_tz, date);
        if excluded.contains(&date)
            || skipped.is_some_and(|skipped| skipped.contains(&start.timestamp()))
        {
            continue;
        }
        let end = date_start_utc(display_tz, date + Duration::days(days));
        if overlaps(start, Some(end), from, to) {
            out.push(Occurrence {
                event,
                key: format!("{}@{}", event.uid, start.timestamp()),
                start,
                end: Some(end),
                all_day: true,
            });
        }
    }
}

/// Instants d'une règle horaire entre `after` et `before`, calculés dans le fuseau `tz` de
/// l'événement (un cours à 8 h 30 reste à 8 h 30 après le changement d'heure).
fn expand_rrule_timed(
    rule: &str,
    start: DateTime<Utc>,
    tz: Tz,
    after: DateTime<Utc>,
    before: DateTime<Utc>,
) -> Result<Vec<DateTime<Utc>>, String> {
    let rrule_tz = RruleTz::Tz(tz);
    let rule = normalize_rrule(rule, |naive| local_to_utc(tz, naive));
    let rrule: RRule<Unvalidated> = rule.parse().map_err(|err| format!("{err}"))?;
    let set = rrule
        .build(start.with_timezone(&rrule_tz))
        .map_err(|err| format!("{err}"))?;
    let result = set
        .after(after.with_timezone(&rrule_tz))
        .before(before.with_timezone(&rrule_tz))
        .all(MAX_OCCURRENCES);
    Ok(result
        .dates
        .into_iter()
        .map(|date| date.with_timezone(&Utc))
        .collect())
}

/// Jours d'une règle sur la journée entre `after` et `before` (calcul en UTC à minuit).
fn expand_rrule_dates(
    rule: &str,
    start: NaiveDate,
    after: NaiveDate,
    before: NaiveDate,
) -> Result<Vec<NaiveDate>, String> {
    let rrule_tz = RruleTz::UTC;
    let at_midnight = |date: NaiveDate| {
        Utc.from_utc_datetime(&date.and_time(NaiveTime::MIN))
            .with_timezone(&rrule_tz)
    };
    let rule = normalize_rrule(rule, |naive| Utc.from_utc_datetime(&naive));
    let rrule: RRule<Unvalidated> = rule.parse().map_err(|err| format!("{err}"))?;
    let set = rrule
        .build(at_midnight(start))
        .map_err(|err| format!("{err}"))?;
    let result = set
        .after(at_midnight(after))
        .before(at_midnight(before))
        .all(MAX_OCCURRENCES);
    Ok(result
        .dates
        .into_iter()
        .map(|date| date.date_naive())
        .collect())
}

/// Retire le préfixe `RRULE:` et exprime `UNTIL` en UTC, comme l'exige la RFC 5545 quand le
/// début a un fuseau : beaucoup de flux donnent une date seule ou une heure locale.
fn normalize_rrule(rule: &str, local_to_utc: impl Fn(NaiveDateTime) -> DateTime<Utc>) -> String {
    let rule = rule.trim();
    let rule = if rule.len() >= 6 && rule[..6].eq_ignore_ascii_case("RRULE:") {
        &rule[6..]
    } else {
        rule
    };
    rule.split(';')
        .filter(|part| !part.trim().is_empty())
        .map(|part| match part.split_once('=') {
            Some((key, value)) if key.trim().eq_ignore_ascii_case("UNTIL") => {
                let value = value.trim();
                let naive = if value.ends_with(['Z', 'z']) {
                    None
                } else if value.len() == 8 {
                    NaiveDate::parse_from_str(value, "%Y%m%d")
                        .ok()
                        .and_then(|date| date.and_hms_opt(23, 59, 59))
                } else {
                    parse_naive(value)
                };
                match naive {
                    Some(naive) => {
                        format!("UNTIL={}", local_to_utc(naive).format("%Y%m%dT%H%M%SZ"))
                    }
                    None => format!("UNTIL={value}"),
                }
            }
            _ => part.trim().to_owned(),
        })
        .collect::<Vec<_>>()
        .join(";")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(raw: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(raw)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn window<'a>(calendar: &'a ParsedCalendar, from: &str, to: &str) -> Vec<Occurrence<'a>> {
        expand(calendar, utc(from), utc(to))
    }

    fn starts(occurrences: &[Occurrence<'_>]) -> Vec<String> {
        occurrences
            .iter()
            .map(|occ| occ.start.to_rfc3339())
            .collect()
    }

    #[test]
    fn parses_a_hyperplanning_style_feed_in_utc() {
        let calendar = parse_ics(include_str!("fixtures/hyperplanning.ics")).unwrap();
        assert_eq!(calendar.name.as_deref(), Some("B3 Informatique - Groupe 2"));
        assert_eq!(calendar.timezone, "Europe/Paris");
        assert_eq!(calendar.events.len(), 3);

        let occurrences = window(&calendar, "2026-09-07T00:00:00Z", "2026-09-08T00:00:00Z");
        assert_eq!(occurrences.len(), 2);
        let first = &occurrences[0];
        assert_eq!(first.event.summary, "Développement web - Cours");
        // Valeurs déséchappées et lignes repliées recollées.
        assert_eq!(
            first.event.location.as_deref(),
            Some("Salle 204, Bâtiment A")
        );
        assert_eq!(
            first.event.description.as_deref(),
            Some("Enseignant : M. Martin\nGroupe : B3 INFO G2 ; TD")
        );
        assert_eq!(first.start, utc("2026-09-07T07:00:00Z"));
        assert_eq!(first.end, Some(utc("2026-09-07T10:00:00Z")));
        assert!(!first.all_day);
        assert_eq!(first.key, "Cours-1@1788764400");

        // Un événement annulé n'apparaît pas.
        assert!(window(&calendar, "2026-09-08T00:00:00Z", "2026-09-09T00:00:00Z").is_empty());
    }

    #[test]
    fn resolves_timezones_tzid_windows_and_floating() {
        let calendar = parse_ics(include_str!("fixtures/timezones.ics")).unwrap();
        let occurrences = window(&calendar, "2026-01-01T00:00:00Z", "2027-01-01T00:00:00Z");
        let by_uid = |uid: &str| {
            occurrences
                .iter()
                .find(|occ| occ.event.uid == uid)
                .unwrap_or_else(|| panic!("{uid} absent"))
        };
        // Été : Paris = UTC+2.
        assert_eq!(by_uid("tz-iana").start, utc("2026-06-15T07:30:00Z"));
        assert_eq!(by_uid("tz-iana").end, Some(utc("2026-06-15T09:30:00Z")));
        // Hiver : Paris = UTC+1, TZID Windows.
        assert_eq!(by_uid("tz-windows").start, utc("2026-12-01T08:00:00Z"));
        // TZID entre guillemets et préfixé.
        assert_eq!(by_uid("tz-quoted").start, utc("2026-03-02T13:00:00Z"));
        assert_eq!(by_uid("tz-mozilla").start, utc("2026-03-03T13:00:00Z"));
        // Heure flottante : fuseau du calendrier (X-WR-TIMEZONE = Europe/Paris).
        assert_eq!(by_uid("tz-floating").start, utc("2026-07-01T16:00:00Z"));
        // Autre fuseau IANA, DURATION à la place de DTEND.
        assert_eq!(by_uid("tz-newyork").start, utc("2026-05-04T13:00:00Z"));
        assert_eq!(by_uid("tz-newyork").end, Some(utc("2026-05-04T14:30:00Z")));
        // TZID inconnu : fuseau du calendrier.
        assert_eq!(by_uid("tz-unknown").start, utc("2026-02-10T09:00:00Z"));
    }

    #[test]
    fn expands_weekly_rrule_in_local_time_across_dst() {
        let calendar = parse_ics(include_str!("fixtures/recurring.ics")).unwrap();
        let weekly: Vec<_> = window(&calendar, "2026-10-01T00:00:00Z", "2026-11-15T00:00:00Z")
            .into_iter()
            .filter(|occ| occ.event.uid == "weekly-algo")
            .collect();
        // Lundis à 9 h, heure de Paris : UTC+2 jusqu'au 25 octobre, UTC+1 ensuite.
        // 12/10 exclu (EXDATE), 19/10 remplacé par une exception déplacée au mardi 20/10,
        // 02/11 annulé par une exception STATUS:CANCELLED.
        assert_eq!(
            starts(&weekly),
            vec![
                "2026-10-05T07:00:00+00:00",
                "2026-10-20T12:00:00+00:00",
                "2026-10-26T08:00:00+00:00",
                "2026-11-09T08:00:00+00:00",
            ]
        );
        let moved = &weekly[1];
        assert_eq!(moved.event.location.as_deref(), Some("Amphi B"));
        // L'exception garde la clé de l'occurrence qu'elle remplace (lundi 19/10 9 h).
        assert_eq!(moved.key, "weekly-algo@1792393200");
        assert!(weekly
            .iter()
            .all(|occ| occ.end == Some(occ.start + Duration::hours(2))));
    }

    #[test]
    fn rrule_count_until_and_rdate() {
        let calendar = parse_ics(include_str!("fixtures/recurring.ics")).unwrap();
        let all = window(&calendar, "2026-01-01T00:00:00Z", "2027-12-31T00:00:00Z");
        let of = |uid: &str| -> Vec<String> {
            starts(
                &all.iter()
                    .filter(|occ| occ.event.uid == uid)
                    .cloned()
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            of("daily-count"),
            vec![
                "2026-09-01T12:00:00+00:00",
                "2026-09-02T12:00:00+00:00",
                "2026-09-03T12:00:00+00:00",
            ]
        );
        // UNTIL en heure locale (non conforme mais fréquent) : inclus jusqu'au 16/09.
        assert_eq!(
            of("until-local"),
            vec![
                "2026-09-02T15:00:00+00:00",
                "2026-09-09T15:00:00+00:00",
                "2026-09-16T15:00:00+00:00",
            ]
        );
        // Sans RRULE, un RDATE ajoute une occurrence.
        assert_eq!(
            of("rdate-only"),
            vec!["2026-09-10T08:00:00+00:00", "2026-09-24T08:00:00+00:00"]
        );
    }

    #[test]
    fn window_only_returns_overlapping_occurrences() {
        let calendar = parse_ics(include_str!("fixtures/recurring.ics")).unwrap();
        // Une occurrence commencée avant la fenêtre mais encore en cours est incluse.
        let ongoing = window(&calendar, "2026-10-05T08:00:00Z", "2026-10-05T08:30:00Z");
        assert_eq!(starts(&ongoing), vec!["2026-10-05T07:00:00+00:00"]);
        // Fin exclusive : rien ne commence à `to`.
        assert!(window(&calendar, "2026-10-05T06:00:00Z", "2026-10-05T07:00:00Z").is_empty());
    }

    #[test]
    fn all_day_events_single_multi_day_and_yearly() {
        let calendar = parse_ics(include_str!("fixtures/allday.ics")).unwrap();
        let all = window(&calendar, "2026-01-01T00:00:00Z", "2028-01-01T00:00:00Z");
        let find = |uid: &str| -> Vec<&Occurrence<'_>> {
            all.iter().filter(|occ| occ.event.uid == uid).collect()
        };

        let holiday = find("toussaint");
        assert_eq!(holiday.len(), 1);
        assert!(holiday[0].all_day);
        // Minuit, heure de Paris (UTC+1 en novembre).
        assert_eq!(holiday[0].start, utc("2026-10-31T23:00:00Z"));
        assert_eq!(holiday[0].end, Some(utc("2026-11-01T23:00:00Z")));

        let exams = find("partiels");
        assert_eq!(exams.len(), 1);
        assert_eq!(exams[0].start, utc("2027-01-10T23:00:00Z"));
        assert_eq!(exams[0].end, Some(utc("2027-01-15T23:00:00Z")));

        // Sans DTEND ni VALUE=DATE : une journée.
        let no_end = find("journee-integration");
        assert_eq!(no_end[0].end, Some(utc("2026-09-01T22:00:00Z")));

        // Récurrence annuelle sur la journée, minuit local en été (UTC+2).
        let birthday = find("anniversaire");
        assert_eq!(
            birthday
                .iter()
                .map(|occ| occ.start.to_rfc3339())
                .collect::<Vec<_>>(),
            vec!["2026-06-20T22:00:00+00:00", "2027-06-20T22:00:00+00:00"]
        );
    }

    #[test]
    fn rejects_documents_that_are_not_calendars() {
        assert!(parse_ics("<html><body>Erreur 404</body></html>").is_err());
        assert!(parse_ics("").is_err());
    }

    #[test]
    fn parses_durations_and_normalizes_until() {
        assert_eq!(parse_duration("PT1H30M"), Some(Duration::minutes(90)));
        assert_eq!(parse_duration("P1W2D"), Some(Duration::days(9)));
        assert_eq!(parse_duration("-PT15M"), Some(Duration::minutes(-15)));
        assert_eq!(parse_duration("P1DT12H"), Some(Duration::hours(36)));
        assert_eq!(parse_duration("1H"), None);
        assert_eq!(parse_duration("PT5"), None);

        let paris = |naive| local_to_utc(DEFAULT_TZ, naive);
        assert_eq!(
            normalize_rrule("RRULE:FREQ=WEEKLY;UNTIL=20261216T170000;BYDAY=WE", paris),
            "FREQ=WEEKLY;UNTIL=20261216T160000Z;BYDAY=WE"
        );
        assert_eq!(
            normalize_rrule("FREQ=DAILY;UNTIL=20260630", paris),
            "FREQ=DAILY;UNTIL=20260630T215959Z"
        );
        assert_eq!(
            normalize_rrule("FREQ=DAILY;UNTIL=20260630T120000Z", paris),
            "FREQ=DAILY;UNTIL=20260630T120000Z"
        );
    }

    #[test]
    fn parsed_calendar_roundtrips_through_json() {
        let calendar = parse_ics(include_str!("fixtures/recurring.ics")).unwrap();
        let json = serde_json::to_string(&calendar).unwrap();
        let back: ParsedCalendar = serde_json::from_str(&json).unwrap();
        assert_eq!(back, calendar);
    }
}
