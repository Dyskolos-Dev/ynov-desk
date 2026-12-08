//! Fichiers de cours : téléchargement, synchronisation et suivi local.
//!
//! - Les fichiers vont dans `<dossier>/<cours>/<section>/` (`<dossier>` : réglage
//!   `downloadDir`, sinon `Documents/Ynov Desktop`, ou `Documents/Ynov Desk` s'il existe déjà :
//!   voir [`default_download_root`]) ; les fichiers d'un module « dossier » vont
//!   dans un sous-dossier à son nom, en gardant leur arborescence.
//! - Le jeton est ajouté à l'URL au dernier moment, seulement pour une adresse
//!   `webservice/pluginfile.php` du site Moodle connecté : il ne part jamais ailleurs.
//! - La table `moodle_downloads` associe une clé stable par fichier (cours, module, chemin,
//!   nom) au chemin local, au `timemodified` et à la taille du fichier téléchargé :
//!   `sync_course_files` ne télécharge que les fichiers nouveaux ou modifiés.
//! - L'avancement est émis avec l'événement [`SYNC_PROGRESS_EVENT`] ([`SyncProgress`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::Utc;
use futures_util::StreamExt;
use rusqlite::{params, OptionalExtension};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;
use url::Url;

use super::client::{network_error, MoodleException};
use super::service::{self, Api};
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{CourseModule, CourseSection, MoodleFile, SyncProgress, SyncState, SyncStatus};
use crate::settings::SettingsState;

/// Événement d'avancement des téléchargements (charge utile : [`SyncProgress`]).
pub const SYNC_PROGRESS_EVENT: &str = "sync-progress";
/// Dossier créé dans « Documents » quand aucun dossier n'est choisi dans les réglages.
pub const DEFAULT_FOLDER_NAME: &str = "Ynov Desktop";
/// Dossier par défaut des versions qui s'appelaient « Ynov Desk » : gardé s'il existe déjà,
/// pour ne pas retélécharger ni perdre les fichiers déjà synchronisés.
pub const LEGACY_FOLDER_NAME: &str = "Ynov Desk";
/// Modules dont les fichiers sont synchronisés (les pages et livres sont du contenu HTML).
const SYNCED_MODULES: &[&str] = &["resource", "folder", "assign"];
/// Longueur maximale d'un nom de dossier ou de fichier créé.
const MAX_NAME_CHARS: usize = 80;
/// Intervalle minimal entre deux événements d'avancement pendant un téléchargement.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

// ---------------------------------------------------------------------------
// Noms de fichiers et chemins
// ---------------------------------------------------------------------------

const RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

fn clean_chars(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    replaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn finish_name(name: String) -> String {
    let trimmed = name.trim().trim_end_matches(['.', ' ']).to_owned();
    if trimmed.is_empty() {
        return "_".to_owned();
    }
    let stem = trimmed
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if RESERVED_NAMES.contains(&stem.as_str()) {
        format!("_{trimmed}")
    } else {
        trimmed
    }
}

/// Nom de dossier valide sous Windows (caractères interdits remplacés, longueur bornée,
/// noms réservés évités).
pub fn sanitize_component(name: &str) -> String {
    let cleaned: String = clean_chars(name).chars().take(MAX_NAME_CHARS).collect();
    finish_name(cleaned)
}

/// Nom de fichier valide sous Windows ; l'extension est conservée si le nom est raccourci.
pub fn sanitize_file_name(name: &str) -> String {
    let cleaned = clean_chars(name);
    if cleaned.chars().count() <= MAX_NAME_CHARS {
        return finish_name(cleaned);
    }
    let (stem, extension) = match cleaned.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && extension.chars().count() <= 10 => {
            (stem.to_owned(), format!(".{extension}"))
        }
        _ => (cleaned.clone(), String::new()),
    };
    let keep = MAX_NAME_CHARS.saturating_sub(extension.chars().count());
    let stem: String = stem.chars().take(keep).collect();
    finish_name(format!("{}{extension}", stem.trim_end()))
}

/// Chemin d'un fichier relatif au dossier du cours.
pub fn relative_path(section: &CourseSection, module: &CourseModule, file: &MoodleFile) -> PathBuf {
    let mut path = PathBuf::from(sanitize_component(&section.name));
    if module.mod_name == "folder" {
        path.push(sanitize_component(&module.name));
    }
    for segment in file
        .file_path
        .split('/')
        .filter(|segment| !segment.is_empty())
    {
        path.push(sanitize_component(segment));
    }
    path.push(sanitize_file_name(&file.file_name));
    path
}

/// `name (n).ext` à côté de `path`.
fn with_suffix(path: &Path, n: u32) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = match path.extension() {
        Some(extension) => format!("{stem} ({n}).{}", extension.to_string_lossy()),
        None => format!("{stem} ({n})"),
    };
    path.with_file_name(name)
}

/// Dossier racine des téléchargements.
pub fn download_root(app: &AppHandle) -> AppResult<PathBuf> {
    match app.state::<SettingsState>().get().download_dir {
        Some(dir) => Ok(PathBuf::from(dir)),
        None => Ok(default_download_root(&app.path().document_dir()?)),
    }
}

/// Dossier de téléchargement par défaut dans `documents` : `Ynov Desk` s'il existe déjà
/// (fichiers synchronisés avant que l'application s'appelle Ynov Desktop, et suivis par
/// `moodle_downloads`), sinon `Ynov Desktop`.
pub fn default_download_root(documents: &Path) -> PathBuf {
    let legacy = documents.join(LEGACY_FOLDER_NAME);
    if legacy.is_dir() {
        legacy
    } else {
        documents.join(DEFAULT_FOLDER_NAME)
    }
}

fn without_query(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// Section et module qui contiennent le fichier d'adresse `file_url`.
pub fn locate<'a>(
    sections: &'a [CourseSection],
    file_url: &str,
) -> Option<(&'a CourseSection, &'a CourseModule)> {
    let wanted = without_query(file_url);
    sections.iter().find_map(|section| {
        section
            .modules
            .iter()
            .find(|module| {
                module
                    .files
                    .iter()
                    .any(|file| without_query(&file.file_url) == wanted)
            })
            .map(|module| (section, module))
    })
}

/// Clé stable d'un fichier : cours, module, chemin et nom (l'URL change à chaque révision).
pub fn file_key(course_id: i64, module_id: i64, file: &MoodleFile) -> String {
    format!(
        "{course_id}/{module_id}{}{}",
        file.file_path, file.file_name
    )
}

/// Clé d'un fichier introuvable dans le contenu du cours : son adresse.
fn url_key(course_id: i64, file: &MoodleFile) -> String {
    format!("{course_id}/url:{}", without_query(&file.file_url))
}

/// Adresse de téléchargement avec le jeton, après vérification qu'elle désigne un fichier
/// du site Moodle `base_url`.
pub fn authenticated_url(file_url: &str, base_url: &str, token: &str) -> AppResult<Url> {
    let refused = || {
        AppError::InvalidInput(
            "Ce fichier n'est pas hébergé sur Moodle : téléchargement refusé.".into(),
        )
    };
    let mut url = Url::parse(file_url).map_err(|_| refused())?;
    let base = Url::parse(base_url)?;
    if url.scheme() != base.scheme()
        || url.host_str() != base.host_str()
        || url.port_or_known_default() != base.port_or_known_default()
    {
        return Err(refused());
    }
    // `pluginfile.php` s'authentifie par cookie ; sa variante `webservice/` par jeton.
    if !url.path().contains("/webservice/pluginfile.php/") {
        if !url.path().contains("/pluginfile.php/") {
            return Err(refused());
        }
        let path = url
            .path()
            .replacen("/pluginfile.php/", "/webservice/pluginfile.php/", 1);
        url.set_path(&path);
    }
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(key, _)| key != "token")
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    url.set_query(None);
    {
        let mut query = url.query_pairs_mut();
        for (key, value) in &pairs {
            query.append_pair(key, value);
        }
        query.append_pair("token", token);
    }
    Ok(url)
}

// ---------------------------------------------------------------------------
// Table `moodle_downloads`
// ---------------------------------------------------------------------------

/// Fichier téléchargé.
#[derive(Debug, Clone, PartialEq)]
pub struct DownloadRecord {
    pub file_key: String,
    pub course_id: i64,
    pub local_path: String,
    pub time_modified: Option<i64>,
    pub file_size: u64,
}

pub fn record_download(db: &Db, record: &DownloadRecord) -> AppResult<()> {
    let size = i64::try_from(record.file_size).unwrap_or(i64::MAX);
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO moodle_downloads
                 (file_key, course_id, local_path, time_modified, file_size, downloaded_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(file_key) DO UPDATE SET course_id = excluded.course_id,
                 local_path = excluded.local_path, time_modified = excluded.time_modified,
                 file_size = excluded.file_size, downloaded_at = excluded.downloaded_at",
            params![
                record.file_key,
                record.course_id,
                record.local_path,
                record.time_modified,
                size,
                Utc::now().to_rfc3339()
            ],
        )
    })?;
    Ok(())
}

/// Fichiers téléchargés d'un cours, par clé.
pub fn downloads_for_course(db: &Db, course_id: i64) -> AppResult<HashMap<String, DownloadRecord>> {
    let records: Vec<DownloadRecord> = db.with_conn(|conn| {
        let mut statement = conn.prepare(
            "SELECT file_key, course_id, local_path, time_modified, file_size
             FROM moodle_downloads WHERE course_id = ?1",
        )?;
        let rows = statement.query_map(params![course_id], |row| {
            Ok(DownloadRecord {
                file_key: row.get(0)?,
                course_id: row.get(1)?,
                local_path: row.get(2)?,
                time_modified: row.get(3)?,
                file_size: row.get::<_, i64>(4)?.max(0).unsigned_abs(),
            })
        })?;
        rows.collect()
    })?;
    Ok(records
        .into_iter()
        .map(|record| (record.file_key.clone(), record))
        .collect())
}

/// Clé du fichier enregistré à `local_path`, s'il y en a un.
fn path_owner(db: &Db, local_path: &str) -> AppResult<Option<String>> {
    db.with_conn(|conn| {
        conn.query_row(
            "SELECT file_key FROM moodle_downloads WHERE local_path = ?1",
            params![local_path],
            |row| row.get(0),
        )
        .optional()
    })
}

/// `target`, ou `target (2)`, `(3)`… s'il est déjà pris par un autre fichier de Moodle.
pub fn unique_target(db: &Db, key: &str, target: PathBuf) -> AppResult<PathBuf> {
    let mut candidate = target.clone();
    for n in 2..1000 {
        match path_owner(db, &candidate.to_string_lossy())? {
            Some(owner) if owner != key => candidate = with_suffix(&target, n),
            _ => return Ok(candidate),
        }
    }
    Ok(candidate)
}

/// `true` si le fichier a déjà été téléchargé, n'a pas changé depuis et est encore présent.
pub fn is_up_to_date(record: Option<&DownloadRecord>, file: &MoodleFile) -> bool {
    let Some(record) = record else {
        return false;
    };
    if !Path::new(&record.local_path).exists() {
        return false;
    }
    match (record.time_modified, file.time_modified) {
        (Some(downloaded), Some(current)) => downloaded >= current.timestamp(),
        _ => record.file_size == file.file_size,
    }
}

/// Renseigne `local_path` des fichiers déjà téléchargés et toujours présents sur le disque.
pub fn annotate_local_paths(
    db: &Db,
    course_id: i64,
    sections: &mut [CourseSection],
) -> AppResult<()> {
    let records = downloads_for_course(db, course_id)?;
    for module in sections
        .iter_mut()
        .flat_map(|section| section.modules.iter_mut())
    {
        let module_id = module.id;
        for file in &mut module.files {
            file.local_path = records
                .get(&file_key(course_id, module_id, file))
                .or_else(|| records.get(&url_key(course_id, file)))
                .map(|record| record.local_path.clone())
                .filter(|path| Path::new(path).exists());
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Avancement
// ---------------------------------------------------------------------------

/// Taille lisible : `1,5 Mo`.
fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["o", "Ko", "Mo", "Go"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} o")
    } else {
        format!("{value:.1} {}", UNITS[unit]).replace('.', ",")
    }
}

/// Message d'avancement d'un fichier.
pub fn progress_message(downloaded: u64, total: Option<u64>) -> String {
    match total.filter(|total| *total > 0) {
        Some(total) => {
            let percent = (downloaded.min(total) * 100) / total;
            format!(
                "{percent} % ({} sur {})",
                human_size(downloaded),
                human_size(total)
            )
        }
        None => format!("{} téléchargés", human_size(downloaded)),
    }
}

/// Émet l'avancement d'un téléchargement ou d'une synchronisation.
struct Progress<'a> {
    app: &'a AppHandle,
    course_id: i64,
    status: SyncStatus,
    current_file: Option<String>,
    last_emit: Instant,
}

impl<'a> Progress<'a> {
    fn start(app: &'a AppHandle, course_id: i64, items_total: u32) -> Self {
        let progress = Self {
            app,
            course_id,
            status: SyncStatus {
                state: SyncState::Running,
                started_at: Some(Utc::now()),
                finished_at: None,
                items_total,
                items_done: 0,
                message: None,
            },
            current_file: None,
            last_emit: Instant::now(),
        };
        progress.emit();
        progress
    }

    fn emit(&self) {
        let payload = SyncProgress {
            course_id: self.course_id,
            status: self.status.clone(),
            current_file: self.current_file.clone(),
        };
        if let Err(err) = self.app.emit(SYNC_PROGRESS_EVENT, payload) {
            log::warn!("émission de {SYNC_PROGRESS_EVENT} impossible : {err}");
        }
    }

    fn file_started(&mut self, name: &str) {
        self.current_file = Some(name.to_owned());
        self.status.message = None;
        self.last_emit = Instant::now();
        self.emit();
    }

    fn bytes(&mut self, downloaded: u64, total: Option<u64>) {
        if self.last_emit.elapsed() < PROGRESS_INTERVAL {
            return;
        }
        self.status.message = Some(progress_message(downloaded, total));
        self.last_emit = Instant::now();
        self.emit();
    }

    fn file_finished(&mut self) {
        self.status.items_done += 1;
        self.status.message = None;
        self.emit();
    }

    fn finish(mut self, state: SyncState, message: Option<String>) -> SyncStatus {
        self.status.state = state;
        self.status.finished_at = Some(Utc::now());
        self.status.message = message;
        self.current_file = None;
        self.emit();
        self.status
    }
}

// ---------------------------------------------------------------------------
// Téléchargement
// ---------------------------------------------------------------------------

/// Télécharge `file` vers `target` (via un fichier temporaire `.part`, renommé à la fin).
async fn fetch_to(
    http: &reqwest::Client,
    url: Url,
    file: &MoodleFile,
    target: &Path,
    on_bytes: &mut (dyn FnMut(u64, Option<u64>) + Send),
) -> AppResult<()> {
    let response = http.get(url).send().await.map_err(network_error)?;
    let status = response.status();
    let is_json = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"));
    let expects_json = file
        .mime_type
        .as_deref()
        .is_some_and(|mime| mime.contains("json"));
    // Moodle répond en JSON quand il refuse le fichier (jeton, droits…).
    if !status.is_success() || (is_json && !expects_json) {
        let body = response.text().await.unwrap_or_default();
        let value: Option<Value> = serde_json::from_str(&body).ok();
        if let Some(exception) = value.as_ref().and_then(MoodleException::from_value) {
            return Err(exception.into_app_error());
        }
        return Err(AppError::Network(format!(
            "Moodle a refusé le téléchargement de « {} » (HTTP {}).",
            file.file_name,
            status.as_u16()
        )));
    }

    let total = response
        .content_length()
        .or((file.file_size > 0).then_some(file.file_size));
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let part = target.with_file_name(format!(
        "{}.part",
        target
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    ));

    let written: AppResult<()> = async {
        let mut out = tokio::fs::File::create(&part).await?;
        let mut stream = response.bytes_stream();
        let mut downloaded: u64 = 0;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(network_error)?;
            out.write_all(&chunk).await?;
            downloaded += chunk.len() as u64;
            on_bytes(downloaded, total);
        }
        out.flush().await?;
        Ok(())
    }
    .await;
    if let Err(err) = written {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(err);
    }
    if let Err(err) = tokio::fs::rename(&part, target).await {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(AppError::Io(format!(
            "impossible d'enregistrer « {} » (fichier ouvert dans une autre application ?) : {err}",
            target.display()
        )));
    }
    if let Some(modified) = file.time_modified {
        // Date du fichier = date de dernière modification sur Moodle (au mieux).
        let modified = std::time::SystemTime::from(modified);
        if let Ok(handle) = std::fs::File::options().write(true).open(target) {
            let _ = handle.set_modified(modified);
        }
    }
    Ok(())
}

/// Un fichier à télécharger : clé, cible, description Moodle.
struct Planned<'a> {
    key: String,
    target: PathBuf,
    file: &'a MoodleFile,
}

/// Télécharge `planned` et l'enregistre dans `moodle_downloads`. Renvoie le chemin local.
async fn download_one(
    api: &Api,
    http: &reqwest::Client,
    course_id: i64,
    planned: &Planned<'_>,
    progress: &mut Progress<'_>,
) -> AppResult<PathBuf> {
    let db = api.app().state::<Db>();
    let target = unique_target(&db, &planned.key, planned.target.clone())?;
    let url = authenticated_url(&planned.file.file_url, api.base_url(), api.client().token())?;
    progress.file_started(&planned.file.file_name);
    let mut on_bytes = |downloaded: u64, total: Option<u64>| progress.bytes(downloaded, total);
    api.checked(fetch_to(http, url, planned.file, &target, &mut on_bytes).await)?;
    record_download(
        &db,
        &DownloadRecord {
            file_key: planned.key.clone(),
            course_id,
            local_path: target.to_string_lossy().into_owned(),
            time_modified: planned.file.time_modified.map(|time| time.timestamp()),
            file_size: planned.file.file_size,
        },
    )?;
    progress.file_finished();
    Ok(target)
}

/// Télécharge un fichier de cours et renvoie son chemin local absolu.
pub async fn download_file(app: &AppHandle, course_id: i64, file: MoodleFile) -> AppResult<String> {
    let api = Api::connect(app)?;
    // Vérifie l'adresse avant tout appel ou toute création de dossier.
    authenticated_url(&file.file_url, api.base_url(), api.client().token())?;

    let sections = service::known_course_contents(&api, course_id).await?;
    let course_dir = download_root(app)?.join(sanitize_component(
        &service::course_name(&api, course_id).await,
    ));
    let (key, relative) = match locate(&sections, &file.file_url) {
        Some((section, module)) => (
            file_key(course_id, module.id, &file),
            relative_path(section, module, &file),
        ),
        None => (
            url_key(course_id, &file),
            PathBuf::from(sanitize_file_name(&file.file_name)),
        ),
    };
    let planned = Planned {
        key,
        target: course_dir.join(relative),
        file: &file,
    };

    let http = super::download_client(app)?;
    let mut progress = Progress::start(app, course_id, 1);
    match download_one(&api, &http, course_id, &planned, &mut progress).await {
        Ok(path) => {
            progress.finish(SyncState::Success, None);
            Ok(path.to_string_lossy().into_owned())
        }
        Err(err) => {
            progress.finish(SyncState::Error, Some(err.to_string()));
            Err(err)
        }
    }
}

/// Fichiers synchronisés d'un cours qui ne sont pas encore à jour sur le disque.
fn plan_sync<'a>(
    sections: &'a [CourseSection],
    course_id: i64,
    course_dir: &Path,
    records: &HashMap<String, DownloadRecord>,
) -> (Vec<Planned<'a>>, usize) {
    let mut planned = Vec::new();
    let mut up_to_date = 0;
    for section in sections {
        for module in &section.modules {
            if !SYNCED_MODULES.contains(&module.mod_name.as_str()) {
                continue;
            }
            for file in &module.files {
                let key = file_key(course_id, module.id, file);
                if is_up_to_date(records.get(&key), file) {
                    up_to_date += 1;
                    continue;
                }
                planned.push(Planned {
                    key,
                    target: course_dir.join(relative_path(section, module, file)),
                    file,
                });
            }
        }
    }
    (planned, up_to_date)
}

fn plural(count: usize, singular: &str, plural: &str) -> String {
    format!("{count} {}", if count > 1 { plural } else { singular })
}

/// Télécharge les fichiers nouveaux ou modifiés d'un cours.
pub async fn sync_course_files(app: &AppHandle, course_id: i64) -> AppResult<SyncStatus> {
    let _guard = super::SyncGuard::acquire(app, course_id)?;
    let api = Api::connect(app)?;
    let sections = service::fresh_course_contents(&api, course_id).await?;
    let course_dir = download_root(app)?.join(sanitize_component(
        &service::course_name(&api, course_id).await,
    ));
    let records = downloads_for_course(&app.state::<Db>(), course_id)?;
    let (planned, up_to_date) = plan_sync(&sections, course_id, &course_dir, &records);

    let total = u32::try_from(planned.len()).unwrap_or(u32::MAX);
    let mut progress = Progress::start(app, course_id, total);
    if planned.is_empty() {
        let message = if up_to_date == 0 {
            "Aucun fichier à synchroniser dans ce cours.".to_owned()
        } else {
            format!("{} déjà à jour.", plural(up_to_date, "fichier", "fichiers"))
        };
        return Ok(progress.finish(SyncState::Success, Some(message)));
    }

    let http = super::download_client(app)?;
    let mut downloaded = 0;
    let mut failures: Vec<String> = Vec::new();
    let mut interrupted: Option<String> = None;
    for item in &planned {
        match download_one(&api, &http, course_id, item, &mut progress).await {
            Ok(_) => downloaded += 1,
            Err(err @ AppError::NotAuthenticated(_)) => {
                progress.finish(SyncState::Error, Some(err.to_string()));
                return Err(err);
            }
            Err(AppError::Network(message)) => {
                // Connexion perdue : inutile d'essayer les fichiers suivants.
                failures.push(format!("{} ({message})", item.file.file_name));
                interrupted = Some(message);
                break;
            }
            Err(err) => {
                failures.push(format!("{} ({err})", item.file.file_name));
                progress.file_finished();
            }
        }
    }

    let mut message = format!(
        "{}, {}.",
        plural(downloaded, "fichier téléchargé", "fichiers téléchargés"),
        plural(up_to_date, "déjà à jour", "déjà à jour")
    );
    if failures.is_empty() {
        return Ok(progress.finish(SyncState::Success, Some(message)));
    }
    if interrupted.is_some() {
        message.push_str(" Synchronisation interrompue (connexion perdue).");
    }
    let shown: Vec<&str> = failures.iter().take(3).map(String::as_str).collect();
    message.push_str(&format!(
        " Échec : {}{}",
        shown.join(" ; "),
        if failures.len() > shown.len() {
            "…"
        } else {
            ""
        }
    ));
    Ok(progress.finish(SyncState::Error, Some(message)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn db() -> Db {
        let db = Db::open_in_memory().unwrap();
        db.migrate(super::super::NAMESPACE, super::super::MIGRATIONS)
            .unwrap();
        db
    }

    fn file(name: &str, path: &str, modified: Option<i64>, size: u64) -> MoodleFile {
        MoodleFile {
            file_name: name.into(),
            file_path: path.into(),
            file_size: size,
            file_url: format!(
                "https://moodle.example.com/webservice/pluginfile.php/1/mod_resource/content/1{path}{name}?forcedownload=1"
            ),
            mime_type: None,
            time_modified: modified.map(|seconds| Utc.timestamp_opt(seconds, 0).unwrap()),
            local_path: None,
        }
    }

    fn module(id: i64, mod_name: &str, name: &str, files: Vec<MoodleFile>) -> CourseModule {
        CourseModule {
            id,
            name: name.into(),
            mod_name: mod_name.into(),
            url: None,
            description: None,
            visible: true,
            completed: None,
            files,
        }
    }

    fn section(name: &str, modules: Vec<CourseModule>) -> CourseSection {
        CourseSection {
            id: 1,
            number: 1,
            name: name.into(),
            summary: None,
            visible: true,
            modules,
        }
    }

    #[test]
    fn names_are_valid_on_windows() {
        assert_eq!(
            sanitize_component("Semaine 1 : HTTP/REST"),
            "Semaine 1 _ HTTP_REST"
        );
        assert_eq!(sanitize_component("  Projet   final.  "), "Projet final");
        assert_eq!(sanitize_component("CON"), "_CON");
        assert_eq!(sanitize_component("nul.txt"), "_nul.txt");
        assert_eq!(sanitize_component("..."), "_");
        assert_eq!(sanitize_component("a\u{7}b?*"), "a_b__");
        assert_eq!(
            sanitize_component(&"x".repeat(200)).chars().count(),
            MAX_NAME_CHARS
        );

        let long = format!("{}.pdf", "rapport ".repeat(20));
        let short = sanitize_file_name(&long);
        assert!(short.ends_with(".pdf"), "{short}");
        assert!(short.chars().count() <= MAX_NAME_CHARS);
        assert_eq!(sanitize_file_name("cours <1>.pdf"), "cours _1_.pdf");
    }

    #[test]
    fn files_are_placed_by_section_and_folder() {
        let pdf = file("cours.pdf", "/", None, 1);
        let nested = file("corrige.zip", "/corrections/", None, 1);
        let resource = module(10, "resource", "Support", vec![pdf.clone()]);
        let folder = module(11, "folder", "Ressources : TP", vec![nested.clone()]);
        let week = section("Semaine 1 : HTTP", vec![resource.clone(), folder.clone()]);

        assert_eq!(
            relative_path(&week, &resource, &pdf),
            Path::new("Semaine 1 _ HTTP").join("cours.pdf")
        );
        assert_eq!(
            relative_path(&week, &folder, &nested),
            Path::new("Semaine 1 _ HTTP")
                .join("Ressources _ TP")
                .join("corrections")
                .join("corrige.zip")
        );

        let sections = vec![week];
        let (found_section, found_module) = locate(&sections, &nested.file_url).unwrap();
        assert_eq!(found_section.name, "Semaine 1 : HTTP");
        assert_eq!(found_module.id, 11);
        // L'adresse est reconnue même sans `?forcedownload=1`.
        let bare = nested.file_url.split('?').next().unwrap();
        assert_eq!(locate(&sections, bare).unwrap().1.id, 11);
        assert!(locate(&sections, "https://moodle.example.com/autre.pdf").is_none());
    }

    #[test]
    fn token_is_only_added_to_moodle_file_urls() {
        let base = "https://moodle.example.com";
        let url = authenticated_url(
            "https://moodle.example.com/webservice/pluginfile.php/5/mod_resource/content/2/a%20b.pdf?forcedownload=1&token=old",
            base,
            "tok123",
        )
        .unwrap();
        assert_eq!(
            url.as_str(),
            "https://moodle.example.com/webservice/pluginfile.php/5/mod_resource/content/2/a%20b.pdf?forcedownload=1&token=tok123"
        );

        // Adresse « navigateur » : convertie vers la variante qui accepte le jeton.
        let url = authenticated_url(
            "https://moodle.example.com/pluginfile.php/5/course/overviewfiles/x.png",
            base,
            "t",
        )
        .unwrap();
        assert_eq!(
            url.as_str(),
            "https://moodle.example.com/webservice/pluginfile.php/5/course/overviewfiles/x.png?token=t"
        );

        for refused in [
            "https://evil.example.com/webservice/pluginfile.php/5/a.pdf",
            "http://moodle.example.com/webservice/pluginfile.php/5/a.pdf",
            "https://moodle.example.com:8443/webservice/pluginfile.php/5/a.pdf",
            "https://moodle.example.com/login/index.php",
            "pas une url",
        ] {
            let err = authenticated_url(refused, base, "t").unwrap_err();
            assert_eq!(err.kind(), "invalidInput", "acceptée à tort : {refused}");
        }
    }

    #[test]
    fn default_download_root_keeps_the_existing_legacy_folder() {
        let documents = std::env::temp_dir().join(format!(
            "ynov-desk-documents-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&documents).unwrap();
        let legacy = documents.join("Ynov Desk");
        let current = documents.join("Ynov Desktop");

        // Nouvelle installation : le nouveau nom.
        assert_eq!(default_download_root(&documents), current);

        // Un fichier « Ynov Desk » n'est pas un dossier de téléchargement.
        std::fs::write(&legacy, b"").unwrap();
        assert_eq!(default_download_root(&documents), current);
        std::fs::remove_file(&legacy).unwrap();

        // Fichiers déjà synchronisés par une version « Ynov Desk » : leur dossier est gardé,
        // même si « Ynov Desktop » existe aussi.
        std::fs::create_dir_all(legacy.join("Cours")).unwrap();
        assert_eq!(default_download_root(&documents), legacy);
        std::fs::create_dir_all(&current).unwrap();
        assert_eq!(default_download_root(&documents), legacy);

        std::fs::remove_dir_all(&documents).unwrap();
    }

    #[test]
    fn download_records_drive_sync_decisions() {
        let db = db();
        let dir = std::env::temp_dir().join(format!(
            "ynov-desk-moodle-files-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let on_disk = dir.join("cours.pdf");
        std::fs::write(&on_disk, b"pdf").unwrap();

        let current = file("cours.pdf", "/", Some(2_000), 3);
        let record = DownloadRecord {
            file_key: file_key(7, 10, &current),
            course_id: 7,
            local_path: on_disk.to_string_lossy().into_owned(),
            time_modified: Some(2_000),
            file_size: 3,
        };
        record_download(&db, &record).unwrap();
        let records = downloads_for_course(&db, 7).unwrap();
        assert_eq!(records.get(&record.file_key), Some(&record));
        assert!(downloads_for_course(&db, 8).unwrap().is_empty());

        assert!(is_up_to_date(Some(&record), &current));
        // Modifié sur Moodle depuis le téléchargement.
        assert!(!is_up_to_date(
            Some(&record),
            &file("cours.pdf", "/", Some(2_001), 3)
        ));
        // Jamais téléchargé.
        assert!(!is_up_to_date(None, &current));
        // Sans date : comparaison des tailles.
        assert!(is_up_to_date(
            Some(&DownloadRecord {
                time_modified: None,
                ..record.clone()
            }),
            &file("cours.pdf", "/", None, 3)
        ));

        // Planification : seul le fichier modifié est retéléchargé, la page est ignorée.
        let changed = file("td.pdf", "/", Some(5_000), 9);
        let sections = vec![section(
            "Semaine 1",
            vec![
                module(10, "resource", "Cours", vec![current.clone()]),
                module(12, "resource", "TD", vec![changed.clone()]),
                module(
                    13,
                    "page",
                    "Page",
                    vec![file("index.html", "/", Some(1), 1)],
                ),
            ],
        )];
        let (planned, up_to_date) = plan_sync(&sections, 7, &dir, &records);
        assert_eq!(up_to_date, 1);
        assert_eq!(planned.len(), 1);
        assert_eq!(planned[0].file.file_name, "td.pdf");
        assert_eq!(planned[0].target, dir.join("Semaine 1").join("td.pdf"));

        // Le fichier local est signalé dans le contenu du cours tant qu'il existe.
        let mut annotated = sections.clone();
        annotate_local_paths(&db, 7, &mut annotated).unwrap();
        assert_eq!(
            annotated[0].modules[0].files[0].local_path.as_deref(),
            Some(record.local_path.as_str())
        );
        assert_eq!(annotated[0].modules[1].files[0].local_path, None);

        // Un autre fichier du même nom dans la même section reçoit un nom distinct.
        let taken = unique_target(&db, "7/99/cours.pdf", on_disk.clone()).unwrap();
        assert_eq!(taken, dir.join("cours (2).pdf"));
        assert_eq!(
            unique_target(&db, &record.file_key, on_disk.clone()).unwrap(),
            on_disk
        );

        std::fs::remove_dir_all(&dir).unwrap();
        annotate_local_paths(&db, 7, &mut annotated).unwrap();
        assert_eq!(annotated[0].modules[0].files[0].local_path, None);
    }

    #[test]
    fn progress_messages_are_readable() {
        assert_eq!(progress_message(512, Some(1024)), "50 % (512 o sur 1,0 Ko)");
        assert_eq!(progress_message(1_572_864, None), "1,5 Mo téléchargés");
        assert_eq!(progress_message(10, Some(0)), "10 o téléchargés");
    }
}
