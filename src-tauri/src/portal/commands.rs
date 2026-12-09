//! Commandes des sites intégrés (extranet, Hyperplanning, Messagerie, Teams, OneDrive, sites
//! ajoutés). Voir `super` pour le fonctionnement et
//! `src/lib/components/portal/PortalView.svelte` pour l'interface.
//!
//! Les sites sont désignés par leur identifiant (`extranet`, `mail`, `custom-…`), vérifié par
//! [`super::parse_site`].
//!
//! Commandes asynchrones : la création d'une webview depuis le thread principal bloquerait
//! la fenêtre sous Windows.

use tauri::AppHandle;

use tauri::Manager;

use super::{parse_site, sso, unread, PortalState};
use crate::error::AppResult;
use crate::models::{PortalBounds, PortalUnread, YnovSsoStatus};

/// Affiche le site dans `bounds` (pixels logiques), en le créant au premier appel.
#[tauri::command]
pub async fn portal_show(app: AppHandle, site: String, bounds: PortalBounds) -> AppResult<()> {
    super::show(&app, &parse_site(&site)?, bounds).await
}

/// Déplace ou redimensionne le site affiché.
#[tauri::command]
pub async fn portal_set_bounds(
    app: AppHandle,
    site: String,
    bounds: PortalBounds,
) -> AppResult<()> {
    super::set_bounds(&app, &parse_site(&site)?, bounds).await
}

/// Masque le site sans le fermer (sa page et sa session sont gardées).
#[tauri::command]
pub async fn portal_hide(app: AppHandle, site: String) -> AppResult<()> {
    super::hide(&app, &parse_site(&site)?).await
}

/// Masque tous les sites déjà créés, sans les fermer.
#[tauri::command]
pub async fn portal_hide_all(app: AppHandle) -> AppResult<()> {
    super::hide_all(&app).await
}

/// Recharge la page affichée.
#[tauri::command]
pub async fn portal_reload(app: AppHandle, site: String) -> AppResult<()> {
    super::reload(&app, &parse_site(&site)?).await
}

/// Revient à la page d'accueil du site.
#[tauri::command]
pub async fn portal_navigate_home(app: AppHandle, site: String) -> AppResult<()> {
    super::navigate_home(&app, &parse_site(&site)?).await
}

/// Ouvre la page affichée dans le navigateur par défaut.
#[tauri::command]
pub async fn portal_open_external(app: AppHandle, site: String) -> AppResult<()> {
    super::open_external(&app, &parse_site(&site)?).await
}

/// Messages non lus de Messagerie et Teams connus à cet instant (ensuite : événement
/// `portal-unread`).
#[tauri::command]
pub fn portal_unread_counts(app: AppHandle) -> PortalUnread {
    app.state::<PortalState>().unread()
}

/// Compte YNOV enregistré pour la connexion automatique (`sso.ynov.com`) : adresse e-mail
/// et présence d'un mot de passe, jamais le mot de passe lui-même.
#[tauri::command]
pub async fn ynov_sso_status() -> AppResult<YnovSsoStatus> {
    tauri::async_runtime::spawn_blocking(sso::status).await?
}

/// Enregistre le compte YNOV dans le coffre de secrets ; un mot de passe vide garde celui
/// déjà enregistré. Messagerie et Teams sont ensuite créés masqués pour compter leurs non-lus
/// (voir [`unread`]).
#[tauri::command]
pub async fn ynov_sso_save(
    app: AppHandle,
    email: String,
    password: String,
) -> AppResult<YnovSsoStatus> {
    let status =
        tauri::async_runtime::spawn_blocking(move || sso::save(&email, &password)).await??;
    unread::preload_later(&app);
    Ok(status)
}

/// Oublie le compte YNOV : la connexion n'est plus remplie automatiquement.
#[tauri::command]
pub async fn ynov_sso_clear() -> AppResult<()> {
    tauri::async_runtime::spawn_blocking(sso::clear).await?
}
