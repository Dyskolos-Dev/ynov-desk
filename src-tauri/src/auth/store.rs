//! Session Moodle enregistrée : le jeton dans le coffre de secrets (`moodle.token`), la
//! session (nom, site, date de connexion, sans secret) dans la table `kv`.
//!
//! Les deux sont gardés en mémoire après la première lecture ([`AuthStore`]) pour éviter de
//! solliciter le Gestionnaire d'identification à chaque appel à Moodle.

use std::fmt;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::Session;
use crate::secrets;

/// Clé du jeton Moodle dans le coffre de secrets.
pub const TOKEN_SECRET_KEY: &str = "moodle.token";
/// Clé de la session Moodle (sans secret) dans la table `kv`.
pub const SESSION_KV_KEY: &str = "auth.moodle.session";

/// Contenu du secret `moodle.token`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredToken {
    /// Site pour lequel le jeton a été délivré.
    pub site_url: String,
    pub token: String,
    pub private_token: Option<String>,
}

impl fmt::Debug for StoredToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoredToken")
            .field("site_url", &self.site_url)
            .field("token", &"***")
            .finish_non_exhaustive()
    }
}

/// Session Moodle utilisable : informations affichables + jeton (jamais envoyé au frontend).
#[derive(Clone, PartialEq)]
pub struct MoodleCredentials {
    pub session: Session,
    token: String,
}

impl fmt::Debug for MoodleCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MoodleCredentials")
            .field("session", &self.session)
            .field("token", &"***")
            .finish()
    }
}

impl MoodleCredentials {
    pub fn new(session: Session, token: impl Into<String>) -> Self {
        Self {
            session,
            token: token.into(),
        }
    }

    /// Jeton du service Web. Ne jamais l'envoyer au frontend ni l'écrire dans les journaux.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// URL de base du site sur lequel le jeton est valable.
    pub fn site_url(&self) -> &str {
        &self.session.site_url
    }

    /// Identifiant Moodle de l'utilisateur connecté.
    pub fn user_id(&self) -> AppResult<i64> {
        self.session
            .user_id
            .as_deref()
            .and_then(|id| id.parse().ok())
            .ok_or_else(|| {
                AppError::NotAuthenticated("session Moodle incomplète, reconnectez-vous.".into())
            })
    }
}

/// Cache mémoire de la session Moodle, enregistré dans l'état Tauri par `auth::init`.
#[derive(Default)]
pub struct AuthStore {
    /// `None` : pas encore lu ; `Some(None)` : aucune session.
    moodle: Mutex<Option<Option<MoodleCredentials>>>,
}

impl AuthStore {
    fn get(&self) -> Option<Option<MoodleCredentials>> {
        self.moodle
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn set(&self, value: Option<MoodleCredentials>) {
        *self
            .moodle
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(value);
    }
}

/// Lit la session Moodle enregistrée (mémoire, sinon `kv` + coffre de secrets).
pub fn load(app: &AppHandle) -> AppResult<Option<MoodleCredentials>> {
    let store = app.try_state::<AuthStore>();
    if let Some(cached) = store.as_ref().and_then(|store| store.get()) {
        return Ok(cached);
    }
    let db = app.state::<Db>();
    let loaded = load_from(&db, secrets::get_json::<StoredToken>(TOKEN_SECRET_KEY)?)?;
    if let Some(store) = store {
        store.set(loaded.clone());
    }
    Ok(loaded)
}

/// Assemble la session à partir de la base et du secret lu. Une session sans jeton (ou
/// l'inverse, ou un jeton délivré pour un autre site) est ignorée.
pub fn load_from(db: &Db, token: Option<StoredToken>) -> AppResult<Option<MoodleCredentials>> {
    let session = db.kv_get::<Session>(SESSION_KV_KEY)?;
    Ok(match (session, token) {
        (Some(session), Some(token)) if token.site_url == session.site_url => {
            Some(MoodleCredentials::new(session, token.token))
        }
        _ => None,
    })
}

/// Enregistre une nouvelle session Moodle (secret d'abord, puis session).
pub fn save(app: &AppHandle, session: &Session, token: &StoredToken) -> AppResult<()> {
    secrets::set_json(TOKEN_SECRET_KEY, token)?;
    let db = app.state::<Db>();
    db.kv_set(SESSION_KV_KEY, session)?;
    if let Some(store) = app.try_state::<AuthStore>() {
        store.set(Some(MoodleCredentials::new(
            session.clone(),
            token.token.clone(),
        )));
    }
    Ok(())
}

/// Oublie la session Moodle (jeton et informations de session).
pub fn clear(app: &AppHandle) -> AppResult<()> {
    if let Some(store) = app.try_state::<AuthStore>() {
        store.set(None);
    }
    let db = app.state::<Db>();
    db.kv_delete(SESSION_KV_KEY)?;
    secrets::delete(TOKEN_SECRET_KEY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AuthService;
    use chrono::Utc;

    fn session(site: &str) -> Session {
        Session {
            service: AuthService::Moodle,
            site_url: site.into(),
            user_id: Some("42".into()),
            username: Some("jdupont".into()),
            full_name: Some("Jeanne Dupont".into()),
            avatar_url: None,
            authenticated_at: Utc::now(),
            expires_at: None,
        }
    }

    fn token(site: &str) -> StoredToken {
        StoredToken {
            site_url: site.into(),
            token: "abc123".into(),
            private_token: None,
        }
    }

    #[test]
    fn session_needs_both_parts_for_the_same_site() {
        let db = Db::open_in_memory().unwrap();
        let site = "https://moodle.example.com";
        assert_eq!(load_from(&db, Some(token(site))).unwrap(), None);

        db.kv_set(SESSION_KV_KEY, &session(site)).unwrap();
        assert_eq!(load_from(&db, None).unwrap(), None);
        assert_eq!(
            load_from(&db, Some(token("https://autre.example.com"))).unwrap(),
            None
        );

        let credentials = load_from(&db, Some(token(site))).unwrap().unwrap();
        assert_eq!(credentials.token(), "abc123");
        assert_eq!(credentials.site_url(), site);
        assert_eq!(credentials.user_id().unwrap(), 42);
    }

    #[test]
    fn debug_output_hides_the_token() {
        let credentials = MoodleCredentials::new(session("https://m.example.com"), "s3cr3t");
        assert!(!format!("{credentials:?}").contains("s3cr3t"));
        let stored = StoredToken {
            private_token: Some("pr1v4te".into()),
            ..token("https://m.example.com")
        };
        let debug = format!("{stored:?}");
        assert!(!debug.contains("abc123") && !debug.contains("pr1v4te"));
    }

    #[test]
    fn user_id_must_be_numeric() {
        let mut broken = session("https://m.example.com");
        broken.user_id = Some("pas un nombre".into());
        let err = MoodleCredentials::new(broken, "t").user_id().unwrap_err();
        assert_eq!(err.kind(), "notAuthenticated");
    }
}
