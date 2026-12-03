//! Commandes de mise à jour.

use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Update, UpdaterExt};

use super::UPDATE_PROGRESS_EVENT;
use crate::error::{AppError, AppResult};
use crate::models::{UpdateInfo, UpdateProgress};

fn update_info(current_version: String, update: Option<&Update>) -> UpdateInfo {
    match update {
        Some(update) => UpdateInfo {
            available: true,
            current_version,
            version: Some(update.version.clone()),
            notes: update.body.clone(),
            date: update
                .raw_json
                .get("pub_date")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
        },
        None => UpdateInfo {
            available: false,
            current_version,
            version: None,
            notes: None,
            date: None,
        },
    }
}

/// Cherche une nouvelle version sur le serveur de mises à jour.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> AppResult<UpdateInfo> {
    let current_version = app.package_info().version.to_string();
    let update = app.updater()?.check().await?;
    Ok(update_info(current_version, update.as_ref()))
}

/// Télécharge et installe la nouvelle version, puis redémarre l'application.
/// La progression est émise avec l'événement [`UPDATE_PROGRESS_EVENT`].
/// Sous Windows, l'installateur ferme l'application lui-même pendant l'installation.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> AppResult<()> {
    let update = app
        .updater()?
        .check()
        .await?
        .ok_or_else(|| AppError::InvalidInput("Aucune mise à jour n'est disponible.".into()))?;

    log::info!("installation de la version {}", update.version);
    let mut downloaded: u64 = 0;
    update
        .download_and_install(
            |chunk_length, total| {
                downloaded += chunk_length as u64;
                let progress = UpdateProgress { downloaded, total };
                if let Err(err) = app.emit(UPDATE_PROGRESS_EVENT, progress) {
                    log::warn!("émission de {UPDATE_PROGRESS_EVENT} impossible : {err}");
                }
            },
            || log::info!("mise à jour téléchargée, installation"),
        )
        .await?;

    app.restart()
}
