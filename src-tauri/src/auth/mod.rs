//! Authentification : connexion SSO à Moodle et connexion à l'extranet YNOV.
//!
//! Les jetons et cookies vont dans le coffre de secrets (`crate::secrets`), jamais au frontend.
//!
//! Les modifications de cette fonctionnalité restent dans ce dossier. Les commandes
//! sont déjà déclarées dans `lib.rs` et leurs signatures côté TypeScript sont dans
//! `src/lib/api/index.ts` : garder les deux synchronisées.

pub mod commands;

/// Espace de noms des migrations SQLite de cette fonctionnalité.
pub const NAMESPACE: &str = "auth";

/// Migrations SQLite de la fonctionnalité, appliquées au démarrage dans l'ordre
/// (voir `crate::db`). Ajouter les nouvelles migrations à la fin, ne jamais modifier
/// une migration publiée.
pub const MIGRATIONS: &[&str] = &[];

/// Initialisation au démarrage, appelée par `lib.rs` une fois la base et les réglages chargés :
/// enregistrer un état (`app.manage(...)`), lancer une tâche de fond, etc.
pub fn init(_app: &tauri::AppHandle) -> crate::error::AppResult<()> {
    Ok(())
}
