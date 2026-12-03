//! Authentification : connexion SSO à Moodle et connexion à l'extranet YNOV.
//!
//! Les jetons et cookies vont dans le coffre de secrets (`crate::secrets`), jamais au frontend.
//!
//! Les modifications de cette fonctionnalité restent dans ce dossier. Les commandes
//! sont déjà déclarées dans `lib.rs` et leurs signatures côté TypeScript sont dans
//! `src/lib/api/index.ts` : garder les deux synchronisées.
//!
//! - `sso.rs` : fenêtre de connexion Moodle et récupération du jeton de l'application mobile ;
//! - `token.rs` : décodage et vérification du jeton renvoyé par Moodle ;
//! - `store.rs` : session Moodle enregistrée (coffre de secrets + base) ;
//! - ici : état de connexion global et événement [`AUTH_CHANGED_EVENT`].

pub mod commands;
mod md5;
pub mod sso;
pub mod store;
pub mod token;

use tauri::{AppHandle, Emitter, Manager};

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{AuthState, Session};
use crate::settings::SettingsState;

pub use store::MoodleCredentials;

/// Espace de noms des migrations SQLite de cette fonctionnalité.
pub const NAMESPACE: &str = "auth";

/// Migrations SQLite de la fonctionnalité, appliquées au démarrage dans l'ordre
/// (voir `crate::db`). Ajouter les nouvelles migrations à la fin, ne jamais modifier
/// une migration publiée.
pub const MIGRATIONS: &[&str] = &[];

/// Événement émis (charge utile : [`AuthState`]) après une connexion, une déconnexion ou
/// quand Moodle refuse le jeton enregistré.
pub const AUTH_CHANGED_EVENT: &str = "auth-changed";

/// Initialisation au démarrage, appelée par `lib.rs` une fois la base et les réglages chargés :
/// enregistrer un état (`app.manage(...)`), lancer une tâche de fond, etc.
pub fn init(app: &tauri::AppHandle) -> crate::error::AppResult<()> {
    app.manage(store::AuthStore::default());
    // L'extranet émet `auth-changed` avec l'état complet calculé ici.
    crate::extranet::register_auth_state(state);
    Ok(())
}

/// Session Moodle utilisable pour appeler le site configuré dans les réglages.
///
/// `notAuthenticated` si aucune session n'est enregistrée, ou si elle a été ouverte sur une
/// autre adresse que celle des réglages (l'utilisateur a changé de site).
pub fn moodle_credentials(app: &AppHandle) -> AppResult<MoodleCredentials> {
    let credentials = store::load(app)?
        .ok_or_else(|| AppError::NotAuthenticated("connectez-vous à Moodle.".into()))?;
    let base_url = app.state::<SettingsState>().get().moodle_base_url;
    if credentials.site_url() != base_url {
        return Err(AppError::NotAuthenticated(
            "l'adresse de Moodle a changé dans les paramètres : reconnectez-vous.".into(),
        ));
    }
    Ok(credentials)
}

/// Session Moodle ouverte, `None` si l'utilisateur n'est pas connecté.
pub fn moodle_session(app: &AppHandle) -> Option<Session> {
    match moodle_credentials(app) {
        Ok(credentials) => Some(credentials.session),
        Err(AppError::NotAuthenticated(_)) => None,
        Err(err) => {
            log::warn!("lecture de la session Moodle impossible : {err}");
            None
        }
    }
}

/// Session extranet ouverte (gérée par `crate::extranet`), `None` si non connecté.
fn extranet_session(app: &AppHandle) -> Option<Session> {
    match crate::extranet::current_session(&app.state::<Db>()) {
        Ok(session) => session,
        Err(err) => {
            log::warn!("lecture de la session extranet impossible : {err}");
            None
        }
    }
}

/// État de connexion aux deux services (lu localement : fonctionne hors ligne).
pub fn state(app: &AppHandle) -> AuthState {
    AuthState {
        moodle: moodle_session(app),
        extranet: extranet_session(app),
    }
}

/// Émet [`AUTH_CHANGED_EVENT`] avec l'état de connexion courant.
pub fn emit_auth_changed(app: &AppHandle) {
    if let Err(err) = app.emit(AUTH_CHANGED_EVENT, state(app)) {
        log::warn!("émission de {AUTH_CHANGED_EVENT} impossible : {err}");
    }
}

/// À appeler quand Moodle refuse `token` (jeton expiré ou révoqué) : oublie la session si
/// c'est toujours celle enregistrée, puis prévient le frontend.
pub fn moodle_token_rejected(app: &AppHandle, token: &str) {
    match store::load(app) {
        Ok(Some(credentials)) if credentials.token() == token => {
            log::info!("jeton Moodle refusé par le site : session oubliée");
            if let Err(err) = store::clear(app) {
                log::warn!("suppression de la session Moodle impossible : {err}");
            }
            emit_auth_changed(app);
        }
        Ok(_) => {}
        Err(err) => log::warn!("lecture de la session Moodle impossible : {err}"),
    }
}
