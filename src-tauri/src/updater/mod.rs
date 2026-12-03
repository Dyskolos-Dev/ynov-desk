//! Mises à jour de l'application via tauri-plugin-updater.
//!
//! Le manifeste `latest.json` est lu à l'adresse configurée dans `tauri.conf.json`
//! (`plugins.updater.endpoints`) ; les paquets sont vérifiés avec la clé publique
//! `plugins.updater.pubkey`.

pub mod commands;

use std::time::Duration;

use tauri::{AppHandle, Emitter};

/// Événement émis pendant le téléchargement d'une mise à jour, avec un
/// [`crate::models::UpdateProgress`] en charge utile.
pub const UPDATE_PROGRESS_EVENT: &str = "update-progress";

/// Événement émis quand une nouvelle version est disponible, avec un
/// [`crate::models::UpdateInfo`] en charge utile.
pub const UPDATE_AVAILABLE_EVENT: &str = "update-available";

/// Délai avant la première vérification, puis intervalle entre deux vérifications.
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(10);
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// Lance la vérification périodique des mises à jour en tâche de fond.
pub fn init(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    if cfg!(debug_assertions) {
        // Pas de vérification automatique en développement.
        return Ok(());
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK_DELAY).await;
        loop {
            match commands::check_update(app.clone()).await {
                Ok(info) if info.available => {
                    if let Err(err) = app.emit(UPDATE_AVAILABLE_EVENT, &info) {
                        log::warn!("émission de {UPDATE_AVAILABLE_EVENT} impossible : {err}");
                    }
                }
                Ok(_) => {}
                Err(err) => log::warn!("vérification des mises à jour impossible : {err}"),
            }
            tokio::time::sleep(CHECK_INTERVAL).await;
        }
    });
    Ok(())
}
