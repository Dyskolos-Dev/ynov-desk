//! Commandes Moodle. Toutes renvoient `notAuthenticated` si l'utilisateur n'est pas connecté
//! (ou si Moodle refuse le jeton) ; hors ligne, les données lues renvoient la dernière
//! réponse enregistrée (voir `service.rs`).

use tauri::AppHandle;

use super::{files, service};
use crate::error::AppResult;
use crate::models::{
    Assignment, Course, CourseSection, Grade, MoodleFile, MoodleNotification, SyncStatus,
};

/// Cours auxquels l'utilisateur est inscrit.
#[tauri::command]
pub async fn list_courses(app: AppHandle) -> AppResult<Vec<Course>> {
    service::courses(&app).await
}

/// Sections et modules d'un cours ; `localPath` indique les fichiers déjà téléchargés.
#[tauri::command]
pub async fn get_course_contents(app: AppHandle, course_id: i64) -> AppResult<Vec<CourseSection>> {
    service::course_contents(&app, course_id).await
}

/// Télécharge un fichier de cours et renvoie son chemin local absolu. L'avancement est émis
/// avec l'événement `sync-progress`.
#[tauri::command]
pub async fn download_file(app: AppHandle, course_id: i64, file: MoodleFile) -> AppResult<String> {
    files::download_file(&app, course_id, file).await
}

/// Télécharge les fichiers nouveaux ou modifiés d'un cours dans le dossier de téléchargement.
/// L'avancement est émis avec l'événement `sync-progress`.
#[tauri::command]
pub async fn sync_course_files(app: AppHandle, course_id: i64) -> AppResult<SyncStatus> {
    files::sync_course_files(&app, course_id).await
}

/// Devoirs de tous les cours, échéance la plus proche d'abord.
#[tauri::command]
pub async fn list_assignments(app: AppHandle) -> AppResult<Vec<Assignment>> {
    service::assignments(&app).await
}

/// Notifications Moodle, les plus récentes d'abord.
#[tauri::command]
pub async fn list_notifications(app: AppHandle) -> AppResult<Vec<MoodleNotification>> {
    service::notifications(&app).await
}

/// Notes Moodle d'un cours, ou de tous les cours si `course_id` est `None`.
#[tauri::command]
pub async fn list_grades(app: AppHandle, course_id: Option<i64>) -> AppResult<Vec<Grade>> {
    service::grades(&app, course_id).await
}
