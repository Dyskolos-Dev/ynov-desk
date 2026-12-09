//! Lecture des notes dans la webview Hyperplanning, relevé gardé en base, événement
//! `hyperplanning-grades` et tâches de fond (vérification périodique, suivi de la page
//! affichée). Voir `super` pour le fonctionnement d'ensemble.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime, Webview};
use tauri_plugin_notification::NotificationExt;
use url::Url;

use super::capture::{self, PageProbe};
use super::notify::{self, PollState};
use super::parse::{self, ParseError};
use super::reading::{Finish, Reading, Step};
use super::{CACHE_KEY, GRADES_EVENT, POLL_STATE_KV_KEY};
use crate::db::{Cached, Db};
use crate::error::AppResult;
use crate::models::{
    HyperplanningGrades, HyperplanningReport, HyperplanningStatus, SiteId, HYPERPLANNING_SITE,
};
use crate::portal::{self, sso, HiddenLoad, PortalState};
use crate::settings::SettingsState;

/// Attente entre deux lectures de la page pendant une lecture des notes.
const PROBE_INTERVAL: Duration = Duration::from_millis(1_500);
/// Attente maximale du résultat d'un script.
const EVAL_TIMEOUT: Duration = Duration::from_secs(5);
/// Délai avant la première vérification en arrière-plan (après celle de Moodle).
const FIRST_POLL_DELAY: Duration = Duration::from_secs(3 * 60);
/// Intervalle minimal entre deux vérifications en arrière-plan.
const MIN_POLL_INTERVAL_MINUTES: u32 = 5;
/// Intervalle de lecture de la page Hyperplanning quand l'étudiant la consulte dans
/// l'application.
const WATCH_INTERVAL: Duration = Duration::from_secs(10);

// ---------------------------------------------------------------------------
// État
// ---------------------------------------------------------------------------

/// Résultat de la dernière lecture, pour une adresse Hyperplanning.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LastRead {
    source: String,
    status: HyperplanningStatus,
    message: Option<String>,
}

/// État partagé dans l'état Tauri.
#[derive(Default)]
pub struct HyperplanningState {
    /// Une lecture à la fois.
    read_lock: tokio::sync::Mutex<()>,
    last: Mutex<Option<LastRead>>,
}

impl HyperplanningState {
    fn last(&self) -> MutexGuard<'_, Option<LastRead>> {
        self.last
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Relevé gardé en base, avec l'adresse Hyperplanning dont il vient.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredReport {
    source: String,
    report: HyperplanningReport,
}

/// Clé d'une adresse Hyperplanning : hôte et chemin (les paramètres peuvent changer d'une
/// connexion à l'autre). `None` sans adresse valide.
pub fn source_key(raw: &str) -> Option<String> {
    let url = Url::parse(raw.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    Some(format!("{host}{}", url.path().trim_end_matches('/')))
}

fn site() -> SiteId {
    SiteId::parse(HYPERPLANNING_SITE).expect("identifiant de site valide")
}

fn not_configured() -> HyperplanningGrades {
    HyperplanningGrades {
        status: HyperplanningStatus::NotConfigured,
        message: Some(
            "Renseignez l'adresse de votre page Hyperplanning pour voir vos notes ici.".into(),
        ),
        ..HyperplanningGrades::default()
    }
}

fn configured_source<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    app.state::<SettingsState>()
        .get()
        .hyperplanning_url
        .as_deref()
        .and_then(source_key)
}

/// Relevé connu et résultat de la dernière lecture, sans lire la page.
pub fn current<R: Runtime>(app: &AppHandle<R>) -> HyperplanningGrades {
    let Some(source) = configured_source(app) else {
        return not_configured();
    };
    let cached = match app.state::<Db>().cache_get::<StoredReport>(CACHE_KEY) {
        Ok(cached) => cached,
        Err(err) => {
            // Relevé d'un format plus ancien ou abîmé : il sera relu.
            log::warn!("relevé Hyperplanning en cache illisible : {err}");
            None
        }
    };
    let (report, fetched_at) = match cached {
        Some(Cached {
            value, fetched_at, ..
        }) if value.source == source => (Some(value.report), Some(fetched_at)),
        _ => (None, None),
    };
    let last = app
        .state::<HyperplanningState>()
        .last()
        .clone()
        .filter(|last| last.source == source);
    HyperplanningGrades {
        status: last
            .as_ref()
            .map_or(HyperplanningStatus::Idle, |last| last.status),
        message: last.and_then(|last| last.message),
        report,
        fetched_at,
    }
}

fn emit<R: Runtime>(app: &AppHandle<R>) {
    if let Err(err) = app.emit(GRADES_EVENT, current(app)) {
        log::warn!("émission de {GRADES_EVENT} impossible : {err}");
    }
}

// ---------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------

/// Notes Hyperplanning : le relevé connu, après une nouvelle lecture de la page si `refresh`.
pub async fn grades(app: &AppHandle, refresh: bool) -> AppResult<HyperplanningGrades> {
    if configured_source(app).is_none() {
        return Ok(not_configured());
    }
    if refresh {
        read(app, false).await;
    }
    Ok(current(app))
}

/// Lit les notes dans la page (une lecture à la fois : si une autre est en cours, attend son
/// résultat). `notify` : signaler les nouvelles notes (vérification en arrière-plan).
async fn read(app: &AppHandle, notify: bool) {
    let state = app.state::<HyperplanningState>();
    let _guard = match state.read_lock.try_lock() {
        Ok(guard) => guard,
        Err(_) => {
            // Lecture déjà en cours : son résultat suffit.
            let _ = state.read_lock.lock().await;
            return;
        }
    };
    let Some(source) = configured_source(app) else {
        return;
    };
    let Some(outcome) = read_page(app, &source, notify).await else {
        return;
    };
    *state.last() = Some(LastRead {
        source,
        status: outcome.0,
        message: outcome.1,
    });
    emit(app);
}

/// Charge la page Hyperplanning masquée, ouvre « Dernières notes » et lit le relevé.
/// `None` : rien de nouveau (page affichée par l'étudiant, sans notes à lire).
async fn read_page(
    app: &AppHandle,
    source: &str,
    notify: bool,
) -> Option<(HyperplanningStatus, Option<String>)> {
    let site = site();
    let has_account = match tauri::async_runtime::spawn_blocking(sso::status).await {
        Ok(Ok(status)) => status.email.is_some() && status.has_password,
        _ => false,
    };
    let load = match portal::load_hidden(app, &site).await {
        Ok(load) => load,
        Err(err) => {
            log::warn!("page Hyperplanning non chargée : {err}");
            return Some((
                HyperplanningStatus::Unavailable,
                Some(format!(
                    "La page Hyperplanning n'a pas pu être chargée : {err}"
                )),
            ));
        }
    };
    let webview = portal::webview(app, &site)?;

    if load == HiddenLoad::Shown {
        // L'étudiant consulte la page : on ne la recharge pas, on prend ce qu'elle a reçu.
        let probe = probe(&webview).await?;
        return match parse::latest_report(&probe.messages()) {
            Ok(Some(report)) => {
                store(app, source, &report, false);
                Some((HyperplanningStatus::Ok, None))
            }
            _ => None,
        };
    }

    let started = Instant::now();
    let mut reading = Reading::new(started, has_account);
    let mut parse_error: Option<ParseError> = None;
    // Relevé reçu avant l'ouverture de « Résultats » (page d'arrivée), gardé en dernier recours.
    let mut landing: Option<HyperplanningReport> = None;
    // Période affichée (message `PeriodeNotation`, juste avant les notes) : la page vient d'être
    // chargée, c'est donc celle qu'Hyperplanning montre par défaut.
    let mut period: Option<String> = None;
    let found = |report: HyperplanningReport, period: Option<&str>, from: &str| {
        let report = with_period(report, period);
        log::info!(
            "notes Hyperplanning lues ({from}) : {} note(s), {} matière(s) en {} s",
            report.grades.len(),
            report.subjects.len(),
            started.elapsed().as_secs()
        );
        store(app, source, &report, notify);
        Some((HyperplanningStatus::Ok, None))
    };
    loop {
        tokio::time::sleep(PROBE_INTERVAL).await;
        let probe = probe(&webview).await;
        if let Some(probe) = &probe {
            let messages = probe.messages();
            if let Some(label) = parse::latest_period(&messages) {
                period = Some(label);
            }
            match parse::latest_report(&messages) {
                Ok(Some(report)) if reading.has_opened() => {
                    return found(report, period.as_deref(), "rubrique « Résultats »");
                }
                Ok(Some(report)) => landing = Some(report),
                Ok(None) => {}
                Err(err) => {
                    log::warn!("notes Hyperplanning illisibles : {err}");
                    log_shapes(&messages);
                    parse_error = Some(err);
                }
            }
        }
        if reading.landing_fallback_due(Instant::now()) {
            if let Some(report) = landing.take() {
                return found(report, period.as_deref(), "page d'arrivée");
            }
        }
        match reading.next(probe.as_ref(), Instant::now()) {
            Step::Wait => {}
            Step::OpenNotes => open_notes(&webview).await,
            Step::Done(finish) => {
                if let Some(report) = landing.take() {
                    return found(report, period.as_deref(), "page d'arrivée");
                }
                return Some(conclude(
                    finish,
                    parse_error.as_ref(),
                    &reading,
                    has_account,
                ));
            }
        }
    }
}

/// Relevé avec la période affichée par Hyperplanning, s'il n'en porte pas lui-même.
fn with_period(mut report: HyperplanningReport, period: Option<&str>) -> HyperplanningReport {
    if report.period.is_none() {
        report.period = period.map(str::to_owned);
    }
    report
}

/// Journal de diagnostic (niveau debug) : forme des notes illisibles, sans aucune valeur réelle
/// (voir [`parse::shape`]), pour adapter la lecture à un format inattendu.
fn log_shapes(messages: &[serde_json::Value]) {
    if !log::log_enabled!(log::Level::Debug) {
        return;
    }
    for message in messages {
        if parse::parse_report(message).is_err() {
            if let Some(shape) = parse::describe_grades(message) {
                log::debug!("forme des notes Hyperplanning illisibles : {shape}");
            }
        }
    }
}

/// Statut et message d'une lecture sans relevé.
fn conclude(
    finish: Finish,
    parse_error: Option<&ParseError>,
    reading: &Reading,
    has_account: bool,
) -> (HyperplanningStatus, Option<String>) {
    match finish {
        Finish::SignedOut => {
            log::info!("notes Hyperplanning : connexion demandée");
            let hint = if has_account {
                ""
            } else {
                " Enregistrez votre compte YNOV dans Paramètres pour que la connexion se fasse toute seule."
            };
            (
                HyperplanningStatus::SignedOut,
                Some(format!(
                    "Hyperplanning demande de vous connecter : ouvrez la page Hyperplanning pour vous connecter, vos notes s'afficheront ensuite ici.{hint}"
                )),
            )
        }
        Finish::Unrecognized => {
            let functions: Vec<&str> = reading.functions().collect();
            log::info!(
                "notes Hyperplanning non reconnues ; fonctions de la page : {}",
                if functions.is_empty() {
                    "aucune".to_owned()
                } else {
                    functions.join(", ")
                }
            );
            let message = match parse_error {
                Some(err) => format!(
                    "Les notes d'Hyperplanning n'ont pas pu être lues (format inattendu : {err})."
                ),
                None => "Les notes n'ont pas été trouvées dans la page Hyperplanning. Ouvrez Hyperplanning et affichez « Dernières notes » : elles seront lues au passage.".to_owned(),
            };
            (HyperplanningStatus::Unrecognized, Some(message))
        }
        Finish::Unavailable => (
            HyperplanningStatus::Unavailable,
            Some("Hyperplanning ne répond pas : vérifiez votre connexion à Internet.".into()),
        ),
    }
}

/// Exécute [`capture::PROBE_SCRIPT`] dans la page et attend son résultat.
async fn probe<R: Runtime>(webview: &Webview<R>) -> Option<PageProbe> {
    let raw = eval(webview, capture::PROBE_SCRIPT).await?;
    capture::parse_probe(&raw)
}

/// Exécute [`capture::OPEN_NOTES_SCRIPT`] dans la page.
async fn open_notes<R: Runtime>(webview: &Webview<R>) {
    let result = eval(webview, capture::OPEN_NOTES_SCRIPT)
        .await
        .map(|raw| capture::parse_open_result(&raw));
    log::debug!("Hyperplanning : ouverture des notes → {result:?}");
}

async fn eval<R: Runtime>(webview: &Webview<R>, script: &str) -> Option<String> {
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    if let Err(err) = webview.eval_with_callback(script, move |raw| {
        let _ = sender.send(raw);
    }) {
        log::debug!("{} : script non exécuté : {err}", webview.label());
        return None;
    }
    match tokio::time::timeout(EVAL_TIMEOUT, receiver.recv()).await {
        Ok(Some(raw)) => Some(raw),
        _ => None,
    }
}

/// Garde le relevé en base, met à jour les notes vues et affiche les notifications des
/// nouvelles notes (`notify`, sous les réglages de notifications).
fn store<R: Runtime>(app: &AppHandle<R>, source: &str, report: &HyperplanningReport, notify: bool) {
    let db = app.state::<Db>();
    let stored = StoredReport {
        source: source.to_owned(),
        report: report.clone(),
    };
    if let Err(err) = db.cache_put(CACHE_KEY, &stored, None) {
        log::warn!("relevé Hyperplanning non enregistré : {err}");
    }
    let mut poll: PollState = match db.kv_get(POLL_STATE_KV_KEY) {
        Ok(poll) => poll.unwrap_or_default(),
        Err(err) => {
            log::warn!("suivi des notes Hyperplanning illisible, repris à zéro : {err}");
            PollState::default()
        }
    };
    let fresh = notify::plan(&mut poll, report, notify, Utc::now());
    if let Err(err) = db.kv_set(POLL_STATE_KV_KEY, &poll) {
        log::warn!("suivi des notes Hyperplanning non enregistré : {err}");
    }
    let settings = app.state::<SettingsState>().get();
    if fresh.is_empty() || !settings.notifications_enabled || !settings.notifications.grades {
        return;
    }
    for (title, body) in notify::toasts(&fresh) {
        if let Err(err) = app.notification().builder().title(title).body(body).show() {
            log::warn!("notification Windows impossible : {err}");
        }
    }
}

// ---------------------------------------------------------------------------
// Tâches de fond
// ---------------------------------------------------------------------------

/// Lance la vérification périodique et le suivi de la page affichée (appelé par `super::init`).
pub fn start(app: &AppHandle) {
    let poller = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_POLL_DELAY).await;
        loop {
            poll_once(&poller).await;
            let minutes = poller
                .state::<SettingsState>()
                .get()
                .sync_interval_minutes
                .max(MIN_POLL_INTERVAL_MINUTES);
            tokio::time::sleep(Duration::from_secs(u64::from(minutes) * 60)).await;
        }
    });
    let watcher = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(WATCH_INTERVAL).await;
            watch_shown_page(&watcher).await;
        }
    });
}

/// Vérification en arrière-plan : seulement si les notifications des nouvelles notes sont
/// affichées (comme pour Moodle) ; désactivées, le suivi des notes est oublié.
async fn poll_once(app: &AppHandle) {
    let settings = app.state::<SettingsState>().get();
    if settings.hyperplanning_url.is_none() {
        return;
    }
    if settings.notifications_enabled && settings.notifications.grades {
        read(app, true).await;
        return;
    }
    let db = app.state::<Db>();
    match db.kv_get::<PollState>(POLL_STATE_KV_KEY) {
        Ok(Some(mut poll)) if poll.initialized => {
            notify::forget(&mut poll);
            if let Err(err) = db.kv_set(POLL_STATE_KV_KEY, &poll) {
                log::warn!("suivi des notes Hyperplanning non oublié : {err}");
            }
        }
        _ => {}
    }
}

/// Page Hyperplanning affichée dans l'application : les notes qu'elle reçoit (l'étudiant ouvre
/// « Dernières notes », change de période…) mettent à jour le relevé, sans notification.
async fn watch_shown_page(app: &AppHandle) {
    let site = site();
    if !app.state::<PortalState>().is_shown(&site) {
        return;
    }
    let Some(webview) = portal::webview(app, &site) else {
        return;
    };
    let Some(source) = configured_source(app) else {
        return;
    };
    let state = app.state::<HyperplanningState>();
    let Ok(_guard) = state.read_lock.try_lock() else {
        return;
    };
    let Some(probe) = probe(&webview).await else {
        return;
    };
    if let Ok(Some(report)) = parse::latest_report(&probe.messages()) {
        log::info!(
            "notes Hyperplanning lues dans la page affichée : {} note(s)",
            report.grades.len()
        );
        store(app, &source, &report, false);
        *state.last() = Some(LastRead {
            source,
            status: HyperplanningStatus::Ok,
            message: None,
        });
        emit(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_keep_host_and_path_only() {
        assert_eq!(
            source_key("https://Ynov-Campus.Hyperplanning.fr/hp/etudiant?identifiant=AbC")
                .as_deref(),
            Some("ynov-campus.hyperplanning.fr/hp/etudiant")
        );
        assert_eq!(
            source_key(" https://hp.exemple.fr/hp/etudiant/ ").as_deref(),
            Some("hp.exemple.fr/hp/etudiant")
        );
        assert_eq!(
            source_key("https://hp.exemple.fr").as_deref(),
            Some("hp.exemple.fr")
        );
        for invalid in [
            "",
            "hp.exemple.fr/hp",
            "javascript:alert(1)",
            "file:///C:/notes",
        ] {
            assert_eq!(source_key(invalid), None, "{invalid:?}");
        }
    }

    #[test]
    fn stored_report_roundtrips() {
        let stored = StoredReport {
            source: "hp.exemple.fr/hp/etudiant".into(),
            report: parse::parse_report(
                &serde_json::from_str(include_str!("fixtures/dernieres_notes.json")).unwrap(),
            )
            .unwrap()
            .unwrap(),
        };
        let json = serde_json::to_string(&stored).unwrap();
        assert!(json.contains("\"displayValue\":\"17,00\""));
        assert!(json.contains("\"date\":\"2026-11-27\""));
        assert!(json.contains("\"kind\":\"notReturnedZero\""));
        assert_eq!(serde_json::from_str::<StoredReport>(&json).unwrap(), stored);
    }

    #[test]
    fn the_period_is_added_only_when_missing() {
        let report = |period: Option<&str>| HyperplanningReport {
            period: period.map(str::to_owned),
            ..HyperplanningReport::default()
        };
        assert_eq!(
            with_period(report(None), Some("Annuel")).period.as_deref(),
            Some("Annuel")
        );
        assert_eq!(
            with_period(report(Some("Semestre 1")), Some("Annuel"))
                .period
                .as_deref(),
            Some("Semestre 1")
        );
        assert_eq!(with_period(report(None), None).period, None);
    }

    #[test]
    fn conclusions_explain_what_to_do() {
        let reading = Reading::new(Instant::now(), false);
        let (status, message) = conclude(Finish::SignedOut, None, &reading, false);
        assert_eq!(status, HyperplanningStatus::SignedOut);
        let message = message.unwrap();
        assert!(
            message.contains("ouvrez la page Hyperplanning"),
            "{message}"
        );
        assert!(message.contains("compte YNOV"), "{message}");
        let (_, message) = conclude(Finish::SignedOut, None, &reading, true);
        assert!(!message.unwrap().contains("compte YNOV"));

        let (status, message) = conclude(Finish::Unrecognized, None, &reading, true);
        assert_eq!(status, HyperplanningStatus::Unrecognized);
        assert!(message.unwrap().contains("Dernières notes"));
        let error = ParseError("liste illisible".into());
        let (_, message) = conclude(Finish::Unrecognized, Some(&error), &reading, true);
        assert!(message.unwrap().contains("liste illisible"));

        let (status, _) = conclude(Finish::Unavailable, None, &reading, true);
        assert_eq!(status, HyperplanningStatus::Unavailable);
    }
}
