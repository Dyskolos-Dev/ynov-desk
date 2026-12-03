//! Commandes de l'extranet YNOV (à implémenter).

use chrono::{DateTime, Utc};

use crate::error::{AppError, AppResult};
use crate::models::{Absence, CalendarEvent, ExtranetProfile, Grade};

/// Profil de l'étudiant.
#[tauri::command]
pub async fn extranet_profile() -> AppResult<ExtranetProfile> {
    Err(AppError::NotImplemented)
}

/// Notes publiées sur l'extranet.
#[tauri::command]
pub async fn extranet_grades() -> AppResult<Vec<Grade>> {
    Err(AppError::NotImplemented)
}

/// Absences et retards.
#[tauri::command]
pub async fn extranet_absences() -> AppResult<Vec<Absence>> {
    Err(AppError::NotImplemented)
}

/// Emploi du temps de l'extranet entre `from` et `to`.
#[tauri::command]
pub async fn extranet_schedule(
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<CalendarEvent>> {
    let _ = (from, to);
    Err(AppError::NotImplemented)
}
