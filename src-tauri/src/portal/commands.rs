//! Commandes des sites intégrés (extranet, Hyperplanning). Voir `super` pour le
//! fonctionnement et `src/lib/components/portal/PortalView.svelte` pour l'interface.
//!
//! Commandes asynchrones : la création d'une webview depuis le thread principal bloquerait
//! la fenêtre sous Windows.

use tauri::AppHandle;

use crate::error::AppResult;
use crate::models::{PortalBounds, PortalKind};

/// Affiche le site dans `bounds` (pixels logiques), en le créant au premier appel.
#[tauri::command]
pub async fn portal_show(app: AppHandle, kind: PortalKind, bounds: PortalBounds) -> AppResult<()> {
    super::show(&app, kind, bounds).await
}

/// Déplace ou redimensionne le site affiché.
#[tauri::command]
pub async fn portal_set_bounds(
    app: AppHandle,
    kind: PortalKind,
    bounds: PortalBounds,
) -> AppResult<()> {
    super::set_bounds(&app, kind, bounds).await
}

/// Masque le site sans le fermer (sa page et sa session sont gardées).
#[tauri::command]
pub async fn portal_hide(app: AppHandle, kind: PortalKind) -> AppResult<()> {
    super::hide(&app, kind).await
}

/// Recharge la page affichée.
#[tauri::command]
pub async fn portal_reload(app: AppHandle, kind: PortalKind) -> AppResult<()> {
    super::reload(&app, kind).await
}

/// Revient à la page d'accueil du site.
#[tauri::command]
pub async fn portal_navigate_home(app: AppHandle, kind: PortalKind) -> AppResult<()> {
    super::navigate_home(&app, kind).await
}

/// Ouvre la page affichée dans le navigateur par défaut.
#[tauri::command]
pub async fn portal_open_external(app: AppHandle, kind: PortalKind) -> AppResult<()> {
    super::open_external(&app, kind).await
}
