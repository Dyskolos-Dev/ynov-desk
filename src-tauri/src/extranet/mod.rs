//! Extranet YNOV : profil, notes, absences et emploi du temps.
//!
//! Les modifications de cette fonctionnalité restent dans ce dossier. Les commandes
//! sont déjà déclarées dans `lib.rs` et leurs signatures côté TypeScript sont dans
//! `src/lib/api/index.ts` : garder les deux synchronisées.
//!
//! - [`login`] : connexion SSO Microsoft dans une fenêtre Tauri, lecture des cookies ;
//! - [`session`] : cookies dans le coffre de secrets, résumé en base ;
//! - [`client`] : requêtes avec les cookies, détection de session expirée ;
//! - [`pages`] / [`parse`] : adresses et analyse de chaque page (hypothèses : `README.md`).
//!
//! `extranet_login` / `extranet_logout` (déclarées dans `auth/commands.rs`) délèguent à
//! [`login`] et [`logout`] ; le calendrier utilise [`calendar_schedule`],
//! [`cached_schedule`] et [`refresh_schedule`].

pub mod client;
pub mod commands;
pub mod error;
pub mod login;
pub mod pages;
pub mod parse;
pub mod session;

use std::future::Future;
use std::sync::OnceLock;

use chrono::{DateTime, Duration, Utc};
use serde::de::DeserializeOwned;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use url::Url;

use self::client::ExtranetClient;
use self::pages::ScheduleCache;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{
    Absence, AuthState, CalendarEvent, Credentials, ExtranetProfile, Grade, Session,
};
use crate::settings::SettingsState;

/// Espace de noms des migrations SQLite de cette fonctionnalité.
pub const NAMESPACE: &str = "extranet";

/// Migrations SQLite de la fonctionnalité, appliquées au démarrage dans l'ordre
/// (voir `crate::db`). Ajouter les nouvelles migrations à la fin, ne jamais modifier
/// une migration publiée. L'extranet n'a pas de table propre : il utilise `cache` et `kv`.
pub const MIGRATIONS: &[&str] = &[];

/// Clés du cache (table `cache`), toutes préfixées par [`CACHE_PREFIX`].
const CACHE_PREFIX: &str = "extranet:";
const PROFILE_CACHE: &str = "extranet:profile";
const GRADES_CACHE: &str = "extranet:grades";
const ABSENCES_CACHE: &str = "extranet:absences";
const SCHEDULE_CACHE: &str = "extranet:schedule";
/// Durée pendant laquelle l'emploi du temps en cache est réutilisé par le calendrier.
const SCHEDULE_MAX_AGE_MINUTES: i64 = 30;

static APP: OnceLock<AppHandle> = OnceLock::new();

/// Événement émis quand l'état de connexion change, avec l'`AuthState` complet.
pub const AUTH_CHANGED_EVENT: &str = "auth-changed";

/// Calcul de l'`AuthState` complet (Moodle + extranet), fourni par `auth` (`auth::state`).
pub type AuthStateBuilder = fn(&AppHandle) -> AuthState;
static AUTH_STATE: OnceLock<AuthStateBuilder> = OnceLock::new();

/// Branche le calcul de l'`AuthState` émis après une connexion, une déconnexion ou une
/// expiration de session de l'extranet. Appelée par `auth::init`.
pub fn register_auth_state(builder: AuthStateBuilder) {
    if AUTH_STATE.set(builder).is_err() {
        log::warn!("calcul de l'AuthState déjà enregistré : appel ignoré");
    }
}

/// Émet [`AUTH_CHANGED_EVENT`] ; sans calcul enregistré, délègue à `auth::emit_auth_changed`.
fn emit_auth_changed(app: &AppHandle) {
    match AUTH_STATE.get() {
        Some(builder) => {
            if let Err(err) = app.emit(AUTH_CHANGED_EVENT, builder(app)) {
                log::warn!("émission de {AUTH_CHANGED_EVENT} impossible : {err}");
            }
        }
        None => crate::auth::emit_auth_changed(app),
    }
}

/// Initialisation au démarrage, appelée par `lib.rs` une fois la base et les réglages chargés.
/// Garde l'`AppHandle` pour [`login`] / [`logout`], appelées depuis `auth/commands.rs` sans
/// paramètre d'état.
pub fn init(app: &tauri::AppHandle) -> crate::error::AppResult<()> {
    let _ = APP.set(app.clone());
    Ok(())
}

fn app_handle() -> AppResult<AppHandle> {
    APP.get()
        .cloned()
        .ok_or_else(|| AppError::Internal("module extranet non initialisé".into()))
}

/// URL de l'extranet définie dans les réglages.
fn base_url(app: &AppHandle) -> AppResult<Url> {
    let settings = app.state::<SettingsState>().get();
    Ok(Url::parse(&settings.extranet_base_url)?)
}

// ---------------------------------------------------------------------------
// Session
// ---------------------------------------------------------------------------

/// Session courante (résumé sans secret).
pub fn current_session(db: &Db) -> AppResult<Option<Session>> {
    session::load_meta(db)
}

/// Session de l'extranet pour `AuthState` (`auth_status`, `auth-changed`) : `None` si
/// personne n'est connecté ou si la base est illisible (erreur journalisée).
pub fn session(app: &AppHandle) -> Option<Session> {
    let db = app.try_state::<Db>()?;
    match current_session(&db) {
        Ok(session) => session,
        Err(err) => {
            log::warn!("lecture de la session de l'extranet impossible : {err}");
            None
        }
    }
}

/// Connexion (corps de la commande `extranet_login`).
pub async fn login(credentials: Option<Credentials>) -> AppResult<Session> {
    if credentials.is_some() {
        return Err(AppError::InvalidInput(
            "L'extranet YNOV se connecte avec votre compte Microsoft : la connexion par identifiant et mot de passe n'est pas prise en charge. Utilisez la fenêtre de connexion.".into(),
        ));
    }
    let app = app_handle()?;
    let base = base_url(&app)?;
    let stored = login::sign_in(&app, &base).await?;
    session::save_secret(&stored)?;

    // Le nom complet vient du profil ; un profil illisible n'empêche pas la connexion.
    let db = app.state::<Db>();
    db.cache_invalidate_prefix(CACHE_PREFIX)?;
    let full_name = match ExtranetClient::new(base, &stored) {
        Ok(client) => match pages::fetch_profile(&client).await {
            Ok(profile) => {
                db.cache_put(PROFILE_CACHE, &profile, None)?;
                Some(format!("{} {}", profile.first_name, profile.last_name))
            }
            Err(err) => {
                log::warn!("extranet : profil illisible après connexion : {err}");
                None
            }
        },
        Err(err) => return Err(err),
    };
    let summary = session::summary(&stored, full_name);
    session::save_meta(&db, &summary)?;
    emit_auth_changed(&app);
    Ok(summary)
}

/// Déconnexion (corps de la commande `extranet_logout`) : oublie cookies, résumé, cache et
/// données de la fenêtre de connexion.
pub async fn logout() -> AppResult<()> {
    let app = app_handle()?;
    if let Some(window) = app.get_webview_window(login::LOGIN_WINDOW) {
        let _ = window.destroy();
    }
    forget_session(&app)?;
    app.state::<Db>().cache_invalidate_prefix(CACHE_PREFIX)?;
    let dir = login::webview_data_dir(&app)?;
    if dir.exists() {
        // WebView2 peut garder le dossier ouvert quelques instants après la fermeture.
        if let Err(err) = tokio::fs::remove_dir_all(&dir).await {
            log::warn!("dossier {} non supprimé : {err}", dir.display());
        }
    }
    emit_auth_changed(&app);
    Ok(())
}

fn forget_session(app: &AppHandle) -> AppResult<()> {
    session::delete_secret()?;
    session::delete_meta(&app.state::<Db>())
}

/// Session expirée ou refusée : on l'oublie et on prévient l'interface.
fn session_lost(app: &AppHandle) {
    if let Err(err) = forget_session(app) {
        log::warn!("extranet : session expirée non effacée : {err}");
    }
    emit_auth_changed(app);
}

/// Client authentifié, ou `NotAuthenticated`.
fn authenticated_client(app: &AppHandle) -> AppResult<ExtranetClient> {
    let Some(stored) = session::load_secret()? else {
        if current_session(&app.state::<Db>())?.is_some() {
            session_lost(app);
        }
        return Err(error::not_logged_in());
    };
    let base = base_url(app)?;
    let same_site = Url::parse(&stored.base_url)
        .is_ok_and(|stored_base| stored_base.host_str() == base.host_str());
    if !same_site || stored.is_expired(Utc::now()) {
        session_lost(app);
        return Err(error::session_expired());
    }
    ExtranetClient::new(base, &stored)
}

/// Télécharge une donnée et la met en cache ; hors ligne, renvoie la dernière valeur connue.
async fn fetch_cached<T, F, Fut>(app: &AppHandle, key: &str, fetch: F) -> AppResult<T>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce(ExtranetClient) -> Fut,
    Fut: Future<Output = AppResult<T>>,
{
    let client = authenticated_client(app)?;
    match fetch(client).await {
        Ok(value) => {
            app.state::<Db>().cache_put(key, &value, None)?;
            Ok(value)
        }
        Err(AppError::Network(message)) => match app.state::<Db>().cache_get::<T>(key)? {
            Some(cached) => {
                log::warn!(
                    "extranet hors ligne ({message}) : données du {}",
                    cached.fetched_at
                );
                Ok(cached.value)
            }
            None => Err(AppError::Network(message)),
        },
        Err(err @ AppError::NotAuthenticated(_)) => {
            session_lost(app);
            Err(err)
        }
        Err(err) => Err(err),
    }
}

// ---------------------------------------------------------------------------
// Données
// ---------------------------------------------------------------------------

/// Profil de l'étudiant.
pub async fn profile(app: &AppHandle) -> AppResult<ExtranetProfile> {
    fetch_cached(app, PROFILE_CACHE, |client| async move {
        pages::fetch_profile(&client).await
    })
    .await
}

/// Notes.
pub async fn grades(app: &AppHandle) -> AppResult<Vec<Grade>> {
    fetch_cached(app, GRADES_CACHE, |client| async move {
        pages::fetch_grades(&client).await
    })
    .await
}

/// Absences et retards.
pub async fn absences(app: &AppHandle) -> AppResult<Vec<Absence>> {
    fetch_cached(app, ABSENCES_CACHE, |client| async move {
        pages::fetch_absences(&client).await
    })
    .await
}

fn load_schedule_cache(db: &Db) -> ScheduleCache {
    match db.cache_get::<ScheduleCache>(SCHEDULE_CACHE) {
        Ok(cached) => cached.map(|cached| cached.value).unwrap_or_default(),
        Err(err) => {
            log::warn!("extranet : cache de l'emploi du temps illisible : {err}");
            ScheduleCache::default()
        }
    }
}

/// Emploi du temps sur `[from, to)`, téléchargé (et mis en cache) ; hors ligne, depuis le cache.
pub async fn schedule(
    app: &AppHandle,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<CalendarEvent>> {
    crate::calendar::service::validate_window(from, to)?;
    let client = authenticated_client(app)?;
    match pages::fetch_schedule(&client, from, to).await {
        Ok(events) => {
            let db = app.state::<Db>();
            let mut cache = load_schedule_cache(&db);
            cache.store(from, to, events.clone(), Utc::now());
            db.cache_put(SCHEDULE_CACHE, &cache, None)?;
            Ok(events)
        }
        Err(AppError::Network(message)) => {
            let cache = load_schedule_cache(&app.state::<Db>());
            if cache.ranges.is_empty() && cache.events.is_empty() {
                return Err(AppError::Network(message));
            }
            log::warn!("extranet hors ligne ({message}) : emploi du temps en cache");
            Ok(cache.events_in(from, to))
        }
        Err(err @ AppError::NotAuthenticated(_)) => {
            session_lost(app);
            Err(err)
        }
        Err(err) => Err(err),
    }
}

/// Emploi du temps pour le calendrier : le cache s'il couvre la période et date de moins de
/// 30 minutes, sinon un téléchargement.
pub async fn calendar_schedule(
    app: &AppHandle,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<CalendarEvent>> {
    let cache = load_schedule_cache(&app.state::<Db>());
    if cache.covers(
        from,
        to,
        Utc::now(),
        Duration::minutes(SCHEDULE_MAX_AGE_MINUTES),
    ) && session::load_meta(&app.state::<Db>())?.is_some()
    {
        return Ok(cache.events_in(from, to));
    }
    schedule(app, from, to).await
}

/// Emploi du temps en cache seulement (aucune requête), pour les rappels.
pub fn cached_schedule(
    app: &AppHandle,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Vec<CalendarEvent> {
    let Some(db) = app.try_state::<Db>() else {
        return Vec::new();
    };
    if !matches!(session::load_meta(&db), Ok(Some(_))) {
        return Vec::new();
    }
    load_schedule_cache(&db).events_in(from, to)
}

/// Télécharge l'emploi du temps des 7 derniers et 60 prochains jours (synchronisation de
/// fond du calendrier). `NotAuthenticated` si personne n'est connecté.
pub async fn refresh_schedule(app: &AppHandle) -> AppResult<()> {
    if session::load_meta(&app.state::<Db>())?.is_none() {
        return Err(error::not_logged_in());
    }
    let now = Utc::now();
    schedule(app, now - Duration::days(7), now + Duration::days(60))
        .await
        .map(|_| ())
}
