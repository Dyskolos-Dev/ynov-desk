//! Conversion des réponses brutes de Moodle (`api.rs`) vers les types partagés (`models.rs`).
//! Fonctions pures, testées avec les réponses enregistrées dans `fixtures/`.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use scraper::{ElementRef, Html, Node};

use super::api::{
    RawAssignment, RawAssignmentCourse, RawCourseDetails, RawEnrolledCourse, RawEvent, RawFile,
    RawGradeItem, RawModule, RawNotification, RawSection, SiteInfo, SubmissionStatusResponse,
};
use crate::models::{
    Assignment, AuthService, CalendarEvent, Course, CourseModule, CourseSection, EventSource,
    Grade, GradeSource, MoodleFile, MoodleNotification, Session, SubmissionStatus,
};

// ---------------------------------------------------------------------------
// Outils
// ---------------------------------------------------------------------------

/// Horodatage Unix (secondes) → date ; `0` ou négatif (« pas de date » chez Moodle) → `None`.
pub fn timestamp(seconds: Option<i64>) -> Option<DateTime<Utc>> {
    seconds
        .filter(|seconds| *seconds > 0)
        .and_then(|seconds| DateTime::from_timestamp(seconds, 0))
}

/// Éléments HTML qui provoquent un retour à la ligne dans le texte extrait.
const BLOCK_ELEMENTS: &[&str] = &[
    "address",
    "article",
    "blockquote",
    "dd",
    "div",
    "dl",
    "dt",
    "figcaption",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "li",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "tr",
    "ul",
];

/// Texte brut d'un fragment HTML : balises retirées, entités décodées, espaces normalisés,
/// un retour à la ligne par bloc (paragraphe, liste…).
pub fn html_to_text(html: &str) -> String {
    if !html.contains(['<', '&']) {
        return normalize_whitespace(html);
    }
    let fragment = Html::parse_fragment(html);
    let mut out = String::with_capacity(html.len());
    collect_text(fragment.root_element(), &mut out);
    normalize_whitespace(&out)
}

fn collect_text(element: ElementRef<'_>, out: &mut String) {
    for child in element.children() {
        match child.value() {
            Node::Text(text) => out.push_str(text),
            Node::Element(el) => {
                let name = el.name();
                if name == "br" {
                    out.push('\n');
                    continue;
                }
                if matches!(name, "script" | "style" | "template") {
                    continue;
                }
                let block = BLOCK_ELEMENTS.contains(&name);
                if block {
                    out.push('\n');
                }
                if let Some(child) = ElementRef::wrap(child) {
                    collect_text(child, out);
                }
                if block {
                    out.push('\n');
                }
            }
            _ => {}
        }
    }
}

fn normalize_whitespace(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line
            .split(|c: char| c.is_whitespace() || c == '\u{a0}')
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if line.is_empty() && lines.last().is_none_or(String::is_empty) {
            continue;
        }
        lines.push(line);
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

/// Nom affichable : Moodle renvoie des noms passés par `format_string` (entités HTML,
/// balises des filtres multilingues).
pub fn plain_name(raw: &str) -> String {
    html_to_text(raw).replace('\n', " ")
}

/// Texte HTML non vide, sinon `None`.
fn non_empty_html(raw: Option<&str>) -> Option<String> {
    raw.filter(|html| !html_to_text(html).is_empty())
        .map(str::to_owned)
}

/// Texte brut non vide, sinon `None`.
fn non_empty_text(raw: Option<&str>) -> Option<String> {
    raw.map(html_to_text).filter(|text| !text.is_empty())
}

/// Coupe un texte à `max` caractères (avec `…`).
fn truncate(text: String, max: usize) -> String {
    if text.chars().count() <= max {
        return text;
    }
    let mut cut: String = text.chars().take(max).collect();
    cut.truncate(cut.trim_end().len());
    cut.push('…');
    cut
}

/// Une valeur affichée par Moodle qui signifie « pas de note ».
fn is_blank_grade(text: &str) -> bool {
    matches!(text.trim(), "" | "-" | "–")
}

/// `75,00 %` → `75.0`.
pub fn parse_percentage(raw: &str) -> Option<f64> {
    let cleaned: String = html_to_text(raw)
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '%' && *c != '\u{a0}' && *c != '\u{202f}')
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    cleaned.parse().ok()
}

/// Les fichiers des services Web (`/webservice/pluginfile.php/…`) exigent le jeton, qui ne
/// doit pas aller au frontend : pour l'affichage (images de cours), on renvoie l'URL
/// équivalente authentifiée par le cookie de session Moodle de la fenêtre de connexion.
pub fn browser_file_url(url: &str) -> String {
    url.replacen("/webservice/pluginfile.php/", "/pluginfile.php/", 1)
}

// ---------------------------------------------------------------------------
// Session
// ---------------------------------------------------------------------------

pub fn session_from_site_info(info: &SiteInfo, site_url: &str, now: DateTime<Utc>) -> Session {
    let text = |value: &str| Some(plain_name(value)).filter(|value| !value.is_empty());
    Session {
        service: AuthService::Moodle,
        site_url: site_url.to_owned(),
        user_id: Some(info.userid.to_string()),
        username: text(&info.username),
        full_name: text(&info.fullname),
        avatar_url: info
            .userpictureurl
            .as_deref()
            .filter(|url| !url.is_empty())
            .map(browser_file_url),
        authenticated_at: now,
        expires_at: None,
    }
}

// ---------------------------------------------------------------------------
// Cours
// ---------------------------------------------------------------------------

fn first_image(files: &[RawFile]) -> Option<String> {
    files
        .iter()
        .filter(|file| {
            file.mimetype
                .as_deref()
                .is_some_and(|mime| mime.starts_with("image/"))
        })
        .find_map(|file| file.fileurl.as_deref())
        .map(browser_file_url)
}

pub fn map_course(
    raw: &RawEnrolledCourse,
    details: Option<&RawCourseDetails>,
    base_url: &str,
) -> Course {
    let image_url = first_image(&raw.overviewfiles)
        .or_else(|| details.and_then(|details| first_image(&details.overviewfiles)))
        .or_else(|| {
            details
                .and_then(|details| details.courseimage.as_deref())
                .filter(|url| !url.is_empty())
                .map(browser_file_url)
        });
    Course {
        id: raw.id,
        short_name: plain_name(&raw.shortname),
        full_name: plain_name(&raw.fullname),
        summary: non_empty_html(raw.summary.as_deref()),
        category_name: details
            .and_then(|details| details.categoryname.as_deref())
            .map(plain_name)
            .filter(|name| !name.is_empty()),
        image_url,
        view_url: format!("{base_url}/course/view.php?id={}", raw.id),
        progress: raw.progress.map(|progress| progress.clamp(0.0, 100.0)),
        start_date: timestamp(raw.startdate),
        end_date: timestamp(raw.enddate),
        last_access: timestamp(raw.lastaccess),
        is_favourite: raw.isfavourite.unwrap_or(false),
        hidden: raw.hidden.unwrap_or(false),
    }
}

pub fn map_courses(
    raw: &[RawEnrolledCourse],
    details: &[RawCourseDetails],
    base_url: &str,
) -> Vec<Course> {
    let details: HashMap<i64, &RawCourseDetails> =
        details.iter().map(|course| (course.id, course)).collect();
    raw.iter()
        .map(|course| map_course(course, details.get(&course.id).copied(), base_url))
        .collect()
}

// ---------------------------------------------------------------------------
// Contenu d'un cours
// ---------------------------------------------------------------------------

fn map_file(raw: &RawFile) -> Option<MoodleFile> {
    if raw.kind.as_deref().is_some_and(|kind| kind != "file") {
        return None;
    }
    let file_url = raw.fileurl.clone().filter(|url| !url.is_empty())?;
    let file_path = raw
        .filepath
        .clone()
        .filter(|path| !path.is_empty())
        .unwrap_or_else(|| "/".to_owned());
    Some(MoodleFile {
        file_name: raw.filename.clone(),
        file_path,
        file_size: raw.filesize.unwrap_or(0).max(0).unsigned_abs(),
        file_url,
        mime_type: raw.mimetype.clone().filter(|mime| !mime.is_empty()),
        time_modified: timestamp(raw.timemodified),
        local_path: None,
    })
}

fn map_module(raw: &RawModule) -> CourseModule {
    let completed = match (raw.completion, &raw.completiondata) {
        (Some(mode), Some(data)) if mode > 0 => data.state.map(|state| state == 1 || state == 2),
        _ => None,
    };
    CourseModule {
        id: raw.id,
        name: plain_name(&raw.name),
        mod_name: raw.modname.clone(),
        url: raw.url.clone().filter(|url| !url.is_empty()),
        description: non_empty_html(raw.description.as_deref()),
        visible: raw.visible.unwrap_or(true) && raw.uservisible.unwrap_or(true),
        completed,
        files: raw.contents.iter().filter_map(map_file).collect(),
    }
}

pub fn map_sections(raw: &[RawSection]) -> Vec<CourseSection> {
    raw.iter()
        .enumerate()
        .map(|(index, section)| {
            let number = section
                .section
                .and_then(|number| u32::try_from(number).ok())
                .unwrap_or(u32::try_from(index).unwrap_or(u32::MAX));
            let name = Some(plain_name(&section.name))
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| {
                    if number == 0 {
                        "Généralités".to_owned()
                    } else {
                        format!("Section {number}")
                    }
                });
            CourseSection {
                id: section.id,
                number,
                name,
                summary: non_empty_html(section.summary.as_deref()),
                visible: section.visible.unwrap_or(true) && section.uservisible.unwrap_or(true),
                modules: section.modules.iter().map(map_module).collect(),
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Devoirs
// ---------------------------------------------------------------------------

fn submission_status(raw: &str) -> SubmissionStatus {
    match raw {
        "new" => SubmissionStatus::New,
        "draft" => SubmissionStatus::Draft,
        "submitted" => SubmissionStatus::Submitted,
        "reopened" => SubmissionStatus::Reopened,
        _ => SubmissionStatus::Unknown,
    }
}

/// `status = None` : statut de remise indisponible (appel refusé ou en échec).
pub fn map_assignment(
    course: &RawAssignmentCourse,
    raw: &RawAssignment,
    status: Option<&SubmissionStatusResponse>,
    base_url: &str,
) -> Assignment {
    let attempt = status.and_then(|status| status.lastattempt.as_ref());
    let submission_status = match (status, attempt) {
        (None, _) | (Some(_), None) => SubmissionStatus::Unknown,
        (Some(_), Some(attempt)) => attempt
            .teamsubmission
            .as_ref()
            .or(attempt.submission.as_ref())
            .and_then(|submission| submission.status.as_deref())
            .map_or(SubmissionStatus::New, submission_status),
    };
    let grade = status
        .and_then(|status| status.feedback.as_ref())
        .and_then(|feedback| feedback.gradefordisplay.as_deref())
        .map(html_to_text)
        .filter(|grade| !is_blank_grade(grade));
    let graded = grade.is_some() || attempt.and_then(|attempt| attempt.graded) == Some(true);
    let due_date = attempt
        .and_then(|attempt| timestamp(attempt.extensionduedate))
        .or_else(|| timestamp(raw.duedate));

    Assignment {
        id: raw.id,
        course_id: course.id,
        course_name: Some(plain_name(&course.fullname)).filter(|name| !name.is_empty()),
        name: plain_name(&raw.name),
        description: non_empty_html(raw.intro.as_deref()),
        due_date,
        cutoff_date: timestamp(raw.cutoffdate),
        submission_status,
        graded,
        grade,
        url: Some(format!("{base_url}/mod/assign/view.php?id={}", raw.cmid)),
    }
}

// ---------------------------------------------------------------------------
// Notifications
// ---------------------------------------------------------------------------

/// Longueur maximale du texte court d'une notification.
const NOTIFICATION_TEXT_MAX: usize = 400;

pub fn map_notification(raw: &RawNotification) -> MoodleNotification {
    let message = non_empty_text(raw.smallmessage.as_deref())
        .or_else(|| non_empty_text(raw.fullmessage.as_deref()))
        .map(|text| truncate(text, NOTIFICATION_TEXT_MAX));
    MoodleNotification {
        id: raw.id,
        subject: plain_name(&raw.subject),
        message,
        url: raw.contexturl.clone().filter(|url| !url.is_empty()),
        component: raw
            .component
            .clone()
            .filter(|component| !component.is_empty()),
        read: raw.read.unwrap_or(false) || raw.timeread.is_some_and(|time| time > 0),
        created_at: timestamp(raw.timecreated).unwrap_or(DateTime::UNIX_EPOCH),
    }
}

// ---------------------------------------------------------------------------
// Notes
// ---------------------------------------------------------------------------

/// Nom donné au total du cours dans les notes.
pub const COURSE_TOTAL_NAME: &str = "Total du cours";

/// Notes visibles d'un cours : éléments d'évaluation notés (ou commentés) et total du cours.
/// Les totaux de catégorie et les éléments masqués sont ignorés.
pub fn map_grades(course_id: i64, course_name: &str, items: &[RawGradeItem]) -> Vec<Grade> {
    items
        .iter()
        .filter(|item| item.itemtype != "category" && item.gradeishidden != Some(true))
        .filter_map(|item| {
            let display_value = item
                .gradeformatted
                .as_deref()
                .map(html_to_text)
                .filter(|text| !is_blank_grade(text));
            let feedback = non_empty_text(item.feedback.as_deref());
            if item.graderaw.is_none() && display_value.is_none() && feedback.is_none() {
                return None;
            }
            let item_name = if item.itemtype == "course" {
                COURSE_TOTAL_NAME.to_owned()
            } else {
                item.itemname
                    .as_deref()
                    .map(plain_name)
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| "Élément sans nom".to_owned())
            };
            Some(Grade {
                id: format!("moodle-{course_id}-{}", item.id),
                source: GradeSource::Moodle,
                course_id: Some(course_id),
                course_name: course_name.to_owned(),
                item_name,
                period: None,
                value: item.graderaw,
                display_value,
                min: item.grademin,
                max: item.grademax,
                percentage: item
                    .percentageformatted
                    .as_deref()
                    .and_then(parse_percentage),
                coefficient: None,
                feedback,
                graded_at: timestamp(item.gradedategraded),
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Calendrier
// ---------------------------------------------------------------------------

pub fn map_event(raw: &RawEvent) -> CalendarEvent {
    let start = timestamp(Some(raw.timestart)).unwrap_or(DateTime::UNIX_EPOCH);
    let end = raw
        .timeduration
        .filter(|duration| *duration > 0)
        .map(|duration| start + Duration::seconds(duration));
    CalendarEvent {
        id: format!("moodle-{}", raw.id),
        source: EventSource::Moodle,
        subscription_id: None,
        title: plain_name(&raw.name),
        description: non_empty_text(raw.description.as_deref()),
        location: non_empty_text(raw.location.as_deref()),
        start,
        end,
        all_day: false,
        color: None,
        url: raw
            .url
            .clone()
            .or_else(|| raw.viewurl.clone())
            .filter(|url| !url.is_empty()),
        course_id: raw.course.as_ref().map(|course| course.id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moodle::api::{
        ActionEvents, AssignmentsResponse, CoursesByField, GradeItemsResponse, PopupNotifications,
    };
    use crate::moodle::client::parse_ws_response;
    use chrono::TimeZone;
    use serde::de::DeserializeOwned;

    const BASE: &str = "https://moodle.learn.ynov.com";

    fn fixture<T: DeserializeOwned>(name: &str, body: &str) -> T {
        parse_ws_response(name, 200, body).unwrap()
    }

    fn at(seconds: i64) -> Option<DateTime<Utc>> {
        Some(Utc.timestamp_opt(seconds, 0).unwrap())
    }

    #[test]
    fn html_is_turned_into_readable_text() {
        assert_eq!(html_to_text("Simple"), "Simple");
        assert_eq!(html_to_text("R&amp;D &lt;3"), "R&D <3");
        assert_eq!(
            html_to_text("<p>Bonjour&nbsp;à tous,</p><p>Le TP  est <b>en ligne</b>.<br>Merci</p><script>x()</script>"),
            "Bonjour à tous,\n\nLe TP est en ligne.\nMerci"
        );
        assert_eq!(html_to_text("  <div> </div> "), "");
        assert_eq!(
            plain_name(r#"<span lang="fr" class="multilang">Réseaux</span>"#),
            "Réseaux"
        );
    }

    #[test]
    fn small_helpers() {
        assert_eq!(timestamp(Some(0)), None);
        assert_eq!(timestamp(None), None);
        assert_eq!(timestamp(Some(1)), at(1));
        assert_eq!(parse_percentage("75,00 %"), Some(75.0));
        assert_eq!(parse_percentage("12,5&nbsp;%"), Some(12.5));
        assert_eq!(parse_percentage("-"), None);
        assert_eq!(
            browser_file_url(
                "https://m.fr/webservice/pluginfile.php/12/course/overviewfiles/a.png"
            ),
            "https://m.fr/pluginfile.php/12/course/overviewfiles/a.png"
        );
        assert_eq!(truncate("abcdef".into(), 3), "abc…");
        assert_eq!(truncate("abc".into(), 3), "abc");
    }

    #[test]
    fn maps_site_info_to_session() {
        let info: SiteInfo = fixture(
            "core_webservice_get_site_info",
            include_str!("fixtures/core_webservice_get_site_info.json"),
        );
        let now = Utc.with_ymd_and_hms(2026, 12, 3, 9, 0, 0).unwrap();
        let session = session_from_site_info(&info, BASE, now);
        assert_eq!(session.service, AuthService::Moodle);
        assert_eq!(session.site_url, BASE);
        assert_eq!(session.user_id.as_deref(), Some("4242"));
        assert_eq!(session.username.as_deref(), Some("jeanne.dupont@ynov.com"));
        assert_eq!(session.full_name.as_deref(), Some("Jeanne Dupont"));
        assert_eq!(
            session.avatar_url.as_deref(),
            Some("https://moodle.learn.ynov.com/pluginfile.php/98765/user/icon/boost/f1?rev=1234")
        );
        assert_eq!(session.authenticated_at, now);
    }

    #[test]
    fn maps_courses_with_details() {
        let raw: Vec<RawEnrolledCourse> = fixture(
            "core_enrol_get_users_courses",
            include_str!("fixtures/core_enrol_get_users_courses.json"),
        );
        let details: CoursesByField = fixture(
            "core_course_get_courses_by_field",
            include_str!("fixtures/core_course_get_courses_by_field.json"),
        );
        let courses = map_courses(&raw, &details.courses, BASE);
        assert_eq!(courses.len(), 3);

        let web = &courses[0];
        assert_eq!(web.id, 1201);
        assert_eq!(web.short_name, "B3-DEVWEB");
        assert_eq!(web.full_name, "Développement Web & API");
        assert_eq!(
            web.category_name.as_deref(),
            Some("Bachelor 3 Informatique")
        );
        assert_eq!(
            web.image_url.as_deref(),
            Some("https://moodle.learn.ynov.com/pluginfile.php/45001/course/overviewfiles/devweb.jpg")
        );
        assert_eq!(
            web.view_url,
            "https://moodle.learn.ynov.com/course/view.php?id=1201"
        );
        assert_eq!(web.progress, Some(62.5));
        assert_eq!(web.start_date, at(1_788_220_800));
        assert_eq!(web.end_date, None);
        assert_eq!(web.last_access, at(1_796_200_000));
        assert!(web.is_favourite);
        assert!(!web.hidden);
        // Les résumés et consignes restent en HTML (voir models.rs) : le frontend les assainit.
        assert!(web
            .summary
            .as_deref()
            .unwrap()
            .starts_with("<p dir=\"ltr\">"));

        let network = &courses[1];
        assert_eq!(network.progress, None);
        assert_eq!(network.summary, None);
        // Pas de fichier de présentation : motif généré par Moodle.
        assert!(network
            .image_url
            .as_deref()
            .unwrap()
            .starts_with("data:image/svg+xml;base64,"));

        let hidden = &courses[2];
        assert!(hidden.hidden);
        assert_eq!(hidden.category_name, None);
        assert_eq!(hidden.image_url, None);
    }

    #[test]
    fn maps_course_contents() {
        let raw: Vec<RawSection> = fixture(
            "core_course_get_contents",
            include_str!("fixtures/core_course_get_contents.json"),
        );
        let sections = map_sections(&raw);
        assert_eq!(sections.len(), 3);

        let general = &sections[0];
        assert_eq!(general.number, 0);
        assert_eq!(general.name, "Généralités");
        assert_eq!(general.summary, None);
        assert_eq!(general.modules[0].mod_name, "forum");
        assert!(general.modules[0].files.is_empty());

        let week = &sections[1];
        assert_eq!(week.name, "Semaine 1 : HTTP & REST");
        assert!(week.summary.is_some());
        let slides = &week.modules[0];
        assert_eq!(slides.mod_name, "resource");
        assert_eq!(slides.completed, Some(true));
        assert_eq!(slides.files.len(), 1);
        let file = &slides.files[0];
        assert_eq!(file.file_name, "cours-http.pdf");
        assert_eq!(file.file_path, "/");
        assert_eq!(file.file_size, 1_048_576);
        assert_eq!(file.mime_type.as_deref(), Some("application/pdf"));
        assert_eq!(file.time_modified, at(1_788_300_000));
        assert_eq!(file.local_path, None);
        assert!(file.file_url.contains("/webservice/pluginfile.php/"));

        let folder = &week.modules[1];
        assert_eq!(folder.mod_name, "folder");
        assert_eq!(folder.completed, None);
        assert_eq!(folder.files.len(), 2);
        assert_eq!(folder.files[1].file_path, "/corrections/");

        // Les liens (`type: url`) ne sont pas des fichiers.
        let link = &week.modules[2];
        assert_eq!(link.mod_name, "url");
        assert!(link.files.is_empty());

        let assign = &week.modules[3];
        assert_eq!(assign.completed, Some(false));

        let hidden = &sections[2];
        assert_eq!(hidden.name, "Section 2");
        assert!(!hidden.visible);
        assert!(!hidden.modules[0].visible);
    }

    #[test]
    fn maps_assignments_and_their_status() {
        let raw: AssignmentsResponse = fixture(
            "mod_assign_get_assignments",
            include_str!("fixtures/mod_assign_get_assignments.json"),
        );
        let submitted: SubmissionStatusResponse = fixture(
            "mod_assign_get_submission_status",
            include_str!("fixtures/mod_assign_get_submission_status_submitted.json"),
        );
        let graded: SubmissionStatusResponse = fixture(
            "mod_assign_get_submission_status",
            include_str!("fixtures/mod_assign_get_submission_status_graded.json"),
        );
        let fresh: SubmissionStatusResponse = fixture(
            "mod_assign_get_submission_status",
            include_str!("fixtures/mod_assign_get_submission_status_new.json"),
        );
        let course = &raw.courses[0];

        let first = map_assignment(course, &course.assignments[0], Some(&submitted), BASE);
        assert_eq!(first.id, 501);
        assert_eq!(first.course_id, 1201);
        assert_eq!(
            first.course_name.as_deref(),
            Some("Développement Web & API")
        );
        assert_eq!(first.name, "TP noté : API REST");
        assert!(first
            .description
            .as_deref()
            .unwrap()
            .starts_with("<p dir=\"ltr\">"));
        assert_eq!(first.due_date, at(1_796_896_800));
        assert_eq!(first.cutoff_date, at(1_796_983_200));
        assert_eq!(first.submission_status, SubmissionStatus::Submitted);
        assert!(!first.graded);
        assert_eq!(first.grade, None);
        assert_eq!(
            first.url.as_deref(),
            Some("https://moodle.learn.ynov.com/mod/assign/view.php?id=9001")
        );

        let second = map_assignment(course, &course.assignments[1], Some(&graded), BASE);
        assert_eq!(second.submission_status, SubmissionStatus::Submitted);
        assert!(second.graded);
        assert_eq!(second.grade.as_deref(), Some("15,50 / 20,00"));
        assert_eq!(second.due_date, at(1_794_000_000));
        assert_eq!(second.cutoff_date, None);

        // Statut « new » avec prolongation : la date limite est celle de la prolongation.
        let other_course = &raw.courses[1];
        let third = map_assignment(
            other_course,
            &other_course.assignments[0],
            Some(&fresh),
            BASE,
        );
        assert_eq!(third.submission_status, SubmissionStatus::New);
        assert_eq!(third.due_date, at(1_797_500_000));
        assert_eq!(third.description, None);

        let unknown = map_assignment(other_course, &other_course.assignments[0], None, BASE);
        assert_eq!(unknown.submission_status, SubmissionStatus::Unknown);
        assert!(!unknown.graded);
    }

    #[test]
    fn maps_notifications() {
        let raw: PopupNotifications = fixture(
            "message_popup_get_popup_notifications",
            include_str!("fixtures/message_popup_get_popup_notifications.json"),
        );
        let notifications: Vec<MoodleNotification> =
            raw.notifications.iter().map(map_notification).collect();
        assert_eq!(notifications.len(), 3);

        let graded = &notifications[0];
        assert_eq!(graded.id, 88003);
        assert_eq!(
            graded.subject,
            "Votre devoir « Rapport réseau » a été évalué"
        );
        assert_eq!(
            graded.message.as_deref(),
            Some("Votre travail pour le devoir « Rapport réseau » a été évalué.")
        );
        assert_eq!(
            graded.url.as_deref(),
            Some("https://moodle.learn.ynov.com/mod/assign/view.php?id=9002")
        );
        assert_eq!(graded.component.as_deref(), Some("mod_assign"));
        assert!(!graded.read);
        assert_eq!(Some(graded.created_at), at(1_796_250_000));

        // Pas de message court : texte complet, sans HTML.
        let forum = &notifications[1];
        assert_eq!(
            forum.message.as_deref(),
            Some("Nouveau sujet : planning des soutenances\nRendez-vous lundi.")
        );
        assert!(forum.read);

        let empty = &notifications[2];
        assert_eq!(empty.message, None);
        assert_eq!(empty.url, None);
    }

    #[test]
    fn maps_grade_items() {
        let raw: GradeItemsResponse = fixture(
            "gradereport_user_get_grade_items",
            include_str!("fixtures/gradereport_user_get_grade_items.json"),
        );
        let user = &raw.usergrades[0];
        let grades = map_grades(user.courseid, "Développement Web & API", &user.gradeitems);
        // Catégorie, élément masqué et élément non noté sans commentaire sont ignorés.
        let names: Vec<&str> = grades
            .iter()
            .map(|grade| grade.item_name.as_str())
            .collect();
        assert_eq!(
            names,
            ["TP noté : API REST", "Participation", "Total du cours"]
        );

        let tp = &grades[0];
        assert_eq!(tp.id, "moodle-1201-7001");
        assert_eq!(tp.source, GradeSource::Moodle);
        assert_eq!(tp.course_id, Some(1201));
        assert_eq!(tp.course_name, "Développement Web & API");
        assert_eq!(tp.value, Some(15.5));
        assert_eq!(tp.display_value.as_deref(), Some("15,50"));
        assert_eq!(tp.min, Some(0.0));
        assert_eq!(tp.max, Some(20.0));
        assert_eq!(tp.percentage, Some(77.5));
        assert_eq!(
            tp.feedback.as_deref(),
            Some("Bon travail, pensez aux tests.")
        );
        assert_eq!(tp.graded_at, at(1_796_100_000));
        assert_eq!(tp.coefficient, None);

        // Note sous forme de lettre, sans valeur numérique.
        let participation = &grades[1];
        assert_eq!(participation.value, None);
        assert_eq!(participation.display_value.as_deref(), Some("A"));
        assert_eq!(participation.percentage, None);

        let total = &grades[2];
        assert_eq!(total.value, Some(14.25));
        assert_eq!(total.display_value.as_deref(), Some("14,25"));
    }

    #[test]
    fn maps_action_events() {
        let raw: ActionEvents = fixture(
            "core_calendar_get_action_events_by_timesort",
            include_str!("fixtures/core_calendar_get_action_events_by_timesort.json"),
        );
        let due = map_event(&raw.events[0]);
        assert_eq!(due.id, "moodle-31001");
        assert_eq!(due.source, EventSource::Moodle);
        assert_eq!(due.title, "TP noté : API REST est à remettre");
        assert_eq!(
            due.description.as_deref(),
            Some("Rendre le dépôt Git et le rapport.")
        );
        assert_eq!(due.location, None);
        assert_eq!(Some(due.start), at(1_796_896_800));
        assert_eq!(due.end, None);
        assert!(!due.all_day);
        assert_eq!(
            due.url.as_deref(),
            Some("https://moodle.learn.ynov.com/mod/assign/view.php?id=9001")
        );
        assert_eq!(due.course_id, Some(1201));

        let quiz = map_event(&raw.events[1]);
        assert_eq!(quiz.location.as_deref(), Some("Salle 204"));
        assert_eq!(quiz.end, Some(quiz.start + Duration::minutes(45)));
    }
}
