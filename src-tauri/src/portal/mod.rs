//! Sites intégrés : l'extranet YNOV, la page Hyperplanning des notes, la messagerie Outlook,
//! Teams, OneDrive et les sites ajoutés par l'utilisateur, affichés tels quels dans la zone de
//! contenu de la fenêtre principale.
//!
//! - Chaque site a un identifiant ([`SiteId`]) : celui d'un site préréglé
//!   (`models::PRESET_SITES`) ou `custom-<aléatoire>` pour un site ajouté
//!   (`Settings::custom_sites`). Sa webview s'appelle `portal-<id>` ([`label`]) : l'extranet et
//!   Hyperplanning gardent le libellé qu'ils avaient avant les autres sites.
//! - Chaque site est une **webview enfant** de la fenêtre principale (`Window::add_child`,
//!   fonctionnalité `unstable` de Tauri ; une iframe ne marche pas : Microsoft et ces sites
//!   refusent d'être encadrés). Elle est créée au premier affichage, jamais avant (un site jamais
//!   ouvert ne coûte rien), puis **jamais détruite** : masquer un site le cache, sa page et sa
//!   session restent en place. Seule la suppression d'un site ajouté détruit sa webview
//!   ([`forget_removed_sites`]). Exception : avec un compte YNOV enregistré, Messagerie et Teams
//!   sont créés masqués peu après le lancement ([`preload`]) pour compter leurs messages non lus
//!   ([`unread`], qui détaille ce choix et son coût mémoire).
//! - L'interface (`PortalView.svelte`) mesure la zone réservée au site et la transmet en pixels
//!   logiques ([`PortalBounds`]) ; la webview se place au-dessus du HTML de la fenêtre.
//! - Tous les sites partagent un dossier de données WebView2 persistant ([`webview_data_dir`],
//!   celui de l'ancienne fenêtre de connexion à l'extranet, donc une connexion existante est
//!   reprise) : la session Microsoft survit aux redémarrages et sert à tous les sites.
//! - Pages demandées dans une nouvelle fenêtre : même site ou connexion Microsoft → dans la
//!   même webview, sinon dans le navigateur par défaut ([`links`]). Aucune fenêtre n'est créée.
//! - Fenêtre réduite dans la zone de notification : les sites sont masqués ([`suspend`]) puis
//!   réaffichés à la réouverture ([`resume`]).
//! - Page de connexion YNOV (`sso.ynov.com`) : si un compte YNOV est enregistré dans les
//!   paramètres, l'adresse e-mail et le mot de passe y sont saisis automatiquement, quel que soit
//!   le site qui y mène. La connexion Microsoft (`login.microsoftonline.com`) de Messagerie,
//!   Teams et OneDrive l'est aussi avec le même compte ([`sso`]).
//! - Messagerie et Teams : leur nombre de messages non lus est lu dans la page (titre, dossier
//!   Boîte de réception), affiché sur leur rubrique et sur l'icône de la barre des tâches
//!   ([`unread`], [`badge`]).
//! - Hyperplanning : ses notes sont lues dans la page (données déjà déchiffrées par
//!   l'application Hyperplanning), dans sa webview, au besoin créée masquée ([`load_hidden`]) :
//!   voir `crate::hyperplanning`.
//!
//! Les pages des sites sont distantes : elles n'ont accès à aucune commande de Ynov Desktop (les
//! capacités de `capabilities/default.json` ne s'appliquent qu'aux pages de l'application).
//!
//! Attention : dès qu'un site est affiché, `get_webview_window("main")` renvoie `None` (la
//! fenêtre a plusieurs webviews) ; utiliser `get_window(MAIN_WINDOW)`.

pub mod badge;
pub mod commands;
pub mod links;
pub mod sso;
pub mod unread;

use std::collections::{BTreeMap, HashMap, HashSet};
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
use crate::models::{
    preset_site, uses_site_urls, CustomSite, PortalBounds, PortalPageLoad, Settings, SiteId,
    EXTRANET_SITE, HYPERPLANNING_SITE,
};
use crate::settings::SettingsState;
use crate::{secrets, MAIN_WINDOW};

/// Événement émis au début et à la fin du chargement d'une page (charge utile :
/// [`PortalPageLoad`]).
pub const PAGE_LOAD_EVENT: &str = "portal-page-load";

/// Préfixe du libellé des webviews des sites.
const LABEL_PREFIX: &str = "portal-";

/// Dossier de données WebView2 des sites, dans le dossier local de l'application. C'est celui
/// de l'ancienne fenêtre de connexion à l'extranet : une connexion déjà faite est reprise.
const DATA_DIR_NAME: &str = "extranet-webview";

/// Coordonnée maximale acceptée (pixels logiques) : au-delà, la zone est forcément fausse.
const MAX_COORDINATE: f64 = 100_000.0;

/// Zone d'un site créé masqué ([`preload`]), en pixels logiques : hors de la fenêtre (rien ne
/// s'affiche avant qu'il soit masqué), à une taille de bureau pour que la page prenne sa mise en
/// page complète (la liste des dossiers d'Outlook, où se lit le nombre de non-lus).
const PRELOAD_BOUNDS: PortalBounds = PortalBounds {
    x: -20_000.0,
    y: -20_000.0,
    width: 1280.0,
    height: 800.0,
};
// Entièrement hors de la fenêtre.
const _: () = assert!(
    PRELOAD_BOUNDS.x + PRELOAD_BOUNDS.width < 0.0 && PRELOAD_BOUNDS.y + PRELOAD_BOUNDS.height < 0.0
);

/// Libellé de la webview du site : `portal-<id>`.
pub fn label(site: &SiteId) -> String {
    format!("{LABEL_PREFIX}{site}")
}

/// Identifiant reçu de l'interface, vérifié.
pub fn parse_site(raw: &str) -> AppResult<SiteId> {
    SiteId::parse(raw)
        .ok_or_else(|| AppError::InvalidInput(format!("identifiant de site invalide : {raw:?}")))
}

fn custom_site<'a>(settings: &'a Settings, id: &str) -> Option<&'a CustomSite> {
    settings.custom_sites.iter().find(|site| site.id == id)
}

/// Nom du site dans les messages : « l'extranet », « Teams », « « Wiki » »…
fn display_name(site: &SiteId, settings: &Settings) -> String {
    if let Some(preset) = preset_site(site.as_str()) {
        return preset.name.to_owned();
    }
    match custom_site(settings, site.as_str()) {
        Some(custom) => format!("« {} »", custom.name),
        None => "ce site".to_owned(),
    }
}

/// Dossier de données WebView2 partagé par les sites intégrés (cookies, session Microsoft…).
pub fn webview_data_dir<R: Runtime>(app: &AppHandle<R>) -> AppResult<PathBuf> {
    Ok(app.path().app_local_data_dir()?.join(DATA_DIR_NAME))
}

/// Page d'accueil d'un site d'après les réglages : adresse de l'extranet ou d'Hyperplanning,
/// adresse choisie pour un site préréglé (sinon celle par défaut), ou adresse d'un site ajouté.
pub fn home_url(site: &SiteId, settings: &Settings) -> AppResult<Url> {
    let id = site.as_str();
    let raw = match id {
        EXTRANET_SITE => Some(settings.extranet_base_url.as_str()),
        HYPERPLANNING_SITE => settings.hyperplanning_url.as_deref(),
        _ if uses_site_urls(id) => settings
            .site_urls
            .get(id)
            .map(String::as_str)
            .or_else(|| preset_site(id).and_then(|preset| preset.default_url)),
        _ => match custom_site(settings, id) {
            Some(custom) => Some(custom.url.as_str()),
            None => {
                return Err(AppError::InvalidInput(
                    "Ce site n'existe plus : il a été supprimé dans les paramètres.".into(),
                ))
            }
        },
    }
    .map(str::trim)
    .filter(|raw| !raw.is_empty());
    let Some(raw) = raw else {
        return Err(AppError::InvalidInput(format!(
            "Renseignez d'abord l'adresse de {}.",
            display_name(site, settings)
        )));
    };
    match Url::parse(raw) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => Ok(url),
        _ => Err(AppError::InvalidInput(format!(
            "L'adresse de {} n'est pas valide : corrigez-la dans les paramètres.",
            display_name(site, settings)
        ))),
    }
}

/// Sites ajoutés présents dans `previous` et absents de `next` (supprimés).
pub fn removed_sites(previous: &Settings, next: &Settings) -> Vec<SiteId> {
    previous
        .custom_sites
        .iter()
        .filter(|old| custom_site(next, &old.id).is_none())
        .filter_map(|old| SiteId::parse(&old.id))
        .collect()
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
    /// Connexions YNOV et Microsoft en cours (remplissage automatique, voir [`sso`]).
    sso: Mutex<sso::SsoFlows>,
}

#[derive(Default)]
struct Inner {
    /// Page d'accueil chargée par chaque site déjà créé.
    homes: HashMap<SiteId, Url>,
    /// Sites que l'interface affiche en ce moment.
    shown: HashSet<SiteId>,
    /// Fenêtre principale réduite dans la zone de notification.
    suspended: bool,
    /// Messages non lus par site, absents à 0 (voir [`unread`]).
    unread: BTreeMap<SiteId, u32>,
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

    fn home(&self, site: &SiteId) -> Option<Url> {
        self.inner().homes.get(site).cloned()
    }

    fn set_home(&self, site: &SiteId, home: Url) {
        self.inner().homes.insert(site.clone(), home);
    }

    /// Note que l'interface affiche (ou non) le site ; renvoie `true` si la fenêtre est
    /// réduite dans la zone de notification.
    fn set_shown(&self, site: &SiteId, shown: bool) -> bool {
        let mut inner = self.inner();
        if shown {
            inner.shown.insert(site.clone());
        } else {
            inner.shown.remove(site);
        }
        inner.suspended
    }

    /// `true` si l'interface affiche le site (même fenêtre réduite dans la zone de notification :
    /// l'étudiant le retrouvera tel qu'il l'a laissé).
    pub fn is_shown(&self, site: &SiteId) -> bool {
        self.inner().shown.contains(site)
    }

    /// Note qu'aucun site n'est affiché.
    fn clear_shown(&self) {
        self.inner().shown.clear();
    }

    /// Renvoie les sites affichés, dans l'ordre de leur identifiant.
    fn set_suspended(&self, suspended: bool) -> Vec<SiteId> {
        let mut inner = self.inner();
        inner.suspended = suspended;
        let mut shown: Vec<SiteId> = inner.shown.iter().cloned().collect();
        shown.sort();
        shown
    }

    /// Oublie un site supprimé : page d'accueil, affichage et connexion YNOV en cours.
    fn forget(&self, site: &SiteId) {
        {
            let mut inner = self.inner();
            inner.homes.remove(site);
            inner.shown.remove(site);
        }
        self.sso().forget(site);
    }
}

/// Initialisation au démarrage, appelée par `lib.rs`.
pub fn init(app: &AppHandle) -> AppResult<()> {
    app.manage(PortalState::default());
    forget_legacy_extranet_session(app);
    unread::start(app);
    Ok(())
}

pub(crate) fn webview<R: Runtime>(app: &AppHandle<R>, site: &SiteId) -> Option<Webview<R>> {
    app.get_webview(&label(site))
}

/// Webviews de tous les sites déjà créés.
fn site_webviews<R: Runtime>(app: &AppHandle<R>) -> Vec<Webview<R>> {
    app.webviews()
        .into_values()
        .filter(|webview| webview.label().starts_with(LABEL_PREFIX))
        .collect()
}

// ---------------------------------------------------------------------------
// Commandes (corps)
// ---------------------------------------------------------------------------

/// Affiche le site dans `bounds`, en créant sa webview au premier appel. Si son adresse a
/// changé dans les réglages, la nouvelle page d'accueil est chargée.
pub async fn show(app: &AppHandle, site: &SiteId, bounds: PortalBounds) -> AppResult<()> {
    let rect = to_rect(bounds)?;
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    let home = home_url(site, &app.state::<SettingsState>().get())?;

    let webview = match webview(app, site) {
        Some(webview) => {
            webview.set_bounds(rect)?;
            if state.home(site).as_ref() != Some(&home) {
                webview.navigate(home.clone())?;
                state.set_home(site, home);
            }
            webview
        }
        None => {
            let webview = create(app, site, &home, rect).await?;
            state.set_home(site, home);
            webview
        }
    };
    if state.set_shown(site, true) {
        webview.hide()?;
    } else {
        webview.show()?;
    }
    Ok(())
}

/// Crée la webview du site, masquée, s'il n'a pas encore été créé : la page se charge (et se
/// connecte, voir [`sso`]) sans être montrée. Utilisé par [`unread`] pour Messagerie et Teams.
pub async fn preload(app: &AppHandle, site: &SiteId) -> AppResult<()> {
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    if webview(app, site).is_some() {
        return Ok(());
    }
    let home = home_url(site, &app.state::<SettingsState>().get())?;
    let webview = create(app, site, &home, to_rect(PRELOAD_BOUNDS)?).await?;
    state.set_home(site, home);
    webview.hide()?;
    log::info!("site intégré {site} créé masqué (messages non lus)");
    Ok(())
}

/// Effet de [`load_hidden`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiddenLoad {
    /// Webview créée masquée, sur la page d'accueil du site.
    Created,
    /// Webview masquée rechargée sur la page d'accueil du site.
    Reloaded,
    /// Site affiché par l'interface : laissé tel quel (l'étudiant s'en sert).
    Shown,
}

/// Charge la page d'accueil du site dans sa webview sans l'afficher : la crée masquée si elle
/// n'existe pas, la recharge si elle est masquée, et n'y touche pas si l'interface l'affiche.
/// Utilisé pour lire les notes d'Hyperplanning (`crate::hyperplanning`).
pub async fn load_hidden(app: &AppHandle, site: &SiteId) -> AppResult<HiddenLoad> {
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    let home = home_url(site, &app.state::<SettingsState>().get())?;
    match webview(app, site) {
        Some(_) if state.is_shown(site) => Ok(HiddenLoad::Shown),
        Some(webview) => {
            webview.navigate(home.clone())?;
            state.set_home(site, home);
            Ok(HiddenLoad::Reloaded)
        }
        None => {
            let webview = create(app, site, &home, to_rect(PRELOAD_BOUNDS)?).await?;
            state.set_home(site, home);
            webview.hide()?;
            log::info!("site intégré {site} créé masqué (lecture des notes)");
            Ok(HiddenLoad::Created)
        }
    }
}

/// Déplace ou redimensionne le site (sans effet s'il n'a pas encore été affiché).
pub async fn set_bounds(app: &AppHandle, site: &SiteId, bounds: PortalBounds) -> AppResult<()> {
    let rect = to_rect(bounds)?;
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    if let Some(webview) = webview(app, site) {
        webview.set_bounds(rect)?;
    }
    Ok(())
}

/// Masque le site sans le fermer : page, historique et session sont gardés.
pub async fn hide(app: &AppHandle, site: &SiteId) -> AppResult<()> {
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    state.set_shown(site, false);
    if let Some(webview) = webview(app, site) {
        webview.hide()?;
    }
    Ok(())
}

/// Masque tous les sites déjà créés, sans les fermer.
pub async fn hide_all(app: &AppHandle) -> AppResult<()> {
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    state.clear_shown();
    for webview in site_webviews(app) {
        webview.hide()?;
    }
    Ok(())
}

/// Recharge la page affichée.
pub async fn reload(app: &AppHandle, site: &SiteId) -> AppResult<()> {
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    if let Some(webview) = webview(app, site) {
        webview.reload()?;
    }
    Ok(())
}

/// Revient à la page d'accueil du site (adresse des réglages).
pub async fn navigate_home(app: &AppHandle, site: &SiteId) -> AppResult<()> {
    let state = app.state::<PortalState>();
    let _guard = state.command_lock.lock().await;
    let home = home_url(site, &app.state::<SettingsState>().get())?;
    if let Some(webview) = webview(app, site) {
        webview.navigate(home.clone())?;
        state.set_home(site, home);
    }
    Ok(())
}

/// Ouvre la page affichée (ou, à défaut, la page d'accueil) dans le navigateur par défaut.
pub async fn open_external(app: &AppHandle, site: &SiteId) -> AppResult<()> {
    let current = match webview(app, site) {
        // `url()` attend une réponse du thread principal : hors du runtime async.
        Some(webview) => tauri::async_runtime::spawn_blocking(move || webview.url().ok()).await?,
        None => None,
    };
    let url = match current.filter(|url| matches!(url.scheme(), "http" | "https")) {
        Some(url) => url,
        None => home_url(site, &app.state::<SettingsState>().get())?,
    };
    open_in_browser(app, &url)
}

// ---------------------------------------------------------------------------
// Sites supprimés
// ---------------------------------------------------------------------------

/// Détruit la webview des sites ajoutés que l'enregistrement des réglages vient de supprimer
/// (appelé par `settings::save_settings`). En tâche de fond, après les commandes en cours :
/// une création en cours ne peut pas survivre à la suppression.
pub fn forget_removed_sites(app: &AppHandle, previous: &Settings, next: &Settings) {
    let removed = removed_sites(previous, next);
    if removed.is_empty() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<PortalState>();
        let _guard = state.command_lock.lock().await;
        for site in removed {
            state.forget(&site);
            let Some(webview) = webview(&app, &site) else {
                continue;
            };
            match webview.close() {
                Ok(()) => log::info!("site intégré {site} supprimé, webview détruite"),
                Err(err) => log::warn!("site intégré {site} : webview non détruite : {err}"),
            }
        }
    });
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
    for webview in site_webviews(app) {
        if let Err(err) = webview.hide() {
            log::warn!("site intégré {} non masqué : {err}", webview.label());
        }
    }
}

/// Réaffiche les sites que l'interface montrait avant [`suspend`].
pub fn resume<R: Runtime>(app: &AppHandle<R>) {
    let Some(state) = app.try_state::<PortalState>() else {
        return;
    };
    for site in state.set_suspended(false) {
        if let Some(webview) = webview(app, &site) {
            if let Err(err) = webview.show() {
                log::warn!("site intégré {site} non réaffiché : {err}");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Création de la webview
// ---------------------------------------------------------------------------

async fn create(app: &AppHandle, site: &SiteId, home: &Url, rect: Rect) -> AppResult<Webview> {
    let window = app.get_window(MAIN_WINDOW).ok_or_else(|| {
        AppError::Internal("fenêtre principale introuvable pour le site intégré".into())
    })?;
    let builder = builder(app, site, home)?;
    let Rect { position, size } = rect;
    // `add_child` attend la création de la webview sur le thread principal : hors du runtime
    // async pour ne pas bloquer ses tâches.
    let webview =
        tauri::async_runtime::spawn_blocking(move || window.add_child(builder, position, size))
            .await??;
    log::info!("site intégré {site} créé ({home})");
    Ok(webview)
}

fn builder(app: &AppHandle, site: &SiteId, home: &Url) -> AppResult<WebviewBuilder<tauri::Wry>> {
    let popup_app = app.clone();
    let popup_site = site.clone();
    let load_app = app.clone();
    let load_site = site.clone();
    let builder = WebviewBuilder::new(label(site), WebviewUrl::External(home.clone()));
    // Messagerie et Teams : le titre de la page peut porter le nombre de non-lus.
    let builder = if unread::counter(site).is_some() {
        let title_app = app.clone();
        let title_site = site.clone();
        builder.on_document_title_changed(move |_webview, title| {
            unread::on_title_changed(&title_app, &title_site, &title);
        })
    } else {
        builder
    };
    // Hyperplanning : les notes que la page reçoit sont observées (lecture seule).
    let builder = if site.as_str() == HYPERPLANNING_SITE {
        builder.initialization_script(crate::hyperplanning::capture::CAPTURE_SCRIPT)
    } else {
        builder
    };
    Ok(builder
        .data_directory(webview_data_dir(app)?)
        .focused(false)
        .on_new_window(move |url, _features| {
            open_new_window_request(&popup_app, &popup_site, url);
            NewWindowResponse::Deny
        })
        .on_page_load(move |webview, payload| {
            sso::on_page_load(
                &load_app,
                webview,
                &load_site,
                payload.event(),
                payload.url(),
            );
            let event = PortalPageLoad {
                site: load_site.clone(),
                url: payload.url().to_string(),
                loading: payload.event() == PageLoadEvent::Started,
            };
            if let Err(err) = load_app.emit(PAGE_LOAD_EVENT, event) {
                log::warn!("émission de {PAGE_LOAD_EVENT} impossible : {err}");
            }
        }))
}

/// Demande de nouvelle fenêtre (refusée) : la page s'ouvre dans la même webview ou dans le
/// navigateur, selon [`links::new_window_target`].
fn open_new_window_request(app: &AppHandle, site: &SiteId, url: Url) {
    let app = app.clone();
    let site = site.clone();
    // Appelé pendant un événement WebView2, sur le thread principal : on agit ensuite, ailleurs
    // (`url()` attend une réponse du thread principal).
    tauri::async_runtime::spawn_blocking(move || {
        let Some(webview) = webview(&app, &site) else {
            return;
        };
        let home = app.state::<PortalState>().home(&site);
        let current = webview.url().ok();
        let sites: Vec<&Url> = home.iter().chain(current.iter()).collect();
        let result = match links::new_window_target(&url, &sites) {
            NewWindowTarget::SameView => webview.navigate(url.clone()).map_err(AppError::from),
            NewWindowTarget::Browser => open_in_browser(&app, &url),
            NewWindowTarget::Ignore => {
                log::debug!("site intégré {site} : nouvelle fenêtre ignorée ({url})");
                Ok(())
            }
        };
        if let Err(err) = result {
            log::warn!("site intégré {site} : ouverture de {url} impossible : {err}");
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

    fn site(id: &str) -> SiteId {
        SiteId::parse(id).unwrap()
    }

    fn custom(id: &str, name: &str, url: &str) -> CustomSite {
        CustomSite {
            id: id.into(),
            name: name.into(),
            url: url.into(),
            icon: "globe".into(),
        }
    }

    #[test]
    fn labels_keep_the_old_names_and_are_prefixed() {
        // Libellés d'avant les autres sites : la page et la session restent celles de toujours.
        assert_eq!(label(&site("extranet")), "portal-extranet");
        assert_eq!(label(&site("hyperplanning")), "portal-hyperplanning");
        assert_eq!(label(&site("mail")), "portal-mail");
        assert_eq!(label(&site("custom-k3x9q2")), "portal-custom-k3x9q2");
    }

    #[test]
    fn site_ids_from_the_interface_are_validated() {
        assert_eq!(parse_site("teams").unwrap(), site("teams"));
        for invalid in ["", "Teams", "portal-x/../y", "a b", "custom_1"] {
            assert_eq!(
                parse_site(invalid).unwrap_err().kind(),
                "invalidInput",
                "{invalid:?}"
            );
        }
    }

    #[test]
    fn home_urls_come_from_settings() {
        let mut settings = Settings::default();
        assert_eq!(
            home_url(&site("extranet"), &settings).unwrap().as_str(),
            "https://extranet.ynov.com/"
        );
        assert_eq!(
            home_url(&site("hyperplanning"), &settings)
                .unwrap_err()
                .kind(),
            "invalidInput"
        );

        settings.hyperplanning_url = Some("https://hp.exemple.fr/hp/etudiant?id=1".into());
        assert_eq!(
            home_url(&site("hyperplanning"), &settings)
                .unwrap()
                .as_str(),
            "https://hp.exemple.fr/hp/etudiant?id=1"
        );

        settings.hyperplanning_url = Some("javascript:alert(1)".into());
        assert!(home_url(&site("hyperplanning"), &settings).is_err());
    }

    #[test]
    fn preset_home_urls_default_until_changed_and_support_is_gone() {
        let mut settings = Settings::default();
        let home = |settings: &Settings, id: &str| {
            home_url(&site(id), settings).map(|url| url.to_string())
        };
        assert_eq!(
            home(&settings, "mail").unwrap(),
            "https://outlook.office.com/mail/"
        );
        assert_eq!(
            home(&settings, "teams").unwrap(),
            "https://teams.microsoft.com/v2/"
        );
        assert_eq!(
            home(&settings, "onedrive").unwrap(),
            "https://www.office.com/launch/onedrive"
        );

        settings.site_urls.insert(
            "mail".into(),
            "https://outlook.office.com/mail/inbox".into(),
        );
        assert_eq!(
            home(&settings, "mail").unwrap(),
            "https://outlook.office.com/mail/inbox"
        );

        // Support (retiré) n'est plus un site, même avec une ancienne adresse.
        settings
            .site_urls
            .insert("support".into(), "https://support.ynov.com/".into());
        let gone = home_url(&site("support"), &settings).unwrap_err();
        assert_eq!(gone.kind(), "invalidInput");
        assert!(gone.to_string().contains("n'existe plus"), "{gone}");
    }

    #[test]
    fn custom_sites_open_their_own_address_until_deleted() {
        let settings = Settings {
            custom_sites: vec![custom(
                "custom-wiki",
                "Wiki",
                "https://wiki.example.com/accueil",
            )],
            ..Settings::default()
        };
        assert_eq!(
            home_url(&site("custom-wiki"), &settings).unwrap().as_str(),
            "https://wiki.example.com/accueil"
        );
        let deleted = home_url(&site("custom-autre"), &settings).unwrap_err();
        assert_eq!(deleted.kind(), "invalidInput");
        assert!(deleted.to_string().contains("n'existe plus"), "{deleted}");
        // Identifiant valide mais ni préréglé ni ajouté.
        assert!(home_url(&site("inconnu"), &settings).is_err());
    }

    #[test]
    fn only_deleted_custom_sites_are_removed() {
        let previous = Settings {
            custom_sites: vec![
                custom("custom-a", "A", "https://a.example.com/"),
                custom("custom-b", "B", "https://b.example.com/"),
                custom("custom-c", "C", "https://c.example.com/"),
            ],
            ..Settings::default()
        };
        let next = Settings {
            // « B » renommé et déplacé, « A » supprimé, « C » supprimé, « D » ajouté.
            custom_sites: vec![
                custom("custom-b", "B bis", "https://b.example.com/autre"),
                custom("custom-d", "D", "https://d.example.com/"),
            ],
            ..Settings::default()
        };
        assert_eq!(
            removed_sites(&previous, &next),
            vec![site("custom-a"), site("custom-c")]
        );
        assert!(removed_sites(&next, &next).is_empty());
        assert!(removed_sites(&Settings::default(), &next).is_empty());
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
        // Zone des sites créés masqués : valide (et hors de la fenêtre, vérifié à la compilation).
        assert!(to_rect(PRELOAD_BOUNDS).is_ok());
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
        let (extranet, hyperplanning, teams) =
            (site("extranet"), site("hyperplanning"), site("teams"));
        let state = PortalState::default();
        assert!(!state.set_shown(&extranet, true));
        assert!(state.is_shown(&extranet) && !state.is_shown(&hyperplanning));
        assert_eq!(state.set_suspended(true), vec![extranet.clone()]);
        // Fenêtre réduite : le site reste « affiché » (la lecture des notes n'y touche pas).
        assert!(state.is_shown(&extranet));
        // Pendant la suspension, un site demandé reste caché.
        assert!(state.set_shown(&hyperplanning, true));
        assert!(state.set_shown(&extranet, false));
        assert_eq!(state.set_suspended(false), vec![hyperplanning.clone()]);

        let home = Url::parse("https://extranet.ynov.com/").unwrap();
        assert_eq!(state.home(&extranet), None);
        state.set_home(&extranet, home.clone());
        assert_eq!(state.home(&extranet), Some(home));

        assert!(!state.set_shown(&teams, true));
        state.clear_shown();
        assert!(state.set_suspended(true).is_empty());
        state.set_suspended(false);
    }

    #[test]
    fn forgetting_a_site_drops_its_home_display_and_sign_in() {
        let wiki = site("custom-wiki");
        let other = site("custom-autre");
        let state = PortalState::default();
        let home = Url::parse("https://wiki.example.com/").unwrap();
        state.set_home(&wiki, home.clone());
        state.set_home(&other, home.clone());
        state.set_shown(&wiki, true);
        state.set_shown(&other, true);
        state
            .sso()
            .page_finished(&wiki, Some(sso::LoginPage::Ynov), std::time::Instant::now());

        state.forget(&wiki);
        assert_eq!(state.home(&wiki), None);
        assert_eq!(state.home(&other), Some(home));
        assert_eq!(state.set_suspended(true), vec![other]);
        assert!(!state.sso().has_flow(&wiki));
    }
}
