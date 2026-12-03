//! Erreur unique renvoyée par toutes les commandes Tauri.
//!
//! Côté frontend, une commande qui échoue rejette sa promesse avec un objet
//! `{ kind, message }` : voir `AppError` / `AppErrorKind` dans `src/lib/api/types.ts`.
//! `kind` est stable et sert à brancher l'UI (ex. `notAuthenticated` → écran de connexion),
//! `message` est un texte en français affichable tel quel.

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

/// Résultat des commandes et fonctions de l'application.
pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AppError {
    /// La commande existe dans le contrat IPC mais n'est pas encore implémentée.
    #[error("Cette fonctionnalité n'est pas encore disponible.")]
    NotImplemented,
    /// Aucune session valide pour le service demandé : l'utilisateur doit se (re)connecter.
    #[error("Connexion requise : {0}")]
    NotAuthenticated(String),
    /// Paramètre invalide (URL mal formée, valeur hors bornes, etc.).
    #[error("{0}")]
    InvalidInput(String),
    /// Erreur réseau ou HTTP.
    #[error("Erreur réseau : {0}")]
    Network(String),
    /// Réponse illisible (JSON, HTML, iCal, etc.).
    #[error("Données illisibles : {0}")]
    Parse(String),
    /// Erreur de la base SQLite locale.
    #[error("Erreur de la base locale : {0}")]
    Database(String),
    /// Erreur du coffre de secrets Windows (Gestionnaire d'identification).
    #[error("Erreur du coffre de secrets : {0}")]
    Secrets(String),
    /// Erreur d'entrée/sortie (fichiers).
    #[error("Erreur de fichier : {0}")]
    Io(String),
    /// Erreur lors de la vérification ou de l'installation d'une mise à jour.
    #[error("Mise à jour impossible : {0}")]
    Updater(String),
    /// Toute autre erreur interne.
    #[error("Erreur interne : {0}")]
    Internal(String),
}

impl AppError {
    /// Identifiant stable de la variante, transmis au frontend dans le champ `kind`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::NotImplemented => "notImplemented",
            Self::NotAuthenticated(_) => "notAuthenticated",
            Self::InvalidInput(_) => "invalidInput",
            Self::Network(_) => "network",
            Self::Parse(_) => "parse",
            Self::Database(_) => "database",
            Self::Secrets(_) => "secrets",
            Self::Io(_) => "io",
            Self::Updater(_) => "updater",
            Self::Internal(_) => "internal",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("kind", self.kind())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

impl From<reqwest::Error> for AppError {
    fn from(err: reqwest::Error) -> Self {
        Self::Network(err.to_string())
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Database(err.to_string())
    }
}

impl From<keyring::Error> for AppError {
    fn from(err: keyring::Error) -> Self {
        Self::Secrets(err.to_string())
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        Self::Parse(err.to_string())
    }
}

impl From<url::ParseError> for AppError {
    fn from(err: url::ParseError) -> Self {
        Self::InvalidInput(format!("URL invalide ({err})"))
    }
}

impl From<chrono::ParseError> for AppError {
    fn from(err: chrono::ParseError) -> Self {
        Self::Parse(err.to_string())
    }
}

impl From<tauri::Error> for AppError {
    fn from(err: tauri::Error) -> Self {
        Self::Internal(err.to_string())
    }
}

impl From<tauri_plugin_updater::Error> for AppError {
    fn from(err: tauri_plugin_updater::Error) -> Self {
        Self::Updater(err.to_string())
    }
}

impl From<anyhow::Error> for AppError {
    fn from(err: anyhow::Error) -> Self {
        Self::Internal(format!("{err:#}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_kind_and_message() {
        let json = serde_json::to_value(AppError::NotImplemented).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "kind": "notImplemented",
                "message": "Cette fonctionnalité n'est pas encore disponible."
            })
        );

        let json = serde_json::to_value(AppError::InvalidInput("URL vide".into())).unwrap();
        assert_eq!(json["kind"], "invalidInput");
        assert_eq!(json["message"], "URL vide");
    }

    #[test]
    fn converts_library_errors() {
        let err: AppError = url::Url::parse("pas une url").unwrap_err().into();
        assert_eq!(err.kind(), "invalidInput");

        let err: AppError = serde_json::from_str::<u32>("{").unwrap_err().into();
        assert_eq!(err.kind(), "parse");
    }
}
