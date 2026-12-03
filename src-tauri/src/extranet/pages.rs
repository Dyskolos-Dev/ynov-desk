//! Pages de l'extranet : adresses supposées, téléchargement et analyse.
//!
//! Les chemins ci-dessous sont des **hypothèses** (les pages réelles ne sont pas connues) :
//! voir `README.md`. Ils sont relatifs à l'URL de l'extranet définie dans les réglages.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use super::client::ExtranetClient;
use super::error::changed;
use super::parse::{absences, grades, profile, schedule};
use crate::error::AppResult;
use crate::models::{Absence, CalendarEvent, ExtranetProfile, Grade};

/// Page de l'extranet : nom (pour les messages d'erreur) et chemin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSpec {
    pub name: &'static str,
    pub path: &'static str,
}

/// Fiche de l'étudiant.
pub const PROFILE: PageSpec = PageSpec {
    name: "profil",
    path: "/profil",
};
/// Notes.
pub const GRADES: PageSpec = PageSpec {
    name: "notes",
    path: "/notes",
};
/// Absences et retards.
pub const ABSENCES: PageSpec = PageSpec {
    name: "absences",
    path: "/absences",
};
/// Emploi du temps, interrogé avec `?start=AAAA-MM-JJ&end=AAAA-MM-JJ` (fin exclue).
pub const SCHEDULE: PageSpec = PageSpec {
    name: "emploi du temps",
    path: "/planning",
};

/// Profil de l'étudiant.
pub async fn fetch_profile(client: &ExtranetClient) -> AppResult<ExtranetProfile> {
    let page = client.get(PROFILE.path).await?;
    profile::parse_profile(&page.body, &page.url).map_err(|err| changed(PROFILE.name, &err))
}

/// Notes publiées.
pub async fn fetch_grades(client: &ExtranetClient) -> AppResult<Vec<Grade>> {
    let page = client.get(GRADES.path).await?;
    grades::parse_grades(&page.body).map_err(|err| changed(GRADES.name, &err))
}

/// Absences et retards.
pub async fn fetch_absences(client: &ExtranetClient) -> AppResult<Vec<Absence>> {
    let page = client.get(ABSENCES.path).await?;
    absences::parse_absences(&page.body).map_err(|err| changed(ABSENCES.name, &err))
}

/// Cours qui chevauchent `[from, to)`.
pub async fn fetch_schedule(
    client: &ExtranetClient,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<CalendarEvent>> {
    let (start, end) = schedule::window_query(from, to);
    let page = client
        .get(&format!("{}?start={start}&end={end}", SCHEDULE.path))
        .await?;
    let events =
        schedule::parse_schedule(&page.body).map_err(|err| changed(SCHEDULE.name, &err))?;
    Ok(events
        .into_iter()
        .filter(|event| overlaps(event, from, to))
        .collect())
}

/// `true` si l'événement chevauche `[from, to)`.
pub fn overlaps(event: &CalendarEvent, from: DateTime<Utc>, to: DateTime<Utc>) -> bool {
    let end = event.end.unwrap_or(event.start).max(event.start);
    event.start < to && (end > from || event.start >= from)
}

/// Période déjà téléchargée de l'emploi du temps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoveredRange {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub fetched_at: DateTime<Utc>,
}

/// Emploi du temps en cache : sert hors ligne, aux rappels (sans réseau) et à éviter de
/// réinterroger l'extranet à chaque affichage du calendrier.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleCache {
    pub ranges: Vec<CoveredRange>,
    pub events: Vec<CalendarEvent>,
}

impl ScheduleCache {
    /// Les périodes téléchargées depuis plus longtemps sont oubliées.
    const RANGE_RETENTION_HOURS: i64 = 24;
    /// Les cours plus anciens sont retirés du cache.
    const EVENT_RETENTION_DAYS: i64 = 180;

    /// `true` si `[from, to)` a été téléchargé il y a moins de `max_age`.
    pub fn covers(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
        now: DateTime<Utc>,
        max_age: Duration,
    ) -> bool {
        self.ranges
            .iter()
            .any(|range| range.from <= from && range.to >= to && range.fetched_at > now - max_age)
    }

    /// Cours en cache qui chevauchent `[from, to)`.
    pub fn events_in(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<CalendarEvent> {
        self.events
            .iter()
            .filter(|event| overlaps(event, from, to))
            .cloned()
            .collect()
    }

    /// Remplace les cours de `[from, to)` par `events`.
    pub fn store(
        &mut self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
        events: Vec<CalendarEvent>,
        now: DateTime<Utc>,
    ) {
        self.events.retain(|event| !overlaps(event, from, to));
        self.events.extend(events);
        let oldest = now - Duration::days(Self::EVENT_RETENTION_DAYS);
        self.events
            .retain(|event| event.end.unwrap_or(event.start) >= oldest);
        self.events.sort_by_key(|event| event.start);
        self.ranges
            .retain(|range| range.fetched_at > now - Duration::hours(Self::RANGE_RETENTION_HOURS));
        self.ranges.push(CoveredRange {
            from,
            to,
            fetched_at: now,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::EventSource;

    fn utc(raw: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(raw)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn course(id: &str, start: &str, hours: i64) -> CalendarEvent {
        let start = utc(start);
        CalendarEvent {
            id: id.into(),
            source: EventSource::Extranet,
            subscription_id: None,
            title: id.into(),
            description: None,
            location: None,
            start,
            end: Some(start + Duration::hours(hours)),
            all_day: false,
            color: None,
            url: None,
            course_id: None,
        }
    }

    #[test]
    fn page_paths_are_relative_to_the_base_url() {
        let base = url::Url::parse("https://extranet.exemple.fr").unwrap();
        for spec in [PROFILE, GRADES, ABSENCES, SCHEDULE] {
            assert!(spec.path.starts_with('/'));
            assert_eq!(base.join(spec.path).unwrap().host_str(), base.host_str());
        }
    }

    #[test]
    fn schedule_cache_replaces_windows_and_expires_ranges() {
        let now = utc("2026-09-07T06:00:00Z");
        let week = (utc("2026-09-07T00:00:00Z"), utc("2026-09-14T00:00:00Z"));
        let mut cache = ScheduleCache::default();
        assert!(!cache.covers(week.0, week.1, now, Duration::minutes(30)));

        cache.store(
            week.0,
            week.1,
            vec![
                course("a", "2026-09-07T07:00:00Z", 3),
                course("b", "2026-09-08T07:00:00Z", 2),
            ],
            now,
        );
        assert!(cache.covers(week.0, week.1, now, Duration::minutes(30)));
        assert!(cache.covers(
            utc("2026-09-08T00:00:00Z"),
            utc("2026-09-09T00:00:00Z"),
            now,
            Duration::minutes(30)
        ));
        assert!(!cache.covers(
            week.0,
            week.1,
            now + Duration::hours(1),
            Duration::minutes(30)
        ));
        assert!(!cache.covers(
            week.0,
            utc("2026-09-20T00:00:00Z"),
            now,
            Duration::minutes(30)
        ));

        // Nouveau téléchargement du lundi : « a » a été annulé, « c » ajouté.
        let monday = (utc("2026-09-07T00:00:00Z"), utc("2026-09-08T00:00:00Z"));
        cache.store(
            monday.0,
            monday.1,
            vec![course("c", "2026-09-07T12:00:00Z", 1)],
            now,
        );
        let ids: Vec<_> = cache
            .events_in(week.0, week.1)
            .into_iter()
            .map(|e| e.id)
            .collect();
        assert_eq!(ids, ["c", "b"]);
        assert_eq!(cache.events_in(monday.0, monday.1).len(), 1);

        // Un jour plus tard, les anciennes périodes sont oubliées (les cours restent).
        let later = now + Duration::hours(25);
        cache.store(monday.0, monday.1, Vec::new(), later);
        assert_eq!(cache.ranges.len(), 1);
        assert_eq!(cache.events.len(), 1);
    }
}
