//! Session de l'extranet : cookies dans le coffre de secrets, résumé (sans secret) en base.
//!
//! Le Gestionnaire d'identification Windows limite un secret à 2 560 octets : les cookies
//! d'une session SSO dépassent souvent cette taille. Le JSON des cookies est donc découpé en
//! morceaux : `extranet.session` contient le nombre de morceaux, `extranet.session.0`,
//! `extranet.session.1`… leur contenu.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{AuthService, Session};
use crate::secrets;

/// Clé du secret (et préfixe des morceaux).
pub const SECRET_KEY: &str = "extranet.session";
/// Clé du résumé de session (table `kv`).
pub const META_KEY: &str = "extranet.session";
/// Taille d'un morceau, en caractères : 1 000 caractères ASCII = 2 000 octets en UTF-16.
const CHUNK_CHARS: usize = 1000;
/// Nombre maximal de morceaux (≈ 64 Ko de cookies).
const MAX_CHUNKS: usize = 64;

/// Cookie lu dans la fenêtre de connexion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredCookie {
    pub name: String,
    pub value: String,
    pub domain: Option<String>,
    pub path: Option<String>,
    pub secure: bool,
    /// Expiration (secondes Unix) ; `None` = cookie de session.
    pub expires: Option<i64>,
}

/// Contenu secret de la session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSession {
    /// URL de base de l'extranet au moment de la connexion.
    pub base_url: String,
    pub cookies: Vec<StoredCookie>,
    pub authenticated_at: DateTime<Utc>,
}

impl StoredSession {
    /// Expiration la plus proche, si tous les cookies en ont une (sinon la session dure tant
    /// que le serveur l'accepte).
    pub fn expires_at(&self) -> Option<DateTime<Utc>> {
        let mut earliest: Option<i64> = None;
        for cookie in &self.cookies {
            let expires = cookie.expires?;
            earliest = Some(earliest.map_or(expires, |e| e.min(expires)));
        }
        earliest.and_then(|ts| DateTime::from_timestamp(ts, 0))
    }

    /// `true` si toutes les expirations connues sont passées.
    pub fn is_expired(&self, now: DateTime<Utc>) -> bool {
        self.expires_at().is_some_and(|expires| expires <= now)
    }
}

/// Découpe `text` en morceaux d'au plus `size` caractères.
pub fn split_chunks(text: &str, size: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return vec![String::new()];
    }
    chars
        .chunks(size.max(1))
        .map(|chunk| chunk.iter().collect())
        .collect()
}

fn chunk_key(index: usize) -> String {
    format!("{SECRET_KEY}.{index}")
}

/// Enregistre la session dans le coffre (remplace la précédente).
pub fn save_secret(session: &StoredSession) -> AppResult<()> {
    let json = serde_json::to_string(session)?;
    let chunks = split_chunks(&json, CHUNK_CHARS);
    if chunks.len() > MAX_CHUNKS {
        return Err(AppError::Secrets(
            "les cookies de l'extranet sont trop volumineux pour le coffre de secrets".into(),
        ));
    }
    delete_secret()?;
    for (index, chunk) in chunks.iter().enumerate() {
        secrets::set(&chunk_key(index), chunk)?;
    }
    secrets::set(SECRET_KEY, &chunks.len().to_string())?;
    Ok(())
}

/// Session enregistrée, `None` si aucune (ou si elle est incomplète).
pub fn load_secret() -> AppResult<Option<StoredSession>> {
    let Some(count) = secrets::get(SECRET_KEY)? else {
        return Ok(None);
    };
    let Ok(count) = count.parse::<usize>() else {
        return Ok(None);
    };
    let mut json = String::new();
    for index in 0..count.min(MAX_CHUNKS) {
        match secrets::get(&chunk_key(index))? {
            Some(chunk) => json.push_str(&chunk),
            None => return Ok(None),
        }
    }
    Ok(serde_json::from_str(&json).ok())
}

/// Supprime la session du coffre (sans erreur si elle n'existe pas).
pub fn delete_secret() -> AppResult<()> {
    let count = secrets::get(SECRET_KEY)?
        .and_then(|count| count.parse::<usize>().ok())
        .unwrap_or(0)
        .min(MAX_CHUNKS);
    secrets::delete(SECRET_KEY)?;
    for index in 0..count {
        secrets::delete(&chunk_key(index))?;
    }
    Ok(())
}

/// Résumé de session affichable (aucun secret), pour `auth_status`.
pub fn load_meta(db: &Db) -> AppResult<Option<Session>> {
    db.kv_get(META_KEY)
}

/// Enregistre le résumé de session.
pub fn save_meta(db: &Db, session: &Session) -> AppResult<()> {
    db.kv_set(META_KEY, session)
}

/// Supprime le résumé de session.
pub fn delete_meta(db: &Db) -> AppResult<()> {
    db.kv_delete(META_KEY)?;
    Ok(())
}

/// Résumé construit à partir de la session secrète.
pub fn summary(stored: &StoredSession, full_name: Option<String>) -> Session {
    Session {
        service: AuthService::Extranet,
        site_url: stored.base_url.clone(),
        user_id: None,
        username: None,
        full_name,
        avatar_url: None,
        authenticated_at: stored.authenticated_at,
        expires_at: stored.expires_at(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cookie(name: &str, expires: Option<i64>) -> StoredCookie {
        StoredCookie {
            name: name.into(),
            value: "v".into(),
            domain: Some("extranet.exemple.fr".into()),
            path: Some("/".into()),
            secure: true,
            expires,
        }
    }

    #[test]
    fn chunks_roundtrip() {
        let text = "é".repeat(2500);
        let chunks = split_chunks(&text, 1000);
        assert_eq!(chunks.len(), 3);
        assert!(chunks.iter().all(|c| c.chars().count() <= 1000));
        assert_eq!(chunks.concat(), text);
        assert_eq!(split_chunks("", 1000), vec![String::new()]);
    }

    #[test]
    fn expiry_is_the_earliest_cookie_expiry() {
        let mut session = StoredSession {
            base_url: "https://extranet.exemple.fr".into(),
            cookies: vec![
                cookie("a", Some(2_000_000_000)),
                cookie("b", Some(1_900_000_000)),
            ],
            authenticated_at: Utc::now(),
        };
        assert_eq!(session.expires_at().unwrap().timestamp(), 1_900_000_000);
        assert!(!session.is_expired(DateTime::from_timestamp(1_800_000_000, 0).unwrap()));
        assert!(session.is_expired(DateTime::from_timestamp(1_950_000_000, 0).unwrap()));

        session.cookies.push(cookie("session", None));
        assert_eq!(session.expires_at(), None);
        assert!(!session.is_expired(Utc::now()));

        let summary = summary(&session, Some("Marie Dupont".into()));
        assert_eq!(summary.service, AuthService::Extranet);
        assert_eq!(summary.full_name.as_deref(), Some("Marie Dupont"));
        assert_eq!(summary.expires_at, None);
    }

    #[test]
    fn meta_roundtrip_in_db() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(load_meta(&db).unwrap(), None);
        let session = StoredSession {
            base_url: "https://extranet.exemple.fr".into(),
            cookies: vec![cookie("a", None)],
            authenticated_at: Utc::now(),
        };
        let meta = summary(&session, None);
        save_meta(&db, &meta).unwrap();
        assert_eq!(load_meta(&db).unwrap(), Some(meta));
        delete_meta(&db).unwrap();
        assert_eq!(load_meta(&db).unwrap(), None);
    }
}
