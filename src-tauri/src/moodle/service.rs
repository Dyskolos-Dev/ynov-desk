//! Données Moodle pour les commandes : appel au site, mise en cache dans SQLite, et réponse
//! depuis le cache quand Moodle est injoignable (hors ligne).
//!
//! Chaque lecture interroge d'abord Moodle. En cas d'erreur réseau (`network`), la dernière
//! réponse enregistrée est servie ; une erreur `notAuthenticated` (jeton refusé) fait oublier
//! la session (voir `auth::moodle_token_rejected`) et n'est jamais masquée par le cache.

use std::cmp::Ordering;
use std::future::Future;

use chrono::{DateTime, Utc};
use futures_util::stream::{self, StreamExt};
use rusqlite::params;
use serde::de::DeserializeOwned;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::api::{self, RawAssignment, RawAssignmentCourse, RawEvent};
use super::client::MoodleClient;
use super::mapping;
use crate::auth::{self, MoodleCredentials};
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{Assignment, CalendarEvent, Course, CourseSection, Grade, MoodleNotification};

/// Clés du cache (préfixe [`super::CACHE_PREFIX`]).
pub const COURSES_KEY: &str = "moodle:courses";
pub const ASSIGNMENTS_KEY: &str = "moodle:assignments";
pub const NOTIFICATIONS_KEY: &str = "moodle:notifications";

pub fn contents_key(course_id: i64) -> String {
    format!("moodle:contents:{course_id}")
}

pub fn grades_key(course_id: Option<i64>) -> String {
    match course_id {
        Some(id) => format!("moodle:grades:{id}"),
        None => "moodle:grades:all".to_owned(),
    }
}

/// Appels simultanés au plus vers Moodle pour les requêtes par élément.
const CONCURRENCY: usize = 6;

/// Accès authentifié à Moodle.
pub struct Api {
    app: AppHandle,
    client: MoodleClient,
    credentials: MoodleCredentials,
}

impl Api {
    /// `notAuthenticated` si l'utilisateur n'est pas connecté.
    pub fn connect(app: &AppHandle) -> AppResult<Self> {
        let credentials = auth::moodle_credentials(app)?;
        let client = MoodleClient::new(
            super::http_client(app)?,
            credentials.site_url(),
            credentials.token(),
        );
        Ok(Self {
            app: app.clone(),
            client,
            credentials,
        })
    }

    pub fn app(&self) -> &AppHandle {
        &self.app
    }

    pub fn client(&self) -> &MoodleClient {
        &self.client
    }

    pub fn base_url(&self) -> &str {
        self.client.base_url()
    }

    pub fn user_id(&self) -> AppResult<i64> {
        self.credentials.user_id()
    }

    /// Laisse passer `result` ; si Moodle a refusé le jeton, oublie la session.
    pub fn checked<T>(&self, result: AppResult<T>) -> AppResult<T> {
        if let Err(AppError::NotAuthenticated(_)) = &result {
            auth::moodle_token_rejected(&self.app, self.client.token());
        }
        result
    }
}

/// `true` pour les erreurs qui doivent interrompre une série d'appels (session perdue ou
/// site injoignable) plutôt que d'ignorer l'élément concerné.
fn is_fatal(err: &AppError) -> bool {
    matches!(err, AppError::NotAuthenticated(_) | AppError::Network(_))
}

/// Interroge Moodle avec `fetch` ; en cas de succès, met la réponse en cache sous `key` ;
/// en cas d'erreur réseau, sert la dernière réponse en cache si elle existe.
async fn online_or_cached<T>(
    api: &Api,
    key: &str,
    fetch: impl Future<Output = AppResult<T>>,
) -> AppResult<T>
where
    T: Serialize + DeserializeOwned,
{
    let result = api.checked(fetch.await);
    let db = api.app.state::<Db>();
    serve(&db, key, result)
}

/// Partie synchrone de [`online_or_cached`] (testable sans réseau).
pub fn serve<T>(db: &Db, key: &str, result: AppResult<T>) -> AppResult<T>
where
    T: Serialize + DeserializeOwned,
{
    match result {
        Ok(value) => {
            if let Err(err) = db.cache_put(key, &value, None) {
                log::warn!("mise en cache de {key} impossible : {err}");
            }
            Ok(value)
        }
        Err(AppError::Network(message)) => match db.cache_get::<T>(key) {
            Ok(Some(cached)) => {
                log::info!(
                    "Moodle injoignable ({message}) : {key} servi depuis le cache du {}",
                    cached.fetched_at
                );
                Ok(cached.value)
            }
            Ok(None) => Err(AppError::Network(message)),
            Err(err) => {
                log::warn!("lecture du cache {key} impossible : {err}");
                Err(AppError::Network(message))
            }
        },
        Err(err) => Err(err),
    }
}

// ---------------------------------------------------------------------------
// Cours
// ---------------------------------------------------------------------------

async fn fetch_courses(api: &Api) -> AppResult<Vec<Course>> {
    let raw = api::users_courses(api.client(), api.user_id()?).await?;
    let ids: Vec<i64> = raw.iter().map(|course| course.id).collect();
    // Catégorie et image : complément facultatif, un refus n'empêche pas la liste.
    let details = if ids.is_empty() {
        Vec::new()
    } else {
        match api::courses_by_ids(api.client(), &ids).await {
            Ok(details) => details.courses,
            Err(err) if is_fatal(&err) => return Err(err),
            Err(err) => {
                log::info!("détails des cours indisponibles : {err}");
                Vec::new()
            }
        }
    };
    Ok(mapping::map_courses(&raw, &details, api.base_url()))
}

/// Cours auxquels l'utilisateur est inscrit.
pub async fn courses(app: &AppHandle) -> AppResult<Vec<Course>> {
    let api = Api::connect(app)?;
    courses_with(&api).await
}

async fn courses_with(api: &Api) -> AppResult<Vec<Course>> {
    online_or_cached(api, COURSES_KEY, fetch_courses(api)).await
}

/// Nom d'un cours pour les dossiers de téléchargement et les notes : cache, sinon Moodle,
/// sinon « Cours <id> ».
pub async fn course_name(api: &Api, course_id: i64) -> String {
    let cached = api
        .app
        .state::<Db>()
        .cache_get::<Vec<Course>>(COURSES_KEY)
        .ok()
        .flatten()
        .map(|cached| cached.value);
    let find = |courses: &[Course]| {
        courses
            .iter()
            .find(|course| course.id == course_id)
            .map(|course| course.full_name.clone())
    };
    if let Some(name) = cached.as_deref().and_then(find) {
        return name;
    }
    let fetched = match courses_with(api).await {
        Ok(courses) => find(&courses),
        Err(err) => {
            log::info!("nom du cours {course_id} indisponible : {err}");
            None
        }
    };
    fetched.unwrap_or_else(|| format!("Cours {course_id}"))
}

// ---------------------------------------------------------------------------
// Contenu d'un cours
// ---------------------------------------------------------------------------

async fn fetch_contents(api: &Api, course_id: i64) -> AppResult<Vec<CourseSection>> {
    let raw = api::course_contents(api.client(), course_id).await?;
    Ok(mapping::map_sections(&raw))
}

/// Sections d'un cours, avec le chemin local des fichiers déjà téléchargés.
pub async fn course_contents(app: &AppHandle, course_id: i64) -> AppResult<Vec<CourseSection>> {
    let api = Api::connect(app)?;
    let mut sections = online_or_cached(
        &api,
        &contents_key(course_id),
        fetch_contents(&api, course_id),
    )
    .await?;
    super::files::annotate_local_paths(&app.state::<Db>(), course_id, &mut sections)?;
    Ok(sections)
}

/// Sections d'un cours lues sur Moodle (sans repli sur le cache), cache mis à jour.
pub async fn fresh_course_contents(api: &Api, course_id: i64) -> AppResult<Vec<CourseSection>> {
    let sections = api.checked(fetch_contents(api, course_id).await)?;
    if let Err(err) = api
        .app
        .state::<Db>()
        .cache_put(&contents_key(course_id), &sections, None)
    {
        log::warn!("mise en cache du contenu du cours {course_id} impossible : {err}");
    }
    Ok(sections)
}

/// Sections d'un cours depuis le cache, sinon depuis Moodle.
pub async fn known_course_contents(api: &Api, course_id: i64) -> AppResult<Vec<CourseSection>> {
    let cached = api
        .app
        .state::<Db>()
        .cache_get::<Vec<CourseSection>>(&contents_key(course_id))?;
    match cached {
        Some(cached) => Ok(cached.value),
        None => fresh_course_contents(api, course_id).await,
    }
}

// ---------------------------------------------------------------------------
// Devoirs
// ---------------------------------------------------------------------------

/// Échéance la plus proche d'abord, devoirs sans date à la fin.
fn by_due_date(a: &Assignment, b: &Assignment) -> Ordering {
    match (a.due_date, b.due_date) {
        (Some(a_due), Some(b_due)) => a_due.cmp(&b_due),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => a.name.cmp(&b.name),
    }
}

async fn fetch_assignments(api: &Api) -> AppResult<Vec<Assignment>> {
    let response = api::assignments(api.client()).await?;
    let pairs: Vec<(&RawAssignmentCourse, &RawAssignment)> = response
        .courses
        .iter()
        .flat_map(|course| {
            course
                .assignments
                .iter()
                .map(move |assignment| (course, assignment))
        })
        .collect();

    // Futures sans emprunt (client cloné, identifiants copiés) : elles doivent être `Send`.
    let client = api.client().clone();
    let ids: Vec<i64> = pairs.iter().map(|(_, assignment)| assignment.id).collect();
    let statuses: Vec<AppResult<api::SubmissionStatusResponse>> = stream::iter(ids)
        .map(move |id| {
            let client = client.clone();
            async move { api::submission_status(&client, id).await }
        })
        .buffered(CONCURRENCY)
        .collect()
        .await;

    let mut assignments = Vec::with_capacity(pairs.len());
    for ((course, assignment), status) in pairs.iter().zip(statuses) {
        let status = match status {
            Ok(status) => Some(status),
            Err(err) if is_fatal(&err) => return Err(err),
            Err(err) => {
                log::info!("statut du devoir {} indisponible : {err}", assignment.id);
                None
            }
        };
        assignments.push(mapping::map_assignment(
            course,
            assignment,
            status.as_ref(),
            api.base_url(),
        ));
    }
    assignments.sort_by(by_due_date);
    Ok(assignments)
}

/// Devoirs de tous les cours, avec l'état de remise et la note de l'utilisateur.
pub async fn assignments(app: &AppHandle) -> AppResult<Vec<Assignment>> {
    let api = Api::connect(app)?;
    online_or_cached(&api, ASSIGNMENTS_KEY, fetch_assignments(&api)).await
}

// ---------------------------------------------------------------------------
// Notifications
// ---------------------------------------------------------------------------

async fn fetch_notifications(api: &Api) -> AppResult<Vec<MoodleNotification>> {
    let response = api::popup_notifications(api.client(), api.user_id()?).await?;
    let mut notifications: Vec<MoodleNotification> = response
        .notifications
        .iter()
        .map(mapping::map_notification)
        .collect();
    notifications.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
    Ok(notifications)
}

/// Notifications, les plus récentes d'abord.
pub async fn notifications(app: &AppHandle) -> AppResult<Vec<MoodleNotification>> {
    let api = Api::connect(app)?;
    notifications_with(&api).await
}

pub async fn notifications_with(api: &Api) -> AppResult<Vec<MoodleNotification>> {
    online_or_cached(api, NOTIFICATIONS_KEY, fetch_notifications(api)).await
}

// ---------------------------------------------------------------------------
// Notes
// ---------------------------------------------------------------------------

async fn fetch_grades(api: &Api, course_id: Option<i64>) -> AppResult<Vec<Grade>> {
    let user_id = api.user_id()?;
    let courses: Vec<(i64, String)> = match course_id {
        Some(id) => vec![(id, course_name(api, id).await)],
        None => fetch_courses(api)
            .await?
            .into_iter()
            .map(|course| (course.id, course.full_name))
            .collect(),
    };

    let client = api.client().clone();
    let ids: Vec<i64> = courses.iter().map(|(id, _)| *id).collect();
    let responses: Vec<AppResult<api::GradeItemsResponse>> = stream::iter(ids)
        .map(move |id| {
            let client = client.clone();
            async move { api::grade_items(&client, id, user_id).await }
        })
        .buffered(CONCURRENCY)
        .collect()
        .await;

    let mut grades = Vec::new();
    for ((id, name), response) in courses.iter().zip(responses) {
        match response {
            Ok(response) => {
                for user in response.usergrades {
                    grades.extend(mapping::map_grades(*id, name, &user.gradeitems));
                }
            }
            // Un cours demandé explicitement : l'erreur est la réponse.
            Err(err) if course_id.is_some() || is_fatal(&err) => return Err(err),
            // Carnet de notes masqué ou indisponible dans un cours : on passe au suivant.
            Err(err) => log::info!("notes du cours {id} indisponibles : {err}"),
        }
    }
    Ok(grades)
}

/// Notes d'un cours, ou de tous les cours.
pub async fn grades(app: &AppHandle, course_id: Option<i64>) -> AppResult<Vec<Grade>> {
    let api = Api::connect(app)?;
    grades_with(&api, course_id).await
}

pub async fn grades_with(api: &Api, course_id: Option<i64>) -> AppResult<Vec<Grade>> {
    online_or_cached(api, &grades_key(course_id), fetch_grades(api, course_id)).await
}

// ---------------------------------------------------------------------------
// Échéances (calendrier)
// ---------------------------------------------------------------------------

/// Remplace les événements enregistrés dont l'échéance est dans `[from, to]` par `events`
/// (`(échéance en secondes, événement)`).
pub fn store_events(
    db: &Db,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    events: &[(i64, i64, CalendarEvent)],
) -> AppResult<()> {
    let mut rows = Vec::with_capacity(events.len());
    for (id, sort_time, event) in events {
        rows.push((*id, *sort_time, serde_json::to_string(event)?));
    }
    db.with_transaction(|tx| {
        tx.execute(
            "DELETE FROM moodle_events WHERE timesort >= ?1 AND timesort <= ?2",
            params![from.timestamp(), to.timestamp()],
        )?;
        for (id, sort_time, json) in &rows {
            tx.execute(
                "INSERT INTO moodle_events (id, timesort, event) VALUES (?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET timesort = excluded.timesort, event = excluded.event",
                params![id, sort_time, json],
            )?;
        }
        Ok(())
    })
}

/// Événements enregistrés dont l'échéance est dans `[from, to]`.
pub fn stored_events(
    db: &Db,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<CalendarEvent>> {
    let rows: Vec<String> = db.with_conn(|conn| {
        let mut statement = conn.prepare(
            "SELECT event FROM moodle_events WHERE timesort >= ?1 AND timesort <= ?2
             ORDER BY timesort, id",
        )?;
        let rows = statement.query_map(params![from.timestamp(), to.timestamp()], |row| {
            row.get::<_, String>(0)
        })?;
        rows.collect()
    })?;
    rows.iter()
        .map(|json| serde_json::from_str(json).map_err(AppError::from))
        .collect()
}

/// Échéances Moodle (devoirs, tests…) entre `from` et `to`, enregistrées pour l'affichage
/// hors ligne ; hors ligne, les dernières échéances connues de la période.
pub async fn upcoming_events(
    app: &AppHandle,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<CalendarEvent>> {
    if to < from {
        return Err(AppError::InvalidInput(
            "La fin de la période précède son début.".into(),
        ));
    }
    let api = Api::connect(app)?;
    match refresh_events(&api, from, to).await {
        Ok(raw) => Ok(raw.iter().map(mapping::map_event).collect()),
        Err(AppError::Network(message)) => {
            log::info!("Moodle injoignable ({message}) : échéances servies depuis la base");
            stored_events(&app.state::<Db>(), from, to)
        }
        Err(err) => Err(err),
    }
}

/// Échéances brutes de `[from, to]` lues sur Moodle, et enregistrées pour le hors ligne.
pub async fn refresh_events(
    api: &Api,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<RawEvent>> {
    let raw = api.checked(api::action_events(api.client(), from, to).await)?;
    let events: Vec<(i64, i64, CalendarEvent)> = raw
        .iter()
        .map(|event| (event.id, event.sort_time(), mapping::map_event(event)))
        .collect();
    if let Err(err) = store_events(&api.app.state::<Db>(), from, to, &events) {
        log::warn!("enregistrement des échéances Moodle impossible : {err}");
    }
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::EventSource;
    use chrono::TimeZone;

    fn db() -> Db {
        let db = Db::open_in_memory().unwrap();
        db.migrate(super::super::NAMESPACE, super::super::MIGRATIONS)
            .unwrap();
        db
    }

    fn event(id: i64, start: i64) -> CalendarEvent {
        CalendarEvent {
            id: format!("moodle-{id}"),
            source: EventSource::Moodle,
            subscription_id: None,
            title: format!("Échéance {id}"),
            description: None,
            location: None,
            start: Utc.timestamp_opt(start, 0).unwrap(),
            end: None,
            all_day: false,
            color: None,
            url: None,
            course_id: Some(1),
        }
    }

    fn at(seconds: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(seconds, 0).unwrap()
    }

    #[test]
    fn serves_fresh_data_and_falls_back_to_cache_when_offline() {
        let db = db();
        let offline = || Err::<Vec<u32>, _>(AppError::Network("hors ligne".into()));

        // Rien en cache : l'erreur réseau remonte.
        assert_eq!(
            serve(&db, "moodle:test", offline()).unwrap_err().kind(),
            "network"
        );

        assert_eq!(
            serve(&db, "moodle:test", Ok(vec![1, 2])).unwrap(),
            vec![1, 2]
        );
        assert_eq!(serve(&db, "moodle:test", offline()).unwrap(), vec![1, 2]);

        // Une session refusée n'est jamais masquée par le cache.
        let expired = Err::<Vec<u32>, _>(AppError::NotAuthenticated("expirée".into()));
        assert_eq!(
            serve(&db, "moodle:test", expired).unwrap_err().kind(),
            "notAuthenticated"
        );
        // Pas plus qu'une erreur de format.
        let parse = Err::<Vec<u32>, _>(AppError::Parse("illisible".into()));
        assert_eq!(
            serve(&db, "moodle:test", parse).unwrap_err().kind(),
            "parse"
        );
    }

    #[test]
    fn cache_keys_are_namespaced() {
        assert!(contents_key(3).starts_with(super::super::CACHE_PREFIX));
        assert_eq!(grades_key(Some(3)), "moodle:grades:3");
        assert_eq!(grades_key(None), "moodle:grades:all");
    }

    #[test]
    fn events_are_replaced_per_period_and_read_back_offline() {
        let db = db();
        let (from, to) = (at(1_000), at(2_000));
        store_events(
            &db,
            from,
            to,
            &[(1, 1_100, event(1, 1_100)), (2, 1_900, event(2, 1_900))],
        )
        .unwrap();
        store_events(&db, at(5_000), at(6_000), &[(3, 5_500, event(3, 5_500))]).unwrap();

        let stored = stored_events(&db, from, to).unwrap();
        assert_eq!(stored, vec![event(1, 1_100), event(2, 1_900)]);

        // L'événement 1 a été remis : Moodle ne le renvoie plus pour la période.
        store_events(&db, from, to, &[(2, 1_900, event(2, 1_900))]).unwrap();
        assert_eq!(stored_events(&db, from, to).unwrap(), vec![event(2, 1_900)]);
        // Les autres périodes ne sont pas touchées.
        assert_eq!(
            stored_events(&db, at(0), at(10_000)).unwrap(),
            vec![event(2, 1_900), event(3, 5_500)]
        );
    }

    #[test]
    fn assignments_are_sorted_by_due_date() {
        let assignment = |name: &str, due: Option<i64>| Assignment {
            id: 0,
            course_id: 1,
            course_name: None,
            name: name.into(),
            description: None,
            due_date: due.map(at),
            cutoff_date: None,
            submission_status: crate::models::SubmissionStatus::New,
            graded: false,
            grade: None,
            url: None,
        };
        let mut list = [
            assignment("sans date", None),
            assignment("tard", Some(300)),
            assignment("tôt", Some(100)),
        ];
        list.sort_by(by_due_date);
        let names: Vec<&str> = list.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["tôt", "tard", "sans date"]);
    }
}
