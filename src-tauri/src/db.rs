//! Base SQLite locale (`ynov-desk.sqlite3` dans le dossier de données de l'application).
//!
//! - Les migrations sont versionnées **par espace de noms** dans la table `_migrations` :
//!   le cœur utilise `core`, chaque fonctionnalité (`auth`, `moodle`, `extranet`,
//!   `calendar`) déclare ses propres tables dans la constante `MIGRATIONS` de son
//!   `mod.rs`, appliquée au démarrage par `lib.rs`. On n'édite jamais une migration déjà
//!   publiée : on en ajoute une nouvelle à la fin de la liste.
//! - `kv` : petites valeurs JSON (réglages, état d'une fonctionnalité…).
//! - `cache` : réponses distantes mises en cache, avec date de récupération et expiration,
//!   pour l'affichage hors ligne.
//!
//! Le gestionnaire [`Db`] est enregistré dans l'état Tauri : `State<'_, Db>` dans une commande,
//! ou `app.state::<Db>()`.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use chrono::{DateTime, Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{AppError, AppResult};

/// Nom du fichier de base dans le dossier de données de l'application.
pub const DB_FILE_NAME: &str = "ynov-desk.sqlite3";

/// Migrations du cœur de l'application (espace de noms `core`).
pub const CORE_MIGRATIONS: &[&str] = &["
    CREATE TABLE kv (
        key        TEXT PRIMARY KEY NOT NULL,
        value      TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );
    CREATE TABLE cache (
        key        TEXT PRIMARY KEY NOT NULL,
        value      TEXT NOT NULL,
        fetched_at TEXT NOT NULL,
        expires_at TEXT
    );
"];

/// Valeur lue dans le cache, avec ses métadonnées.
#[derive(Debug, Clone, PartialEq)]
pub struct Cached<T> {
    pub value: T,
    pub fetched_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}

impl<T> Cached<T> {
    /// `true` si la valeur n'a pas d'expiration ou n'a pas encore expiré à `now`.
    pub fn is_fresh(&self, now: DateTime<Utc>) -> bool {
        self.expires_at.is_none_or(|expires_at| now < expires_at)
    }
}

/// Connexion SQLite partagée.
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// Ouvre (ou crée) la base à `path` et applique les migrations du cœur.
    pub fn open(path: &Path) -> AppResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL;")?;
        Self::init(conn)
    }

    /// Base en mémoire, pour les tests.
    pub fn open_in_memory() -> AppResult<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> AppResult<Self> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             CREATE TABLE IF NOT EXISTS _migrations (
                 namespace  TEXT NOT NULL,
                 version    INTEGER NOT NULL,
                 applied_at TEXT NOT NULL,
                 PRIMARY KEY (namespace, version)
             );",
        )?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate("core", CORE_MIGRATIONS)?;
        Ok(db)
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        // Une requête qui a paniqué ne laisse pas la connexion dans un état incohérent
        // (chaque migration est transactionnelle) : on récupère le verrou empoisonné.
        self.conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Exécute `f` avec la connexion. À utiliser pour les requêtes propres à une fonctionnalité.
    /// Ne pas garder la connexion au-delà d'un `.await`.
    pub fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> AppResult<T> {
        let conn = self.lock();
        Ok(f(&conn)?)
    }

    /// Exécute `f` dans une transaction, validée si `f` réussit, annulée sinon.
    pub fn with_transaction<T>(
        &self,
        f: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<T>,
    ) -> AppResult<T> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let result = f(&tx)?;
        tx.commit()?;
        Ok(result)
    }

    /// Applique, dans l'ordre, les migrations de `namespace` pas encore appliquées.
    /// La migration d'index `i` porte la version `i + 1`. Renvoie le nombre de migrations appliquées.
    pub fn migrate(&self, namespace: &str, migrations: &[&str]) -> AppResult<usize> {
        let mut conn = self.lock();
        let current: i64 = conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM _migrations WHERE namespace = ?1",
            params![namespace],
            |row| row.get(0),
        )?;
        let mut applied = 0;
        for (index, sql) in migrations.iter().enumerate() {
            let version = i64::try_from(index + 1)
                .map_err(|_| AppError::Internal("trop de migrations".into()))?;
            if version <= current {
                continue;
            }
            let tx = conn.transaction()?;
            tx.execute_batch(sql).map_err(|err| {
                AppError::Database(format!("migration {namespace} v{version} : {err}"))
            })?;
            tx.execute(
                "INSERT INTO _migrations (namespace, version, applied_at) VALUES (?1, ?2, ?3)",
                params![namespace, version, Utc::now().to_rfc3339()],
            )?;
            tx.commit()?;
            applied += 1;
        }
        Ok(applied)
    }

    /// Version de schéma actuellement appliquée pour `namespace` (0 si aucune).
    pub fn schema_version(&self, namespace: &str) -> AppResult<i64> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT COALESCE(MAX(version), 0) FROM _migrations WHERE namespace = ?1",
                params![namespace],
                |row| row.get(0),
            )
        })
    }

    // --- Clé / valeur -------------------------------------------------------

    /// Lit la valeur JSON associée à `key`.
    pub fn kv_get<T: DeserializeOwned>(&self, key: &str) -> AppResult<Option<T>> {
        let raw: Option<String> = self.with_conn(|conn| {
            conn.query_row("SELECT value FROM kv WHERE key = ?1", params![key], |row| {
                row.get(0)
            })
            .optional()
        })?;
        raw.map(|raw| serde_json::from_str(&raw).map_err(AppError::from))
            .transpose()
    }

    /// Enregistre `value` (sérialisée en JSON) sous `key`, en remplaçant l'ancienne valeur.
    pub fn kv_set<T: Serialize + ?Sized>(&self, key: &str, value: &T) -> AppResult<()> {
        let raw = serde_json::to_string(value)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO kv (key, value, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                params![key, raw, Utc::now().to_rfc3339()],
            )
        })?;
        Ok(())
    }

    /// Supprime `key`. Renvoie `true` si une valeur existait.
    pub fn kv_delete(&self, key: &str) -> AppResult<bool> {
        let deleted =
            self.with_conn(|conn| conn.execute("DELETE FROM kv WHERE key = ?1", params![key]))?;
        Ok(deleted > 0)
    }

    // --- Cache --------------------------------------------------------------

    /// Lit une entrée du cache, même expirée (voir [`Cached::is_fresh`]) : utile hors ligne.
    pub fn cache_get<T: DeserializeOwned>(&self, key: &str) -> AppResult<Option<Cached<T>>> {
        let row: Option<(String, String, Option<String>)> = self.with_conn(|conn| {
            conn.query_row(
                "SELECT value, fetched_at, expires_at FROM cache WHERE key = ?1",
                params![key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
        })?;
        let Some((value, fetched_at, expires_at)) = row else {
            return Ok(None);
        };
        Ok(Some(Cached {
            value: serde_json::from_str(&value)?,
            fetched_at: parse_timestamp(&fetched_at)?,
            expires_at: expires_at.as_deref().map(parse_timestamp).transpose()?,
        }))
    }

    /// Met `value` en cache sous `key`. `ttl = None` : n'expire jamais.
    pub fn cache_put<T: Serialize + ?Sized>(
        &self,
        key: &str,
        value: &T,
        ttl: Option<Duration>,
    ) -> AppResult<()> {
        let raw = serde_json::to_string(value)?;
        let now = Utc::now();
        let expires_at = ttl.map(|ttl| (now + ttl).to_rfc3339());
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO cache (key, value, fetched_at, expires_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value,
                     fetched_at = excluded.fetched_at, expires_at = excluded.expires_at",
                params![key, raw, now.to_rfc3339(), expires_at],
            )
        })?;
        Ok(())
    }

    /// Supprime l'entrée `key` du cache.
    pub fn cache_invalidate(&self, key: &str) -> AppResult<()> {
        self.with_conn(|conn| conn.execute("DELETE FROM cache WHERE key = ?1", params![key]))?;
        Ok(())
    }

    /// Supprime toutes les entrées dont la clé commence par `prefix` (ex. `moodle:`).
    /// Renvoie le nombre d'entrées supprimées.
    pub fn cache_invalidate_prefix(&self, prefix: &str) -> AppResult<usize> {
        self.with_conn(|conn| {
            conn.execute(
                "DELETE FROM cache WHERE substr(key, 1, length(?1)) = ?1",
                params![prefix],
            )
        })
    }
}

fn parse_timestamp(raw: &str) -> AppResult<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(raw)?.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_migrations_are_applied_once() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.schema_version("core").unwrap(), 1);
        assert_eq!(db.migrate("core", CORE_MIGRATIONS).unwrap(), 0);
    }

    #[test]
    fn feature_migrations_are_namespaced_and_incremental() {
        let db = Db::open_in_memory().unwrap();
        let v1: &[&str] = &["CREATE TABLE demo (id INTEGER PRIMARY KEY);"];
        let v2: &[&str] = &[
            "CREATE TABLE demo (id INTEGER PRIMARY KEY);",
            "ALTER TABLE demo ADD COLUMN name TEXT;",
        ];
        assert_eq!(db.migrate("demo", v1).unwrap(), 1);
        assert_eq!(db.migrate("demo", v2).unwrap(), 1);
        assert_eq!(db.schema_version("demo").unwrap(), 2);
        assert_eq!(db.schema_version("core").unwrap(), 1);
        db.with_conn(|conn| conn.execute("INSERT INTO demo (name) VALUES ('ok')", []))
            .unwrap();
    }

    #[test]
    fn failed_migration_is_rolled_back() {
        let db = Db::open_in_memory().unwrap();
        let broken: &[&str] = &["CREATE TABLE half (id INTEGER); NOT VALID SQL;"];
        let err = db.migrate("broken", broken).unwrap_err();
        assert_eq!(err.kind(), "database");
        assert_eq!(db.schema_version("broken").unwrap(), 0);
        let exists: i64 = db
            .with_conn(|conn| {
                conn.query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE name = 'half'",
                    [],
                    |row| row.get(0),
                )
            })
            .unwrap();
        assert_eq!(exists, 0);
    }

    #[test]
    fn kv_roundtrip() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.kv_get::<Vec<u32>>("missing").unwrap(), None);
        db.kv_set("numbers", &vec![1, 2, 3]).unwrap();
        db.kv_set("numbers", &vec![4]).unwrap();
        assert_eq!(db.kv_get::<Vec<u32>>("numbers").unwrap(), Some(vec![4]));
        assert!(db.kv_delete("numbers").unwrap());
        assert!(!db.kv_delete("numbers").unwrap());
        assert_eq!(db.kv_get::<Vec<u32>>("numbers").unwrap(), None);
    }

    #[test]
    fn cache_keeps_stale_values_and_invalidates_by_prefix() {
        let db = Db::open_in_memory().unwrap();
        db.cache_put("moodle:courses", &["a", "b"], Some(Duration::minutes(10)))
            .unwrap();
        db.cache_put("moodle:grades", &1, Some(Duration::seconds(-1)))
            .unwrap();
        db.cache_put("calendar:events", &2, None).unwrap();

        let courses = db
            .cache_get::<Vec<String>>("moodle:courses")
            .unwrap()
            .unwrap();
        assert_eq!(courses.value, vec!["a", "b"]);
        assert!(courses.is_fresh(Utc::now()));

        let grades = db.cache_get::<u32>("moodle:grades").unwrap().unwrap();
        assert!(!grades.is_fresh(Utc::now()));

        let events = db.cache_get::<u32>("calendar:events").unwrap().unwrap();
        assert!(events.is_fresh(Utc::now() + Duration::days(3650)));

        assert_eq!(db.cache_invalidate_prefix("moodle:").unwrap(), 2);
        assert!(db.cache_get::<u32>("moodle:grades").unwrap().is_none());
        db.cache_invalidate("calendar:events").unwrap();
        assert!(db.cache_get::<u32>("calendar:events").unwrap().is_none());
    }

    #[test]
    fn open_creates_the_file_and_parent_directory() {
        let dir = std::env::temp_dir().join(format!(
            "ynov-desk-test-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let path = dir.join("nested").join(DB_FILE_NAME);
        {
            let db = Db::open(&path).unwrap();
            db.kv_set("hello", "world").unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(
            db.kv_get::<String>("hello").unwrap().as_deref(),
            Some("world")
        );
        drop(db);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
