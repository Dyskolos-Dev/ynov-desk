//! Commandes du calendrier unifié (à implémenter).

use chrono::{DateTime, Utc};

use crate::error::{AppError, AppResult};
use crate::models::{CalendarEvent, IcalSubscription, SyncStatus};

/// Événements de toutes les sources entre `from` et `to`, triés par date de début.
#[tauri::command]
pub async fn list_events(from: DateTime<Utc>, to: DateTime<Utc>) -> AppResult<Vec<CalendarEvent>> {
    let _ = (from, to);
    Err(AppError::NotImplemented)
}

/// Ajoute un abonnement iCal (`url` en `https://` ou `webcal://`).
#[tauri::command]
pub async fn add_ical_subscription(
    name: String,
    url: String,
    color: String,
) -> AppResult<IcalSubscription> {
    let _ = (name, url, color);
    Err(AppError::NotImplemented)
}

/// Supprime un abonnement iCal et ses événements.
#[tauri::command]
pub async fn remove_ical_subscription(id: String) -> AppResult<()> {
    let _ = id;
    Err(AppError::NotImplemented)
}

/// Abonnements iCal enregistrés.
#[tauri::command]
pub async fn list_ical_subscriptions() -> AppResult<Vec<IcalSubscription>> {
    Err(AppError::NotImplemented)
}

/// Recharge toutes les sources du calendrier.
#[tauri::command]
pub async fn refresh_calendars() -> AppResult<SyncStatus> {
    Err(AppError::NotImplemented)
}
