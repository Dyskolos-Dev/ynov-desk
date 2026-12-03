//! Commandes de l'extranet YNOV.
//!
//! `AppHandle` est injecté par Tauri : les paramètres vus par le frontend sont inchangés
//! (voir `src/lib/api/index.ts`). Sans session : erreur `notAuthenticated` ; page
//! méconnaissable : erreur `parse` (« la page de l'extranet a changé »).

use chrono::{DateTime, Utc};
use tauri::AppHandle;

use crate::error::AppResult;
use crate::models::{Absence, CalendarEvent, ExtranetProfile, Grade};

/// Profil de l'étudiant.
#[tauri::command]
pub async fn extranet_profile(app: AppHandle) -> AppResult<ExtranetProfile> {
    super::profile(&app).await
}

/// Notes publiées sur l'extranet.
#[tauri::command]
pub async fn extranet_grades(app: AppHandle) -> AppResult<Vec<Grade>> {
    super::grades(&app).await
}

/// Absences et retards.
#[tauri::command]
pub async fn extranet_absences(app: AppHandle) -> AppResult<Vec<Absence>> {
    super::absences(&app).await
}

/// Emploi du temps de l'extranet entre `from` et `to`.
#[tauri::command]
pub async fn extranet_schedule(
    app: AppHandle,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<CalendarEvent>> {
    super::schedule(&app, from, to).await
}
