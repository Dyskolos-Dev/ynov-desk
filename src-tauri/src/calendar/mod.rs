//! Calendrier unifié : événements Moodle, extranet et abonnements iCal (Hyperplanning…).
//!
//! Les modifications de cette fonctionnalité restent dans ce dossier. Les commandes
//! sont déjà déclarées dans `lib.rs` et leurs signatures côté TypeScript sont dans
//! `src/lib/api/index.ts` : garder les deux synchronisées.
//!
//! - [`ical`] lit les flux et calcule les occurrences (fuseaux, journées, récurrences) ;
//! - [`fetch`] télécharge un flux (`https://`, `webcal://`, fichier local) ;
//! - [`store`] garde abonnements et événements dans SQLite ;
//! - [`service`] relie le tout (ajout, synchronisation, fusion des sources) ;
//! - [`notify`] envoie un rappel avant les cours.
//!
//! Au démarrage, [`init`] lance la synchronisation (tout de suite puis toutes les
//! [`REFRESH_INTERVAL_MINUTES`] minutes) et la boucle des rappels.

pub mod commands;
pub mod fetch;
pub mod ical;
pub mod notify;
pub mod service;
pub mod store;
pub mod tz;

use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, OnceLock};
use std::time::Duration as StdDuration;

use chrono::{DateTime, Utc};
use tauri::{AppHandle, Manager};

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{CalendarEvent, SyncState, SyncStatus};

/// Espace de noms des migrations SQLite de cette fonctionnalité.
pub const NAMESPACE: &str = "calendar";

/// Migrations SQLite de la fonctionnalité, appliquées au démarrage dans l'ordre
/// (voir `crate::db`). Ajouter les nouvelles migrations à la fin, ne jamais modifier
/// une migration publiée.
pub const MIGRATIONS: &[&str] = store::MIGRATIONS;

/// Intervalle de synchronisation des calendriers en arrière-plan.
pub const REFRESH_INTERVAL_MINUTES: u64 = 30;

// ---------------------------------------------------------------------------
// Source Moodle
// ---------------------------------------------------------------------------

/// Future renvoyée par une source d'événements externe.
pub type EventsFuture = Pin<Box<dyn Future<Output = AppResult<Vec<CalendarEvent>>> + Send>>;

/// Fournisseur des échéances Moodle d'une fenêtre `[from, to)`.
pub type MoodleEventsProvider = fn(AppHandle, DateTime<Utc>, DateTime<Utc>) -> EventsFuture;

static MOODLE_EVENTS: OnceLock<MoodleEventsProvider> = OnceLock::new();

/// Branche la source Moodle du calendrier. À appeler une fois au démarrage, par exemple
/// depuis `moodle::init` :
///
/// ```ignore
/// crate::calendar::register_moodle_events(|app, from, to| {
///     Box::pin(async move { crate::moodle::upcoming_events(&app, from, to).await })
/// });
/// ```
///
/// TODO(orchestrateur) : brancher `crate::moodle::upcoming_events` ici quand le client Moodle
/// l'expose ; d'ici là, le calendrier n'affiche pas d'échéances Moodle.
pub fn register_moodle_events(provider: MoodleEventsProvider) {
    if MOODLE_EVENTS.set(provider).is_err() {
        log::warn!("source Moodle du calendrier déjà enregistrée : appel ignoré");
    }
}

async fn moodle_events(
    app: &AppHandle,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Vec<CalendarEvent> {
    let Some(provider) = MOODLE_EVENTS.get() else {
        return Vec::new();
    };
    match provider(app.clone(), from, to).await {
        Ok(events) => events,
        Err(AppError::NotAuthenticated(_)) => Vec::new(),
        Err(err) => {
            log::warn!("calendrier : échéances Moodle indisponibles : {err}");
            Vec::new()
        }
    }
}

// ---------------------------------------------------------------------------
// État, synchronisation
// ---------------------------------------------------------------------------

/// État partagé du calendrier.
#[derive(Default)]
pub struct CalendarState {
    /// Une seule synchronisation à la fois (démarrage, minuterie, bouton « Actualiser »).
    refresh_lock: tokio::sync::Mutex<()>,
    last_status: Mutex<SyncStatus>,
}

impl CalendarState {
    /// Résultat de la dernière synchronisation.
    pub fn last_status(&self) -> SyncStatus {
        self.last_status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

/// Événements de toutes les sources sur `[from, to)`, triés. Une source en échec n'empêche
/// pas d'afficher les autres (l'erreur est journalisée).
pub async fn list_events(
    app: &AppHandle,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<CalendarEvent>> {
    service::validate_window(from, to)?;
    let ical = service::ical_events(&app.state::<Db>(), from, to)?;
    let extranet = match crate::extranet::calendar_schedule(app, from, to).await {
        Ok(events) => events,
        Err(AppError::NotAuthenticated(_)) => Vec::new(),
        Err(err) => {
            log::warn!("calendrier : emploi du temps de l'extranet indisponible : {err}");
            Vec::new()
        }
    };
    let moodle = moodle_events(app, from, to).await;
    Ok(service::merge_events(ical, extranet, moodle))
}

/// Synchronise les abonnements iCal et l'emploi du temps de l'extranet (si connecté).
pub async fn refresh_all(app: &AppHandle) -> AppResult<SyncStatus> {
    let state = app.state::<CalendarState>();
    let _guard = state.refresh_lock.lock().await;
    let started_at = Utc::now();
    *state
        .last_status
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = SyncStatus {
        state: SyncState::Running,
        started_at: Some(started_at),
        ..SyncStatus::default()
    };

    let report = service::refresh_subscriptions(&app.state::<Db>()).await?;
    let mut total = report.total;
    let mut done = report.succeeded;
    let mut errors = report.errors;
    match crate::extranet::refresh_schedule(app).await {
        Ok(()) => {
            total += 1;
            done += 1;
        }
        Err(AppError::NotAuthenticated(_)) => {}
        Err(err) => {
            total += 1;
            errors.push(format!("Extranet : {err}"));
        }
    }

    let status = SyncStatus {
        state: if errors.is_empty() {
            SyncState::Success
        } else {
            SyncState::Error
        },
        started_at: Some(started_at),
        finished_at: Some(Utc::now()),
        items_total: total,
        items_done: done,
        message: Some(if errors.is_empty() {
            match total {
                0 => "Aucun calendrier à synchroniser.".to_owned(),
                1 => "1 calendrier à jour.".to_owned(),
                n => format!("{n} calendriers à jour."),
            }
        } else {
            errors.join("\n")
        }),
    };
    *state
        .last_status
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = status.clone();
    Ok(status)
}

/// Initialisation au démarrage, appelée par `lib.rs` une fois la base et les réglages chargés :
/// état partagé, synchronisation périodique et rappels.
pub fn init(app: &tauri::AppHandle) -> crate::error::AppResult<()> {
    app.manage(CalendarState::default());

    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            if let Err(err) = refresh_all(&handle).await {
                log::warn!("synchronisation des calendriers : {err}");
            }
            tokio::time::sleep(StdDuration::from_secs(REFRESH_INTERVAL_MINUTES * 60)).await;
        }
    });
    notify::spawn(app.clone());
    Ok(())
}
