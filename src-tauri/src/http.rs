//! Client HTTP partagé.
//!
//! reqwest est compilé sans fournisseur cryptographique intégré (`rustls-no-provider`) :
//! [`install_crypto_provider`] installe `ring` comme fournisseur par défaut de rustls
//! (le même que tauri-plugin-updater). Il est appelé au démarrage et par
//! [`client_builder`] : passez toujours par cette fonction pour créer un client.

use std::sync::Once;
use std::time::Duration;

/// User-Agent envoyé par l'application.
pub const USER_AGENT: &str = concat!("YnovDesk/", env!("CARGO_PKG_VERSION"));

/// Installe `ring` comme fournisseur cryptographique par défaut de rustls (idempotent).
pub fn install_crypto_provider() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        // Échoue seulement si un fournisseur est déjà installé : rien à faire dans ce cas.
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

/// Préconfigure un client : User-Agent, délais, décompression gzip.
/// Ajoutez `.cookie_store(true)` pour une session à cookies (extranet, SSO).
pub fn client_builder() -> reqwest::ClientBuilder {
    install_crypto_provider();
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .gzip(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_tls_client_with_cookies() {
        let client = client_builder().cookie_store(true).build();
        assert!(client.is_ok(), "{:?}", client.err());
    }
}
