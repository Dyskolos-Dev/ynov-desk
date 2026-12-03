//! Commandes du calendrier unifié.
//!
//! `AppHandle` / `State` sont injectés par Tauri : les paramètres vus par le frontend sont
//! inchangés (voir `src/lib/api/index.ts`).

use chrono::{DateTime, Utc};
use tauri::{AppHandle, State};

use super::service;
use crate::db::Db;
use crate::error::AppResult;
use crate::models::{CalendarEvent, IcalSubscription, SyncStatus};

/// Événements de toutes les sources entre `from` et `to`, triés par date de début.
#[tauri::command]
pub async fn list_events(
    app: AppHandle,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<CalendarEvent>> {
    super::list_events(&app, from, to).await
}

/// Ajoute un abonnement iCal (`url` en `https://` ou `webcal://`).
#[tauri::command]
pub async fn add_ical_subscription(
    db: State<'_, Db>,
    name: String,
    url: String,
    color: String,
) -> AppResult<IcalSubscription> {
    service::add_subscription(&db, &name, &url, &color).await
}

/// Supprime un abonnement iCal et ses événements.
#[tauri::command]
pub async fn remove_ical_subscription(db: State<'_, Db>, id: String) -> AppResult<()> {
    service::remove_subscription(&db, &id)
}

/// Abonnements iCal enregistrés.
#[tauri::command]
pub async fn list_ical_subscriptions(db: State<'_, Db>) -> AppResult<Vec<IcalSubscription>> {
    super::store::list(&db)
}

/// Recharge toutes les sources du calendrier.
#[tauri::command]
pub async fn refresh_calendars(app: AppHandle) -> AppResult<SyncStatus> {
    super::refresh_all(&app).await
}
