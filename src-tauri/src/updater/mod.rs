//! Mises à jour de l'application via tauri-plugin-updater.
//!
//! Le manifeste `latest.json` est lu à l'adresse configurée dans `tauri.conf.json`
//! (`plugins.updater.endpoints`) ; les paquets sont vérifiés avec la clé publique
//! `plugins.updater.pubkey`.

pub mod commands;

/// Événement émis pendant le téléchargement d'une mise à jour, avec un
/// [`crate::models::UpdateProgress`] en charge utile.
pub const UPDATE_PROGRESS_EVENT: &str = "update-progress";
