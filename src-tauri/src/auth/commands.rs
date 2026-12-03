//! Commandes d'authentification (à implémenter).

use crate::error::{AppError, AppResult};
use crate::models::{AuthState, Credentials, Session};

/// Connexion à Moodle par SSO (fenêtre de connexion de l'établissement).
#[tauri::command]
pub async fn moodle_login() -> AppResult<Session> {
    Err(AppError::NotImplemented)
}

/// Déconnexion de Moodle : oublie le jeton enregistré.
#[tauri::command]
pub async fn moodle_logout() -> AppResult<()> {
    Err(AppError::NotImplemented)
}

/// État de connexion aux deux services.
///
/// Tant que la connexion n'est pas implémentée, aucune session ne peut exister : l'état
/// renvoyé est donc « non connecté » partout.
#[tauri::command]
pub async fn auth_status() -> AppResult<AuthState> {
    Ok(AuthState::default())
}

/// Connexion à l'extranet : par formulaire si `credentials` est fourni, sinon par une
/// fenêtre de connexion.
#[tauri::command]
pub async fn extranet_login(credentials: Option<Credentials>) -> AppResult<Session> {
    let _ = credentials;
    Err(AppError::NotImplemented)
}

/// Déconnexion de l'extranet : oublie la session enregistrée.
#[tauri::command]
pub async fn extranet_logout() -> AppResult<()> {
    Err(AppError::NotImplemented)
}
