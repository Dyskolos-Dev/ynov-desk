//! Coffre de secrets : jetons Moodle, cookies de l'extranet, mots de passe.
//!
//! Les secrets sont stockés dans le Gestionnaire d'identification Windows via `keyring`,
//! sous le service [`SERVICE`] et une clé propre à chaque fonctionnalité
//! (ex. `moodle.token`, `extranet.session`). Ils ne doivent jamais être envoyés au frontend
//! ni écrits en base ou dans les journaux.
//!
//! Limite Windows : un secret fait au plus 2 560 octets (UTF-16) ; au-delà, l'écriture
//! échoue avec une erreur `secrets`.

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::AppResult;

/// Nom de service sous lequel les secrets sont rangés (identifiant de l'application).
pub const SERVICE: &str = "com.ynovdesk.app";

fn entry(key: &str) -> AppResult<keyring::Entry> {
    Ok(keyring::Entry::new(SERVICE, key)?)
}

/// Enregistre (ou remplace) le secret `key`.
pub fn set(key: &str, secret: &str) -> AppResult<()> {
    entry(key)?.set_password(secret)?;
    Ok(())
}

/// Lit le secret `key`, `None` s'il n'existe pas.
pub fn get(key: &str) -> AppResult<Option<String>> {
    match entry(key)?.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(err.into()),
    }
}

/// Supprime le secret `key`. Ne fait rien s'il n'existe pas.
pub fn delete(key: &str) -> AppResult<()> {
    match entry(key)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(err.into()),
    }
}

/// Enregistre une valeur structurée, sérialisée en JSON.
pub fn set_json<T: Serialize + ?Sized>(key: &str, value: &T) -> AppResult<()> {
    set(key, &serde_json::to_string(value)?)
}

/// Lit une valeur structurée enregistrée avec [`set_json`].
pub fn get_json<T: DeserializeOwned>(key: &str) -> AppResult<Option<T>> {
    get(key)?
        .map(|raw| serde_json::from_str(&raw).map_err(Into::into))
        .transpose()
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Aller-retour réel dans le Gestionnaire d'identification Windows, sous une clé de test
    /// unique supprimée à la fin.
    #[test]
    fn roundtrip_in_windows_credential_manager() {
        let key = format!("test.roundtrip.{}", std::process::id());
        delete(&key).unwrap();
        assert_eq!(get(&key).unwrap(), None);

        set(&key, "s3cr3t").unwrap();
        assert_eq!(get(&key).unwrap().as_deref(), Some("s3cr3t"));

        set_json(&key, &vec!["a", "b"]).unwrap();
        assert_eq!(
            get_json::<Vec<String>>(&key).unwrap(),
            Some(vec!["a".to_owned(), "b".to_owned()])
        );

        delete(&key).unwrap();
        delete(&key).unwrap();
        assert_eq!(get(&key).unwrap(), None);
    }
}
