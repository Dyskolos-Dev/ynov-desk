//! Client HTTP de l'extranet : reqwest avec les cookies de la session.
//!
//! Une réponse est considérée comme « session expirée » si le serveur répond 401/403,
//! redirige hors de l'extranet (vers la connexion Microsoft) ou vers une page de connexion,
//! ou renvoie un formulaire avec un champ mot de passe.

use std::sync::Arc;

use reqwest::cookie::Jar;
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use url::Url;

use super::error::session_expired;
use super::session::StoredSession;
use crate::error::{AppError, AppResult};

/// Segments d'URL qui désignent une page de connexion.
const LOGIN_MARKERS: &[&str] = &[
    "login",
    "logon",
    "signin",
    "connexion",
    "authentification",
    "authenticate",
    "sso",
    "oauth",
    "saml",
    "cas",
    "adfs",
];

/// Page téléchargée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// URL finale (après redirections).
    pub url: Url,
    pub status: u16,
    pub content_type: Option<String>,
    pub body: String,
}

/// `true` si `url` est sur l'hôte de l'extranet (ou un de ses sous-domaines).
pub fn is_extranet_host(base: &Url, url: &Url) -> bool {
    match (base.host_str(), url.host_str()) {
        (Some(base_host), Some(host)) => {
            let host = host.to_ascii_lowercase();
            let base_host = base_host.to_ascii_lowercase();
            host == base_host || host.ends_with(&format!(".{base_host}"))
        }
        _ => false,
    }
}

/// `true` si le chemin de `url` ressemble à une page de connexion.
pub fn is_login_url(url: &Url) -> bool {
    let path = url.path().to_ascii_lowercase();
    path.split(['/', '.', '_', '-'])
        .any(|segment| LOGIN_MARKERS.contains(&segment))
        || url
            .query_pairs()
            .any(|(key, _)| matches!(key.as_ref(), "returnurl" | "ReturnUrl" | "redirect_uri"))
}

/// `true` si `url` est une page de l'extranet connecté (et non de connexion) : c'est le
/// signal de fin de connexion dans la fenêtre SSO.
pub fn is_signed_in_page(base: &Url, url: &Url) -> bool {
    matches!(url.scheme(), "https" | "http") && is_extranet_host(base, url) && !is_login_url(url)
}

/// `true` si le HTML contient un champ mot de passe (formulaire de connexion).
fn has_password_field(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    ["type=\"password\"", "type='password'", "type=password"]
        .iter()
        .any(|marker| lower.contains(marker))
}

/// Vérifie qu'une réponse provient bien d'une session valide.
pub fn check_session(base: &Url, page: &Page) -> AppResult<()> {
    if matches!(page.status, 401 | 403)
        || !is_extranet_host(base, &page.url)
        || is_login_url(&page.url)
        || has_password_field(&page.body)
    {
        return Err(session_expired());
    }
    if !(200..300).contains(&page.status) {
        return Err(AppError::Network(format!(
            "l'extranet a répondu {} pour {}",
            page.status,
            page.url.path()
        )));
    }
    Ok(())
}

/// Client authentifié par les cookies d'une session.
pub struct ExtranetClient {
    http: reqwest::Client,
    base: Url,
}

impl ExtranetClient {
    /// Client pour `base`, avec les cookies de `session`.
    pub fn new(base: Url, session: &StoredSession) -> AppResult<Self> {
        let jar = Jar::default();
        for cookie in &session.cookies {
            let mut header = format!("{}={}", cookie.name, cookie.value);
            if let Some(domain) = cookie.domain.as_deref().filter(|d| !d.is_empty()) {
                header.push_str(&format!("; Domain={domain}"));
            }
            header.push_str(&format!(
                "; Path={}",
                cookie
                    .path
                    .as_deref()
                    .filter(|p| !p.is_empty())
                    .unwrap_or("/")
            ));
            if cookie.secure {
                header.push_str("; Secure");
            }
            jar.add_cookie_str(&header, &base);
        }
        let http = crate::http::client_builder()
            .cookie_provider(Arc::new(jar))
            .build()?;
        Ok(Self { http, base })
    }

    /// URL de base de l'extranet.
    pub fn base(&self) -> &Url {
        &self.base
    }

    /// Télécharge `path_and_query` (relatif à la base) et vérifie la session.
    pub async fn get(&self, path_and_query: &str) -> AppResult<Page> {
        let url = self.base.join(path_and_query)?;
        let response = self
            .http
            .get(url)
            .header(ACCEPT, "text/html, application/json;q=0.9, */*;q=0.5")
            .send()
            .await?;
        let page = Page {
            url: response.url().clone(),
            status: response.status().as_u16(),
            content_type: response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned),
            body: response.text().await?,
        };
        check_session(&self.base, &page)?;
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Url {
        Url::parse("https://extranet.exemple.fr").unwrap()
    }

    fn page(url: &str, status: u16, body: &str) -> Page {
        Page {
            url: Url::parse(url).unwrap(),
            status,
            content_type: Some("text/html".into()),
            body: body.into(),
        }
    }

    #[test]
    fn recognizes_signed_in_pages() {
        let base = base();
        let ok = |url: &str| is_signed_in_page(&base, &Url::parse(url).unwrap());
        assert!(ok("https://extranet.exemple.fr/"));
        assert!(ok("https://extranet.exemple.fr/accueil"));
        assert!(ok("https://www.extranet.exemple.fr/notes"));
        assert!(!ok(
            "https://login.microsoftonline.com/common/oauth2/authorize"
        ));
        assert!(!ok(
            "https://extranet.exemple.fr/Account/Login?ReturnUrl=%2F"
        ));
        assert!(!ok("https://extranet.exemple.fr/sso/callback"));
        assert!(!ok("https://extranet.exemple.fr.evil.com/"));
        assert!(!ok("https://evilextranet.exemple.fr/"));
    }

    #[test]
    fn detects_expired_sessions() {
        let base = base();
        let kind = |p: Page| check_session(&base, &p).map_err(|e| e.kind());
        assert_eq!(
            kind(page(
                "https://extranet.exemple.fr/notes",
                200,
                "<table></table>"
            )),
            Ok(())
        );
        assert_eq!(
            kind(page("https://login.microsoftonline.com/x/saml2", 200, "")),
            Err("notAuthenticated")
        );
        assert_eq!(
            kind(page("https://extranet.exemple.fr/notes", 401, "")),
            Err("notAuthenticated")
        );
        assert_eq!(
            kind(page(
                "https://extranet.exemple.fr/notes",
                200,
                include_str!("fixtures/login.html")
            )),
            Err("notAuthenticated")
        );
        assert_eq!(
            kind(page("https://extranet.exemple.fr/connexion", 200, "")),
            Err("notAuthenticated")
        );
        assert_eq!(
            kind(page("https://extranet.exemple.fr/notes", 500, "")),
            Err("network")
        );
    }

    #[test]
    fn builds_a_client_with_cookies() {
        let session = StoredSession {
            base_url: base().to_string(),
            cookies: vec![super::super::session::StoredCookie {
                name: ".AspNet.Cookies".into(),
                value: "abc".into(),
                domain: Some(".extranet.exemple.fr".into()),
                path: Some("/".into()),
                secure: true,
                expires: None,
            }],
            authenticated_at: chrono::Utc::now(),
        };
        let client = ExtranetClient::new(base(), &session).unwrap();
        assert_eq!(client.base().as_str(), "https://extranet.exemple.fr/");
    }
}
