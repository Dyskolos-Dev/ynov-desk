//! Sites intégrés : l'extranet YNOV et la page Hyperplanning des notes, affichés tels quels
//! dans la zone de contenu de la fenêtre principale.
//!
//! - Chaque site est une **webview enfant** de la fenêtre principale (`Window::add_child`,
//!   fonctionnalité `unstable` de Tauri ; une iframe ne marche pas : Microsoft et ces sites
//!   refusent d'être encadrés). Elle est créée au premier affichage puis **jamais détruite** :
//!   masquer un site le cache, sa page et sa session restent en place.
//! - L'interface (`PortalView.svelte`) mesure la zone réservée au site et la transmet en pixels
//!   logiques ([`PortalBounds`]) ; la webview se place au-dessus du HTML de la fenêtre.
//! - Les deux sites partagent un dossier de données WebView2 persistant ([`webview_data_dir`],
//!   celui de l'ancienne fenêtre de connexion à l'extranet, donc une connexion existante est
//!   reprise) : la session Microsoft survit aux redémarrages et sert aux deux sites.
//! - Pages demandées dans une nouvelle fenêtre : même site ou connexion Microsoft → dans la
//!   même webview, sinon dans le navigateur par défaut ([`links`]). Aucune fenêtre n'est créée.
//! - Fenêtre réduite dans la zone de notification : les sites sont masqués ([`suspend`]) puis
//!   réaffichés à la réouverture ([`resume`]).
//! - Page de connexion YNOV (`sso.ynov.com`) : si un compte YNOV est enregistré dans les
//!   paramètres, l'adresse e-mail et le mot de passe y sont saisis automatiquement ([`sso`]).
//!
//! Les pages des sites sont distantes : elles n'ont accès à aucune commande de Ynov Desk (les
//! capacités de `capabilities/default.json` ne s'appliquent qu'aux pages de l'application).
//!
//! Attention : dès qu'un site est affiché, `get_webview_window("main")` renvoie `None` (la
//! fenêtre a plusieurs webviews) ; utiliser `get_window(MAIN_WINDOW)`.

pub mod commands;
pub mod links;
pub mod sso;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use tauri::webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Rect, Runtime, Webview, WebviewUrl,
};
use tauri_plugin_opener::OpenerExt;
use url::Url;

use self::links::NewWindowTarget;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{PortalBounds, PortalKind, PortalPageLoad, Settings};
use crate::settings::SettingsState;
use crate::{secrets, MAIN_WINDOW};

/// Événement émis au début et à la fin du chargement d'une page (charge utile :
/// [`PortalPageLoad`]).
pub const PAGE_LOAD_EVENT: &str = "portal-page-load";

/// Tous les sites intégrés.
pub const ALL: [PortalKind; 2] = [PortalKind::Extranet, PortalKind::Hyperplanning];

/// Dossier de données WebView2 des sites, dans le dossier local de l'application. C'est celui
/// de l'ancienne fenêtre de connexion à l'extranet : une connexion déjà faite est reprise.
const DATA_DIR_NAME: &str = "extranet-webview";

/// Coordonnée maximale acceptée (pixels logiques) : au-delà, la zone est forcément fausse.
const MAX_COORDINATE: f64 = 100_000.0;

impl PortalKind {
    /// Libellé de la webview du site.
    pub fn label(self) -> &'static str {
        match self {
            PortalKind::Extranet => "portal-extranet",
            PortalKind::Hyperplanning => "portal-hyperplanning",
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            PortalKind::Extranet => "l'extranet",
            PortalKind::Hyperplanning => "la page Hyperplanning",
        }
    }
}

/// Dossier de données WebView2 partagé par les sites intégrés (cookies, session Microsoft…).
pub fn webview_data_dir<R: Runtime>(app: &AppHandle<R>) -> AppResult<PathBuf> {
    Ok(app.path().app_local_data_dir()?.join(DATA_DIR_NAME))
}

/// Page d'accueil d'un site d'après les réglages.
pub fn home_url(kind: PortalKind, settings: &Settings) -> AppResult<Url> {
    let raw = match kind {
        PortalKind::Extranet => Some(settings.extranet_base_url.as_str()),
        PortalKind::Hyperplanning => settings.hyperplanning_url.as_deref(),
    }
    .map(str::trim)
    .filter(|raw| !raw.is_empty());
    let Some(raw) = raw else {
        return Err(AppError::InvalidInput(
            "Renseignez d'abord l'adresse de votre page Hyperplanning.".into(),
        ));
    };
    match Url::parse(raw) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => Ok(url),
        _ => Err(AppError::InvalidInput(format!(
            "L'adresse de {} n'est pas valide : corrigez-la dans les paramètres.",
            kind.display_name()
        ))),
    }
}

/// Zone de l'interface convertie pour Tauri, après vérification.
pub fn to_rect(bounds: PortalBounds) -> AppResult<Rect> {
    let PortalBounds {
        x,
        y,
        width,
        height,
    } = bounds;
    let finite = [x, y, width, height]
        .iter()
        .all(|value| value.is_finite() && value.abs() <= MAX_COORDINATE);
    if !finite || width < 0.0 || height < 0.0 {
        return Err(AppError::InvalidInput(format!(
            "zone d'affichage invalide : {bounds:?}"
        )));
    }
    Ok(Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(width, height).into(),
    })
}

// ---------------------------------------------------------------------------
// État
// ---------------------------------------------------------------------------

/// État des sites intégrés, partagé dans l'état Tauri.
#[derive(Default)]
pub struct PortalState {
    /// Une commande à la fois (la création d'une webview prend du temps).
    command_lock: tokio::sync::Mutex<()>,
    inner: Mutex<Inner>,
    /// Connexions YNOV en cours (remplissage automatique, voir [`sso`]).
    sso: Mutex<sso::SsoFlows>,
}

#[derive(Default)]
struct Inner {
    /// Page d'accueil chargée par chaque site déjà créé.
    homes: HashMap<PortalKind, Url>,
    /// Sites que l'interface affiche en ce moment.
    shown: HashSet<PortalKind>,
    /// Fenêtre principale réduite dans la zone de notification.
    suspended: bool,
}

impl PortalState {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn sso(&self) -> MutexGuard<'_, sso::SsoFlows> {
        self.sso
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn home(&self, kind: PortalKind) -> Option<Url> {
        self.inner().homes.get(&kind).cloned()
    }

    fn set_home(&self, kind: PortalKind, home: Url) {
        self.inner().homes.insert(kind, home);
    }

    /// Note que l'interface affiche (ou non) le site ; renvoie `true` si la fenêtre est
    /// réduite dans la zone de notification.
    fn set_shown(&self, kind: PortalKind, shown: bool) -> bool {
        let mut inner = self.inner();
        if shown {
            inner.shown.insert(kind);
        } else {
            inner.shown.remove(&kind);
        }
        inner.suspended
    }

    fn set_suspended(&self, suspended: bool) -> Vec<PortalKind> {
        let mut inner = self.inner();
        inner.suspended = suspended;
        inner.shown.iter().copied().collect()
    }
}

/// Initialisation au démarrage, appelée par `lib.rs`.
pub fn init(app: &AppHandle) -> AppResult<()> {
    app.manage(PortalState::default());
    forget_legacy_extranet_session(app);
    Ok(())
}

fn webview<R: Runtime>(app: &AppHandle<R>, kind: PortalKind) -> Option<Webview<R>> {
    app.get_webview(kind.label())
}

// ---------------------------------------------------------------------------
// Commandes (corps)
// ---------------------------------------------------------------------------

/// Affiche le site dans `bounds`, en créant sa webview au premier appel. Si son adresse a
/// changé dans les réglages, la nouvelle page d'accueil est chargée.
pub async fn show(app: &AppHandle, kind: PortalKind, bounds: PortalBounds) -> AppResult<()> {
    let rect = to_rect(bounds)?;
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    let home = home_url(kind, &app.state::<SettingsState>().get())?;

    let webview = match webview(app, kind) {
        Some(webview) => {
            webview.set_bounds(rect)?;
            if state.home(kind).as_ref() != Some(&home) {
                webview.navigate(home.clone())?;
                state.set_home(kind, home);
            }
            webview
        }
        None => {
            let webview = create(app, kind, &home, rect).await?;
            state.set_home(kind, home);
            webview
        }
    };
    if state.set_shown(kind, true) {
        webview.hide()?;
    } else {
        webview.show()?;
    }
    Ok(())
}

/// Déplace ou redimensionne le site (sans effet s'il n'a pas encore été affiché).
pub async fn set_bounds(app: &AppHandle, kind: PortalKind, bounds: PortalBounds) -> AppResult<()> {
    let rect = to_rect(bounds)?;
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    if let Some(webview) = webview(app, kind) {
        webview.set_bounds(rect)?;
    }
    Ok(())
}

/// Masque le site sans le fermer : page, historique et session sont gardés.
pub async fn hide(app: &AppHandle, kind: PortalKind) -> AppResult<()> {
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    state.set_shown(kind, false);
    if let Some(webview) = webview(app, kind) {
        webview.hide()?;
    }
    Ok(())
}

/// Recharge la page affichée.
pub async fn reload(app: &AppHandle, kind: PortalKind) -> AppResult<()> {
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    if let Some(webview) = webview(app, kind) {
        webview.reload()?;
    }
    Ok(())
}

/// Revient à la page d'accueil du site (adresse des réglages).
pub async fn navigate_home(app: &AppHandle, kind: PortalKind) -> AppResult<()> {
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    let home = home_url(kind, &app.state::<SettingsState>().get())?;
    if let Some(webview) = webview(app, kind) {
        webview.navigate(home.clone())?;
        state.set_home(kind, home);
    }
    Ok(())
}

/// Ouvre la page affichée (ou, à défaut, la page d'accueil) dans le navigateur par défaut.
pub async fn open_external(app: &AppHandle, kind: PortalKind) -> AppResult<()> {
    let current = match webview(app, kind) {
        // `url()` attend une réponse du thread principal : hors du runtime async.
        Some(webview) => tauri::async_runtime::spawn_blocking(move || webview.url().ok()).await?,
        None => None,
    };
    let url = match current.filter(|url| matches!(url.scheme(), "http" | "https")) {
        Some(url) => url,
        None => home_url(kind, &app.state::<SettingsState>().get())?,
    };
    open_in_browser(app, &url)
}

// ---------------------------------------------------------------------------
// Fenêtre principale réduite dans la zone de notification
// ---------------------------------------------------------------------------

/// Masque tous les sites (fenêtre principale réduite dans la zone de notification).
pub fn suspend<R: Runtime>(app: &AppHandle<R>) {
    let Some(state) = app.try_state::<PortalState>() else {
        return;
    };
    state.set_suspended(true);
    for kind in ALL {
        if let Some(webview) = webview(app, kind) {
            if let Err(err) = webview.hide() {
                log::warn!("site intégré {kind:?} non masqué : {err}");
            }
        }
    }
}

/// Réaffiche les sites que l'interface montrait avant [`suspend`].
pub fn resume<R: Runtime>(app: &AppHandle<R>) {
    let Some(state) = app.try_state::<PortalState>() else {
        return;
    };
    for kind in state.set_suspended(false) {
        if let Some(webview) = webview(app, kind) {
            if let Err(err) = webview.show() {
                log::warn!("site intégré {kind:?} non réaffiché : {err}");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Création de la webview
// ---------------------------------------------------------------------------

async fn create(app: &AppHandle, kind: PortalKind, home: &Url, rect: Rect) -> AppResult<Webview> {
    let window = app.get_window(MAIN_WINDOW).ok_or_else(|| {
        AppError::Internal("fenêtre principale introuvable pour le site intégré".into())
    })?;
    let builder = builder(app, kind, home)?;
    let Rect { position, size } = rect;
    // `add_child` attend la création de la webview sur le thread principal : hors du runtime
    // async pour ne pas bloquer ses tâches.
    let webview =
        tauri::async_runtime::spawn_blocking(move || window.add_child(builder, position, size))
            .await??;
    log::info!("site intégré {kind:?} créé ({home})");
    Ok(webview)
}

fn builder(app: &AppHandle, kind: PortalKind, home: &Url) -> AppResult<WebviewBuilder<tauri::Wry>> {
    let popup_app = app.clone();
    let load_app = app.clone();
    Ok(
        WebviewBuilder::new(kind.label(), WebviewUrl::External(home.clone()))
            .data_directory(webview_data_dir(app)?)
            .focused(false)
            .on_new_window(move |url, _features| {
                open_new_window_request(&popup_app, kind, url);
                NewWindowResponse::Deny
            })
            .on_page_load(move |webview, payload| {
                sso::on_page_load(&load_app, webview, kind, payload.event(), payload.url());
                let event = PortalPageLoad {
                    kind,
                    url: payload.url().to_string(),
                    loading: payload.event() == PageLoadEvent::Started,
                };
                if let Err(err) = load_app.emit(PAGE_LOAD_EVENT, event) {
                    log::warn!("émission de {PAGE_LOAD_EVENT} impossible : {err}");
                }
            }),
    )
}

/// Demande de nouvelle fenêtre (refusée) : la page s'ouvre dans la même webview ou dans le
/// navigateur, selon [`links::new_window_target`].
fn open_new_window_request(app: &AppHandle, kind: PortalKind, url: Url) {
    let app = app.clone();
    // Appelé pendant un événement WebView2, sur le thread principal : on agit ensuite, ailleurs
    // (`url()` attend une réponse du thread principal).
    tauri::async_runtime::spawn_blocking(move || {
        let Some(webview) = webview(&app, kind) else {
            return;
        };
        let home = app.state::<PortalState>().home(kind);
        let current = webview.url().ok();
        let sites: Vec<&Url> = home.iter().chain(current.iter()).collect();
        let result = match links::new_window_target(&url, &sites) {
            NewWindowTarget::SameView => webview.navigate(url.clone()).map_err(AppError::from),
            NewWindowTarget::Browser => open_in_browser(&app, &url),
            NewWindowTarget::Ignore => {
                log::debug!("site intégré {kind:?} : nouvelle fenêtre ignorée ({url})");
                Ok(())
            }
        };
        if let Err(err) = result {
            log::warn!("site intégré {kind:?} : ouverture de {url} impossible : {err}");
        }
    });
}

fn open_in_browser<R: Runtime>(app: &AppHandle<R>, url: &Url) -> AppResult<()> {
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|err| {
            AppError::Internal(format!("ouverture dans le navigateur impossible : {err}"))
        })
}

// ---------------------------------------------------------------------------
// Ancienne session de l'extranet
// ---------------------------------------------------------------------------

/// Clé de l'ancienne session de l'extranet : secret découpé en morceaux (`extranet.session`,
/// `extranet.session.0`…) et résumé dans la table `kv`.
const LEGACY_SESSION_KEY: &str = "extranet.session";
/// Préfixe des anciennes données de l'extranet dans la table `cache`.
const LEGACY_CACHE_PREFIX: &str = "extranet:";
/// Nombre maximal de morceaux de l'ancien secret.
const LEGACY_MAX_CHUNKS: usize = 64;

/// La version 0.1.0 lisait l'extranet avec ses propres cookies (coffre de secrets) et gardait
/// un résumé de session et des données en cache : plus utilisés, ils sont effacés. La session
/// des sites intégrés, elle, vit dans le dossier WebView2 et n'est pas touchée.
fn forget_legacy_extranet_session(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(err) = purge_legacy_extranet_session(&app) {
            log::warn!("ancienne session de l'extranet non effacée : {err}");
        }
    });
}

fn purge_legacy_extranet_session(app: &AppHandle) -> AppResult<()> {
    if let Some(count) = secrets::get(LEGACY_SESSION_KEY)? {
        let count = count.parse::<usize>().unwrap_or(0).min(LEGACY_MAX_CHUNKS);
        for index in 0..count {
            secrets::delete(&format!("{LEGACY_SESSION_KEY}.{index}"))?;
        }
        secrets::delete(LEGACY_SESSION_KEY)?;
        log::info!("ancienne session de l'extranet effacée du coffre de secrets");
    }
    let db = app.state::<Db>();
    db.kv_delete(LEGACY_SESSION_KEY)?;
    db.cache_invalidate_prefix(LEGACY_CACHE_PREFIX)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(x: f64, y: f64, width: f64, height: f64) -> PortalBounds {
        PortalBounds {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn labels_are_distinct_and_prefixed() {
        assert_eq!(PortalKind::Extranet.label(), "portal-extranet");
        assert_eq!(PortalKind::Hyperplanning.label(), "portal-hyperplanning");
    }

    #[test]
    fn home_urls_come_from_settings() {
        let mut settings = Settings::default();
        assert_eq!(
            home_url(PortalKind::Extranet, &settings).unwrap().as_str(),
            "https://extranet.ynov.com/"
        );
        assert_eq!(
            home_url(PortalKind::Hyperplanning, &settings)
                .unwrap_err()
                .kind(),
            "invalidInput"
        );

        settings.hyperplanning_url = Some("https://hp.exemple.fr/hp/etudiant?id=1".into());
        assert_eq!(
            home_url(PortalKind::Hyperplanning, &settings)
                .unwrap()
                .as_str(),
            "https://hp.exemple.fr/hp/etudiant?id=1"
        );

        settings.hyperplanning_url = Some("javascript:alert(1)".into());
        assert!(home_url(PortalKind::Hyperplanning, &settings).is_err());
    }

    #[test]
    fn bounds_are_validated() {
        let rect = to_rect(bounds(240.0, 96.5, 960.0, 640.0)).unwrap();
        assert_eq!(
            rect.position,
            tauri::Position::Logical(LogicalPosition::new(240.0, 96.5))
        );
        assert_eq!(
            rect.size,
            tauri::Size::Logical(LogicalSize::new(960.0, 640.0))
        );
        assert!(to_rect(bounds(0.0, 0.0, 0.0, 0.0)).is_ok());
        for invalid in [
            bounds(f64::NAN, 0.0, 10.0, 10.0),
            bounds(0.0, 0.0, f64::INFINITY, 10.0),
            bounds(0.0, 0.0, -1.0, 10.0),
            bounds(0.0, 0.0, 10.0, 1e9),
        ] {
            assert_eq!(to_rect(invalid).unwrap_err().kind(), "invalidInput");
        }
    }

    #[test]
    fn state_tracks_shown_portals_across_suspension() {
        let state = PortalState::default();
        assert!(!state.set_shown(PortalKind::Extranet, true));
        assert_eq!(state.set_suspended(true), vec![PortalKind::Extranet]);
        // Pendant la suspension, un site demandé reste caché.
        assert!(state.set_shown(PortalKind::Hyperplanning, true));
        assert!(state.set_shown(PortalKind::Extranet, false));
        assert_eq!(state.set_suspended(false), vec![PortalKind::Hyperplanning]);

        let home = Url::parse("https://extranet.ynov.com/").unwrap();
        assert_eq!(state.home(PortalKind::Extranet), None);
        state.set_home(PortalKind::Extranet, home.clone());
        assert_eq!(state.home(PortalKind::Extranet), Some(home));
    }
}
