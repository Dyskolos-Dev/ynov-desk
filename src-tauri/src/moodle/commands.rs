//! Commandes Moodle (à implémenter).

use crate::error::{AppError, AppResult};
use crate::models::{
    Assignment, Course, CourseSection, Grade, MoodleFile, MoodleNotification, SyncStatus,
};

/// Cours auxquels l'utilisateur est inscrit.
#[tauri::command]
pub async fn list_courses() -> AppResult<Vec<Course>> {
    Err(AppError::NotImplemented)
}

/// Sections et modules d'un cours.
#[tauri::command]
pub async fn get_course_contents(course_id: i64) -> AppResult<Vec<CourseSection>> {
    let _ = course_id;
    Err(AppError::NotImplemented)
}

/// Télécharge un fichier de cours et renvoie son chemin local absolu.
#[tauri::command]
pub async fn download_file(course_id: i64, file: MoodleFile) -> AppResult<String> {
    let _ = (course_id, file);
    Err(AppError::NotImplemented)
}

/// Télécharge les fichiers nouveaux ou modifiés d'un cours dans le dossier de téléchargement.
#[tauri::command]
pub async fn sync_course_files(course_id: i64) -> AppResult<SyncStatus> {
    let _ = course_id;
    Err(AppError::NotImplemented)
}

/// Devoirs de tous les cours.
#[tauri::command]
pub async fn list_assignments() -> AppResult<Vec<Assignment>> {
    Err(AppError::NotImplemented)
}

/// Notifications Moodle, les plus récentes d'abord.
#[tauri::command]
pub async fn list_notifications() -> AppResult<Vec<MoodleNotification>> {
    Err(AppError::NotImplemented)
}

/// Notes Moodle d'un cours, ou de tous les cours si `course_id` est `None`.
#[tauri::command]
pub async fn list_grades(course_id: Option<i64>) -> AppResult<Vec<Grade>> {
    let _ = course_id;
    Err(AppError::NotImplemented)
}
