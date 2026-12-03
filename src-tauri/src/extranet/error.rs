//! Erreurs propres à l'extranet, exprimées avec les variantes existantes de `AppError`.
//!
//! `AppError` n'a pas (encore) de variantes `ExtranetChanged` / `AuthExpired` : on utilise
//! `Parse` et `NotAuthenticated`, avec des messages explicites. Si ces variantes sont
//! ajoutées un jour, seules les deux fonctions ci-dessous sont à modifier.

use crate::error::AppError;

/// La page `page` n'a pas la structure attendue : l'extranet a probablement changé.
pub fn changed(page: &str, detail: &str) -> AppError {
    AppError::Parse(format!(
        "la page de l'extranet a changé ({page}) : {detail}"
    ))
}

/// La session de l'extranet a expiré : l'utilisateur doit se reconnecter.
pub fn session_expired() -> AppError {
    AppError::NotAuthenticated("la session de l'extranet a expiré, reconnectez-vous.".into())
}

/// Aucune session enregistrée.
pub fn not_logged_in() -> AppError {
    AppError::NotAuthenticated("connectez-vous à l'extranet YNOV.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_have_stable_kinds() {
        assert_eq!(changed("notes", "tableau absent").kind(), "parse");
        assert!(changed("notes", "tableau absent")
            .to_string()
            .contains("la page de l'extranet a changé (notes)"));
        assert_eq!(session_expired().kind(), "notAuthenticated");
        assert_eq!(not_logged_in().kind(), "notAuthenticated");
    }
}
