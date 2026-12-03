//! Connexion SSO à Moodle par le parcours de l'application mobile.
//!
//! 1. `tool_mobile_get_public_config` vérifie que le site accepte l'application (service Web
//!    mobile actif, connexion par navigateur) et donne `wwwroot`.
//! 2. Une fenêtre « Connexion Moodle » ouvre `admin/tool/mobile/launch.php` : l'utilisateur s'y
//!    connecte comme dans son navigateur (CAS, Microsoft…).
//! 3. Moodle redirige vers `ynovdesk://token=…` : la navigation est interceptée (et annulée),
//!    la fenêtre fermée, la signature `md5(wwwroot . passport)` vérifiée.
//! 4. `core_webservice_get_site_info` identifie l'utilisateur ; le jeton va dans le coffre de
//!    secrets, la session dans la base.
//!
//! La connexion par `login/token.php` (identifiant + mot de passe) n'est pas proposée : elle
//! ne fonctionne pas avec un SSO.

use std::time::Duration;

use chrono::Utc;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tokio::sync::mpsc;
use url::Url;

use super::store::{self, StoredToken};
use super::token::{self, Navigation};
use crate::error::{AppError, AppResult};
use crate::models::Session;
use crate::moodle::client::{self, MoodleClient};
use crate::moodle::{api, mapping};
use crate::settings::SettingsState;

/// Libellé de la fenêtre de connexion.
pub const LOGIN_WINDOW_LABEL: &str = "moodle-login";
const LOGIN_WINDOW_TITLE: &str = "Connexion Moodle";
/// Au-delà, la tentative est abandonnée et la fenêtre fermée.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// Ouvre la fenêtre de connexion, attend le jeton et enregistre la session.
pub async fn login(app: &AppHandle) -> AppResult<Session> {
    let base_url = app.state::<SettingsState>().get().moodle_base_url;
    let http = crate::moodle::http_client(app)?;

    let config = match client::public_config(&http, &base_url).await {
        Ok(config) => {
            config.ensure_sso_login_possible()?;
            Some(config)
        }
        Err(err @ AppError::Network(_)) => return Err(err),
        Err(err) => {
            // Moodle trop ancien ou appel refusé : `launch.php` dira lui-même s'il refuse.
            log::warn!("configuration publique de Moodle indisponible : {err}");
            None
        }
    };

    let passport = token::new_passport();
    let payload = wait_for_token(app, token::launch_url(&base_url, &passport)?).await?;
    let launch = token::parse_launch_payload(&payload)?;

    let mut verified = std::iter::once(base_url.as_str())
        .chain(config.as_ref().map(|config| config.wwwroot.as_str()))
        .filter(|root| !root.is_empty())
        .any(|root| launch.is_signed_for(root, &passport));

    let client = MoodleClient::new(http, &base_url, &launch.token);
    let info = api::site_info(&client).await?;
    if !verified {
        // `wwwroot` peut différer de l'adresse saisie (www, chemin…) : Moodle le renvoie ici.
        verified = launch.is_signed_for(&info.siteurl, &passport);
    }
    if !verified {
        return Err(AppError::NotAuthenticated(
            "la réponse de Moodle ne correspond pas à cette demande de connexion. Réessayez."
                .into(),
        ));
    }

    let session = mapping::session_from_site_info(&info, &base_url, Utc::now());
    store::save(
        app,
        &session,
        &StoredToken {
            site_url: base_url,
            token: launch.token,
            private_token: launch.private_token,
        },
    )?;
    crate::moodle::on_login(app, &session);
    log::info!("connecté à Moodle ({})", session.site_url);
    Ok(session)
}

enum Signal {
    Token(String),
    Closed,
}

/// Ouvre la fenêtre de connexion sur `launch_url` et renvoie la charge utile du jeton.
async fn wait_for_token(app: &AppHandle, launch_url: Url) -> AppResult<String> {
    if let Some(existing) = app.get_webview_window(LOGIN_WINDOW_LABEL) {
        let _ = existing.unminimize();
        let _ = existing.set_focus();
        return Err(AppError::InvalidInput(
            "Une connexion à Moodle est déjà en cours dans la fenêtre « Connexion Moodle ».".into(),
        ));
    }

    let (sender, mut receiver) = mpsc::unbounded_channel::<Signal>();
    let navigation_sender = sender.clone();
    let window =
        WebviewWindowBuilder::new(app, LOGIN_WINDOW_LABEL, WebviewUrl::External(launch_url))
            .title(LOGIN_WINDOW_TITLE)
            .inner_size(520.0, 720.0)
            .min_inner_size(380.0, 480.0)
            .center()
            .focused(true)
            .on_navigation(move |url| match token::classify_navigation(url) {
                Navigation::Allow => true,
                Navigation::Token(payload) => {
                    let _ = navigation_sender.send(Signal::Token(payload));
                    false
                }
                Navigation::Block => {
                    // Pas l'URL complète dans les journaux : elle peut contenir des secrets.
                    log::info!(
                        "fenêtre de connexion Moodle : lien « {}:// » bloqué",
                        url.scheme()
                    );
                    false
                }
            })
            .build()?;
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            let _ = sender.send(Signal::Closed);
        }
    });

    let outcome = tokio::time::timeout(LOGIN_TIMEOUT, receiver.recv()).await;
    // Déjà fermée si l'utilisateur l'a fait lui-même : l'erreur éventuelle est sans objet.
    let _ = window.close();
    match outcome {
        Ok(Some(Signal::Token(payload))) => Ok(payload),
        Ok(Some(Signal::Closed) | None) => Err(AppError::NotAuthenticated(
            "connexion à Moodle annulée (fenêtre fermée).".into(),
        )),
        Err(_) => Err(AppError::NotAuthenticated(
            "délai de connexion à Moodle dépassé, réessayez.".into(),
        )),
    }
}
