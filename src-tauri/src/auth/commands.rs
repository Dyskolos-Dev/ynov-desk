//! Commandes d'authentification.

use tauri::AppHandle;

use super::{emit_auth_changed, sso, store};
use crate::error::AppResult;
use crate::models::{AuthState, Session};

/// Connexion à Moodle par SSO : ouvre la fenêtre « Connexion Moodle » et attend que
/// l'utilisateur se connecte (CAS, Microsoft…). Renvoie la session ouverte.
#[tauri::command]
pub async fn moodle_login(app: AppHandle) -> AppResult<Session> {
    let session = sso::login(&app).await?;
    emit_auth_changed(&app);
    Ok(session)
}

/// Déconnexion de Moodle : oublie le jeton enregistré et les données Moodle mises en cache.
/// Les fichiers déjà téléchargés restent sur le disque.
#[tauri::command]
pub async fn moodle_logout(app: AppHandle) -> AppResult<()> {
    let cleared = store::clear(&app);
    let forgotten = crate::moodle::forget_account_data(&app);
    emit_auth_changed(&app);
    cleared.and(forgotten)
}

/// État de connexion (lu localement : fonctionne hors ligne). `extranet` vaut toujours `null`.
#[tauri::command]
pub async fn auth_status(app: AppHandle) -> AppResult<AuthState> {
    Ok(super::state(&app))
}
