//! Moodle : cours, contenus, fichiers, devoirs, notifications et notes
//! (API Web services de Moodle, `/webservice/rest/server.php`).
//!
//! Les modifications de cette fonctionnalité restent dans ce dossier. Les commandes
//! sont déjà déclarées dans `lib.rs` et leurs signatures côté TypeScript sont dans
//! `src/lib/api/index.ts` : garder les deux synchronisées.

pub mod api;
pub mod client;
pub mod commands;
pub mod files;
pub mod mapping;
mod poll;
pub mod service;

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Duration;

use chrono::{DateTime, Utc};
use tauri::{AppHandle, Manager};

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{CalendarEvent, Session};

/// Espace de noms des migrations SQLite de cette fonctionnalité.
pub const NAMESPACE: &str = "moodle";

/// Migrations SQLite de la fonctionnalité, appliquées au démarrage dans l'ordre
/// (voir `crate::db`). Ajouter les nouvelles migrations à la fin, ne jamais modifier
/// une migration publiée.
pub const MIGRATIONS: &[&str] = &["
    CREATE TABLE moodle_downloads (
        file_key      TEXT PRIMARY KEY NOT NULL,
        course_id     INTEGER NOT NULL,
        local_path    TEXT NOT NULL,
        time_modified INTEGER,
        file_size     INTEGER NOT NULL,
        downloaded_at TEXT NOT NULL
    );
    CREATE INDEX moodle_downloads_course ON moodle_downloads (course_id);
    CREATE INDEX moodle_downloads_path ON moodle_downloads (local_path);
    CREATE TABLE moodle_events (
        id       INTEGER PRIMARY KEY NOT NULL,
        timesort INTEGER NOT NULL,
        event    TEXT NOT NULL
    );
    CREATE INDEX moodle_events_timesort ON moodle_events (timesort);
"];

/// Préfixe des clés du cache SQLite de Moodle.
pub const CACHE_PREFIX: &str = "moodle:";
/// Compte (`site|utilisateur`) auquel appartiennent les données en cache.
const ACCOUNT_KV_KEY: &str = "moodle.account";
/// État de la tâche de fond (dernières notifications vues).
pub const POLL_STATE_KV_KEY: &str = "moodle.poll";

/// État partagé : clients HTTP réutilisés entre les appels, synchronisations en cours.
pub struct MoodleState {
    http: reqwest::Client,
    downloads: reqwest::Client,
    syncing: Mutex<HashSet<i64>>,
}

impl MoodleState {
    fn new() -> AppResult<Self> {
        Ok(Self {
            http: crate::http::client_builder().build()?,
            // Pas de délai global pour les gros fichiers, seulement entre deux lectures.
            downloads: crate::http::client_builder()
                .timeout(Duration::from_secs(4 * 60 * 60))
                .read_timeout(Duration::from_secs(60))
                .build()?,
            syncing: Mutex::default(),
        })
    }
}

/// Initialisation au démarrage, appelée par `lib.rs` une fois la base et les réglages chargés :
/// enregistrer un état (`app.manage(...)`), lancer une tâche de fond, etc.
pub fn init(app: &tauri::AppHandle) -> crate::error::AppResult<()> {
    app.manage(MoodleState::new()?);
    crate::calendar::register_moodle_events(calendar_events);
    poll::spawn(app.clone());
    Ok(())
}

/// Empêche deux synchronisations simultanées du même cours ; libéré à la destruction.
pub struct SyncGuard {
    app: AppHandle,
    course_id: i64,
}

impl SyncGuard {
    pub fn acquire(app: &AppHandle, course_id: i64) -> AppResult<Self> {
        if let Some(state) = app.try_state::<MoodleState>() {
            let mut syncing = state
                .syncing
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if !syncing.insert(course_id) {
                return Err(AppError::InvalidInput(
                    "La synchronisation de ce cours est déjà en cours.".into(),
                ));
            }
        }
        Ok(Self {
            app: app.clone(),
            course_id,
        })
    }
}

impl Drop for SyncGuard {
    fn drop(&mut self) {
        if let Some(state) = self.app.try_state::<MoodleState>() {
            state
                .syncing
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .remove(&self.course_id);
        }
    }
}

fn calendar_events(
    app: AppHandle,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> crate::calendar::EventsFuture {
    Box::pin(async move { upcoming_events(&app, from, to).await })
}

/// Client HTTP des appels au service Web.
pub fn http_client(app: &AppHandle) -> AppResult<reqwest::Client> {
    match app.try_state::<MoodleState>() {
        Some(state) => Ok(state.http.clone()),
        None => Ok(crate::http::client_builder().build()?),
    }
}

/// Client HTTP des téléchargements de fichiers (sans délai global).
pub fn download_client(app: &AppHandle) -> AppResult<reqwest::Client> {
    match app.try_state::<MoodleState>() {
        Some(state) => Ok(state.downloads.clone()),
        None => Ok(crate::http::client_builder().build()?),
    }
}

/// Échéances Moodle entre `from` et `to`, pour le calendrier. `notAuthenticated` si
/// l'utilisateur n'est pas connecté ; hors ligne, les dernières échéances enregistrées.
pub async fn upcoming_events(
    app: &AppHandle,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<CalendarEvent>> {
    service::upcoming_events(app, from, to).await
}

/// Après une connexion : si le compte a changé, oublie les données de l'ancien.
pub fn on_login(app: &AppHandle, session: &Session) {
    let account = format!(
        "{}|{}",
        session.site_url,
        session.user_id.as_deref().unwrap_or_default()
    );
    let db = app.state::<Db>();
    let previous = db.kv_get::<String>(ACCOUNT_KV_KEY).ok().flatten();
    if previous.as_deref() != Some(account.as_str()) {
        if let Err(err) = forget_data(&db) {
            log::warn!("données Moodle de l'ancien compte non effacées : {err}");
        }
    }
    if let Err(err) = db.kv_set(ACCOUNT_KV_KEY, &account) {
        log::warn!("compte Moodle non enregistré : {err}");
    }
}

/// À la déconnexion : oublie le cache, les échéances et l'état de la tâche de fond.
/// Les fichiers téléchargés restent sur le disque.
pub fn forget_account_data(app: &AppHandle) -> AppResult<()> {
    let db = app.state::<Db>();
    forget_data(&db)?;
    db.kv_delete(ACCOUNT_KV_KEY)?;
    Ok(())
}

fn forget_data(db: &Db) -> AppResult<()> {
    db.cache_invalidate_prefix(CACHE_PREFIX)?;
    db.with_conn(|conn| conn.execute("DELETE FROM moodle_events", []))?;
    db.kv_delete(POLL_STATE_KV_KEY)?;
    Ok(())
}
