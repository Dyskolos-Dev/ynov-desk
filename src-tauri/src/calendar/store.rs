//! Abonnements iCal et événements en cache dans SQLite (tables `calendar_*`).

use chrono::{DateTime, Utc};
use rusqlite::{params, OptionalExtension, Row};

use super::ical::ParsedCalendar;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::IcalSubscription;

/// Migrations de l'espace de noms `calendar` (voir `crate::db`).
pub const MIGRATIONS: &[&str] = &["
    CREATE TABLE calendar_subscriptions (
        id           TEXT PRIMARY KEY NOT NULL,
        name         TEXT NOT NULL,
        url          TEXT NOT NULL,
        color        TEXT NOT NULL,
        enabled      INTEGER NOT NULL DEFAULT 1,
        created_at   TEXT NOT NULL,
        last_sync_at TEXT,
        last_error   TEXT
    );
    CREATE TABLE calendar_ical_events (
        subscription_id TEXT PRIMARY KEY NOT NULL
            REFERENCES calendar_subscriptions(id) ON DELETE CASCADE,
        payload         TEXT NOT NULL,
        fetched_at      TEXT NOT NULL
    );
"];

const SELECT_SUBSCRIPTION: &str =
    "SELECT id, name, url, color, enabled, last_sync_at, last_error FROM calendar_subscriptions";

fn parse_ts(raw: Option<String>) -> Option<DateTime<Utc>> {
    raw.and_then(|raw| DateTime::parse_from_rfc3339(&raw).ok())
        .map(|dt| dt.with_timezone(&Utc))
}

fn subscription_from_row(row: &Row<'_>) -> rusqlite::Result<IcalSubscription> {
    Ok(IcalSubscription {
        id: row.get(0)?,
        name: row.get(1)?,
        url: row.get(2)?,
        color: row.get(3)?,
        enabled: row.get(4)?,
        last_sync_at: parse_ts(row.get(5)?),
        last_error: row.get(6)?,
    })
}

/// Abonnements, dans l'ordre d'ajout.
pub fn list(db: &Db) -> AppResult<Vec<IcalSubscription>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(&format!("{SELECT_SUBSCRIPTION} ORDER BY created_at, id"))?;
        let rows = stmt.query_map([], subscription_from_row)?;
        rows.collect()
    })
}

/// Abonnement `id`, s'il existe.
pub fn get(db: &Db, id: &str) -> AppResult<Option<IcalSubscription>> {
    db.with_conn(|conn| {
        conn.query_row(
            &format!("{SELECT_SUBSCRIPTION} WHERE id = ?1"),
            params![id],
            subscription_from_row,
        )
        .optional()
    })
}

/// `true` si un abonnement pointe déjà vers `url`.
pub fn url_exists(db: &Db, url: &str) -> AppResult<bool> {
    db.with_conn(|conn| {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM calendar_subscriptions WHERE url = ?1)",
            params![url],
            |row| row.get(0),
        )
    })
}

/// Enregistre un nouvel abonnement avec ses événements déjà lus.
pub fn insert(
    db: &Db,
    subscription: &IcalSubscription,
    calendar: &ParsedCalendar,
) -> AppResult<()> {
    let payload = serde_json::to_string(calendar)?;
    let now = Utc::now().to_rfc3339();
    db.with_transaction(|tx| {
        tx.execute(
            "INSERT INTO calendar_subscriptions
                 (id, name, url, color, enabled, created_at, last_sync_at, last_error)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                subscription.id,
                subscription.name,
                subscription.url,
                subscription.color,
                subscription.enabled,
                now,
                subscription.last_sync_at.map(|ts| ts.to_rfc3339()),
                subscription.last_error,
            ],
        )?;
        tx.execute(
            "INSERT INTO calendar_ical_events (subscription_id, payload, fetched_at)
             VALUES (?1, ?2, ?3)",
            params![subscription.id, payload, now],
        )?;
        Ok(())
    })
}

/// Supprime l'abonnement et ses événements. Renvoie `false` s'il n'existait pas.
pub fn delete(db: &Db, id: &str) -> AppResult<bool> {
    let deleted = db.with_conn(|conn| {
        conn.execute(
            "DELETE FROM calendar_subscriptions WHERE id = ?1",
            params![id],
        )
    })?;
    Ok(deleted > 0)
}

/// Enregistre le résultat d'une synchronisation réussie : nouveaux événements, erreur effacée.
pub fn save_sync_success(db: &Db, id: &str, calendar: &ParsedCalendar) -> AppResult<()> {
    let payload = serde_json::to_string(calendar)?;
    let now = Utc::now().to_rfc3339();
    db.with_transaction(|tx| {
        tx.execute(
            "UPDATE calendar_subscriptions SET last_sync_at = ?2, last_error = NULL WHERE id = ?1",
            params![id, now],
        )?;
        tx.execute(
            "INSERT INTO calendar_ical_events (subscription_id, payload, fetched_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(subscription_id) DO UPDATE SET
                 payload = excluded.payload, fetched_at = excluded.fetched_at",
            params![id, payload, now],
        )?;
        Ok(())
    })
}

/// Enregistre l'échec d'une synchronisation ; les événements déjà en cache sont conservés.
pub fn save_sync_error(db: &Db, id: &str, message: &str) -> AppResult<()> {
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE calendar_subscriptions SET last_error = ?2 WHERE id = ?1",
            params![id, message],
        )
    })?;
    Ok(())
}

/// Abonnements actifs avec leurs événements en cache.
pub fn enabled_calendars(db: &Db) -> AppResult<Vec<(IcalSubscription, ParsedCalendar)>> {
    let rows: Vec<(IcalSubscription, String)> = db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT s.id, s.name, s.url, s.color, s.enabled, s.last_sync_at, s.last_error, e.payload
             FROM calendar_subscriptions s
             JOIN calendar_ical_events e ON e.subscription_id = s.id
             WHERE s.enabled = 1
             ORDER BY s.created_at, s.id",
        )?;
        let rows = stmt.query_map([], |row| Ok((subscription_from_row(row)?, row.get(7)?)))?;
        rows.collect()
    })?;
    rows.into_iter()
        .map(|(subscription, payload)| {
            let calendar: ParsedCalendar = serde_json::from_str(&payload).map_err(|err| {
                AppError::Database(format!(
                    "cache du calendrier « {} » illisible : {err}",
                    subscription.name
                ))
            })?;
            Ok((subscription, calendar))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::ical::parse_ics;

    fn db() -> Db {
        let db = Db::open_in_memory().unwrap();
        db.migrate(crate::calendar::NAMESPACE, MIGRATIONS).unwrap();
        db
    }

    fn subscription(id: &str, url: &str) -> IcalSubscription {
        IcalSubscription {
            id: id.into(),
            name: format!("Calendrier {id}"),
            url: url.into(),
            color: "#6366f1".into(),
            enabled: true,
            last_sync_at: Some(Utc::now()),
            last_error: None,
        }
    }

    #[test]
    fn insert_list_sync_and_delete() {
        let db = db();
        let calendar = parse_ics(include_str!("fixtures/hyperplanning.ics")).unwrap();
        insert(
            &db,
            &subscription("a", "https://exemple.fr/a.ics"),
            &calendar,
        )
        .unwrap();
        insert(
            &db,
            &subscription("b", "https://exemple.fr/b.ics"),
            &calendar,
        )
        .unwrap();

        assert!(url_exists(&db, "https://exemple.fr/a.ics").unwrap());
        assert!(!url_exists(&db, "https://exemple.fr/c.ics").unwrap());
        let listed = list(&db).unwrap();
        assert_eq!(
            listed.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );

        save_sync_error(&db, "a", "Erreur réseau").unwrap();
        let a = get(&db, "a").unwrap().unwrap();
        assert_eq!(a.last_error.as_deref(), Some("Erreur réseau"));
        // Les événements en cache restent disponibles malgré l'erreur.
        assert_eq!(enabled_calendars(&db).unwrap().len(), 2);

        save_sync_success(&db, "a", &calendar).unwrap();
        assert_eq!(get(&db, "a").unwrap().unwrap().last_error, None);

        assert!(delete(&db, "a").unwrap());
        assert!(!delete(&db, "a").unwrap());
        let remaining = enabled_calendars(&db).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].0.id, "b");
        assert_eq!(remaining[0].1, calendar);
        // Les événements de l'abonnement supprimé partent avec lui (ON DELETE CASCADE).
        let orphans: i64 = db
            .with_conn(|conn| {
                conn.query_row(
                    "SELECT COUNT(*) FROM calendar_ical_events WHERE subscription_id = 'a'",
                    [],
                    |row| row.get(0),
                )
            })
            .unwrap();
        assert_eq!(orphans, 0);
    }
}
