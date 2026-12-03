//! Connexion à l'extranet par SSO Microsoft dans une fenêtre Tauri.
//!
//! 1. Une fenêtre `extranet-login` s'ouvre sur l'URL de l'extranet (réglages) ; l'extranet
//!    redirige vers la connexion Microsoft, l'utilisateur s'y connecte (MFA comprise).
//! 2. À chaque page chargée, on regarde si l'on est revenu sur l'extranet hors d'une page de
//!    connexion ([`is_signed_in_page`]).
//! 3. Si oui, on lit les cookies de la fenêtre pour l'URL de l'extranet
//!    (`WebviewWindow::cookies_for_url`, hors du thread principal : il bloque sous Windows)
//!    puis on vérifie avec reqwest que ces cookies ouvrent bien une session.
//! 4. La fenêtre est fermée ; l'appelant range les cookies dans le coffre de secrets.
//!
//! La fenêtre a son propre dossier de données WebView2 ([`webview_data_dir`]), supprimé à la
//! déconnexion : la session Microsoft de la fenêtre principale n'est pas touchée.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use chrono::Utc;
use tauri::webview::{Cookie, PageLoadEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};
use url::Url;

use super::client::{is_signed_in_page, ExtranetClient};
use super::session::{StoredCookie, StoredSession};
use crate::error::{AppError, AppResult};

/// Libellé de la fenêtre de connexion.
pub const LOGIN_WINDOW: &str = "extranet-login";
/// Délai laissé à l'utilisateur pour se connecter.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(10 * 60);

enum Signal {
    /// Page de l'extranet (hors connexion) chargée.
    Loaded(Url),
    /// Fenêtre fermée par l'utilisateur.
    Closed,
}

/// Dossier de données WebView2 de la fenêtre de connexion.
pub fn webview_data_dir(app: &AppHandle) -> AppResult<PathBuf> {
    Ok(app.path().app_local_data_dir()?.join("extranet-webview"))
}

/// Ouvre la fenêtre de connexion et attend une session valide.
pub async fn sign_in(app: &AppHandle, base: &Url) -> AppResult<StoredSession> {
    if let Some(existing) = app.get_webview_window(LOGIN_WINDOW) {
        let _ = existing.set_focus();
        return Err(AppError::InvalidInput(
            "Une fenêtre de connexion à l'extranet est déjà ouverte.".into(),
        ));
    }
    let (tx, mut rx) = unbounded_channel();
    let load_tx = tx.clone();
    let watched = base.clone();
    let window = WebviewWindowBuilder::new(app, LOGIN_WINDOW, WebviewUrl::External(base.clone()))
        .title("Connexion à l'extranet YNOV")
        .inner_size(520.0, 760.0)
        .center()
        .focused(true)
        .data_directory(webview_data_dir(app)?)
        .on_page_load(move |_window, payload| {
            // Thread principal : on ne fait que signaler, la lecture des cookies se fait ailleurs.
            if payload.event() == PageLoadEvent::Finished
                && is_signed_in_page(&watched, payload.url())
            {
                let _ = load_tx.send(Signal::Loaded(payload.url().clone()));
            }
        })
        .build()?;
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            let _ = tx.send(Signal::Closed);
        }
    });

    let result = wait_for_session(&window, base, &mut rx).await;
    let _ = window.destroy();
    result
}

async fn wait_for_session(
    window: &WebviewWindow,
    base: &Url,
    rx: &mut UnboundedReceiver<Signal>,
) -> AppResult<StoredSession> {
    let deadline = tokio::time::Instant::now() + LOGIN_TIMEOUT;
    loop {
        let signal = tokio::time::timeout_at(deadline, rx.recv())
            .await
            .map_err(|_| {
                AppError::NotAuthenticated(
                    "la connexion à l'extranet n'a pas abouti dans les 10 minutes.".into(),
                )
            })?;
        let url = match signal {
            Some(Signal::Loaded(url)) => url,
            Some(Signal::Closed) | None => {
                return Err(AppError::NotAuthenticated(
                    "connexion à l'extranet annulée (fenêtre fermée).".into(),
                ))
            }
        };
        let cookies = read_cookies(window, base, &url).await?;
        if cookies.is_empty() {
            continue;
        }
        let stored = StoredSession {
            base_url: base.as_str().trim_end_matches('/').to_owned(),
            cookies,
            authenticated_at: Utc::now(),
        };
        // Une page de l'extranet peut s'afficher brièvement avant la redirection vers Microsoft
        // (application monopage) : on ne conclut que si les cookies ouvrent vraiment une session.
        match ExtranetClient::new(base.clone(), &stored)?.get("/").await {
            Ok(_) => return Ok(stored),
            Err(AppError::NotAuthenticated(_)) => {
                log::debug!("extranet : page {url} chargée mais session pas encore ouverte");
            }
            Err(err) => return Err(err),
        }
    }
}

/// Cookies de la fenêtre pour la base de l'extranet et la page atteinte, sans doublons.
async fn read_cookies(
    window: &WebviewWindow,
    base: &Url,
    page: &Url,
) -> AppResult<Vec<StoredCookie>> {
    let window = window.clone();
    let urls = [base.clone(), page.clone()];
    let cookies =
        tauri::async_runtime::spawn_blocking(move || -> tauri::Result<Vec<Cookie<'static>>> {
            let mut all = Vec::new();
            for url in urls {
                all.extend(window.cookies_for_url(url)?);
            }
            Ok(all)
        })
        .await??;
    Ok(to_stored(&cookies))
}

/// Convertit les cookies de la webview, en retirant les doublons (nom, domaine, chemin).
pub fn to_stored(cookies: &[Cookie<'static>]) -> Vec<StoredCookie> {
    let mut seen = HashSet::new();
    cookies
        .iter()
        .filter(|cookie| !cookie.name().is_empty())
        .filter(|cookie| {
            seen.insert((
                cookie.name().to_owned(),
                cookie.domain().map(str::to_owned),
                cookie.path().map(str::to_owned),
            ))
        })
        .map(|cookie| StoredCookie {
            name: cookie.name().to_owned(),
            value: cookie.value().to_owned(),
            domain: cookie.domain().map(str::to_owned),
            path: cookie.path().map(str::to_owned),
            secure: cookie.secure().unwrap_or(false),
            expires: cookie
                .expires_datetime()
                .map(|expires| expires.unix_timestamp()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_and_dedupes_webview_cookies() {
        let parse = |raw: &str| Cookie::parse(raw.to_owned()).unwrap();
        let cookies = vec![
            parse("session=abc; Domain=extranet.exemple.fr; Path=/; Secure; HttpOnly"),
            parse("session=abc; Domain=extranet.exemple.fr; Path=/; Secure; HttpOnly"),
            parse("pref=fr; Path=/; Expires=Wed, 01 Sep 2027 10:00:00 GMT"),
        ];
        let stored = to_stored(&cookies);
        assert_eq!(stored.len(), 2);
        assert_eq!(stored[0].name, "session");
        assert_eq!(stored[0].domain.as_deref(), Some("extranet.exemple.fr"));
        assert!(stored[0].secure);
        assert_eq!(stored[0].expires, None);
        assert_eq!(stored[1].expires, Some(1_819_792_800));
    }
}
