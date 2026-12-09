//! Commande des notes Hyperplanning. Voir `super` pour le fonctionnement et
//! `src/routes/grades/+page.svelte` pour l'interface.

use tauri::AppHandle;

use super::service;
use crate::error::AppResult;
use crate::models::HyperplanningGrades;

/// Notes Hyperplanning : le dernier relevé connu (gardé en base) et le résultat de la dernière
/// lecture. Avec `refresh`, la page Hyperplanning est d'abord relue (jusqu'à une minute :
/// chargement, connexion YNOV automatique, ouverture de « Dernières notes ») ; la réponse
/// arrive aussi avec l'événement `hyperplanning-grades`.
#[tauri::command]
pub async fn hyperplanning_grades(app: AppHandle, refresh: bool) -> AppResult<HyperplanningGrades> {
    service::grades(&app, refresh).await
}
