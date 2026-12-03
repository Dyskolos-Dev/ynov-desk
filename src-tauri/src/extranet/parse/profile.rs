//! Page « profil » : fiche de l'étudiant.
//!
//! HTML : paires libellé/valeur (voir [`labelled_values`]) + photo (`img.avatar`…).
//! JSON : objet racine, ou sous `student` / `profile` / `user` / `etudiant`.

use scraper::{Html, Selector};
use url::Url;

use super::records::{json_object, labelled_values, looks_like_json, Record};
use crate::models::ExtranetProfile;

const LAST_NAME: &[&str] = &[
    "nom",
    "nom de famille",
    "last name",
    "lastname",
    "family name",
];
const FIRST_NAME: &[&str] = &["prenom", "prenoms", "first name", "firstname", "given name"];
const FULL_NAME: &[&str] = &[
    "nom complet",
    "nom et prenom",
    "nom prenom",
    "prenom nom",
    "etudiant",
    "identite",
    "full name",
    "display name",
];
const EMAIL: &[&str] = &[
    "email",
    "e mail",
    "mail",
    "adresse email",
    "adresse e mail",
    "adresse mail",
    "courriel",
];
const PROGRAM: &[&str] = &[
    "formation",
    "programme",
    "cursus",
    "filiere",
    "diplome",
    "specialite",
    "program",
    "program name",
];
const CAMPUS: &[&str] = &["campus", "site", "ecole", "etablissement", "campus name"];
const ACADEMIC_YEAR: &[&str] = &[
    "promotion",
    "promo",
    "annee",
    "niveau",
    "classe",
    "annee scolaire",
    "annee universitaire",
    "academic year",
    "groupe",
];
const STUDENT_ID: &[&str] = &[
    "identifiant",
    "numero etudiant",
    "n etudiant",
    "no etudiant",
    "matricule",
    "id etudiant",
    "student id",
    "id",
];
const PHOTO: &[&str] = &["photo", "photo url", "avatar", "avatar url", "picture"];
/// Sélecteurs de la photo d'identité (HTML).
const PHOTO_SELECTOR: &str = "img.avatar, img.photo, img.profile-photo, img.profile-picture, \
     .avatar img, .photo img, .profile-photo img, img[alt*='Photo'], img[alt*='photo']";

/// Lit la page profil. `base` sert à rendre absolue l'URL de la photo.
pub fn parse_profile(body: &str, base: &Url) -> Result<ExtranetProfile, String> {
    let (record, photo) = if looks_like_json(body) {
        (
            json_object(body, &["student", "profile", "user", "etudiant", "data"])?,
            None,
        )
    } else {
        let document = Html::parse_document(body);
        let photo = Selector::parse(PHOTO_SELECTOR)
            .ok()
            .and_then(|selector| document.select(&selector).next())
            .and_then(|img| img.attr("src").map(str::to_owned));
        (labelled_values(&document), photo)
    };
    profile_from(&record, photo, base)
}

fn profile_from(
    record: &Record,
    photo: Option<String>,
    base: &Url,
) -> Result<ExtranetProfile, String> {
    // « nom » seul : correspondance exacte, pour ne pas confondre avec « nom complet ».
    let mut first_name = record.get_exact(FIRST_NAME);
    let mut last_name = record.get_exact(LAST_NAME);
    if first_name.is_none() || last_name.is_none() {
        if let Some(full) = record.get(FULL_NAME) {
            let (first, last) = split_full_name(&full);
            first_name = first_name.or(first);
            last_name = last_name.or(last);
        }
    }
    let (Some(first_name), Some(last_name)) = (first_name, last_name) else {
        return Err("nom et prénom introuvables (libellés « Nom » / « Prénom » attendus)".into());
    };
    let photo_url = photo
        .or_else(|| record.get(PHOTO))
        .and_then(|src| base.join(&src).ok())
        .map(String::from);
    Ok(ExtranetProfile {
        id: record.get_exact(STUDENT_ID),
        first_name,
        last_name,
        email: record.get(EMAIL).filter(|email| email.contains('@')),
        program: record.get(PROGRAM),
        campus: record.get(CAMPUS),
        academic_year: record.get(ACADEMIC_YEAR),
        photo_url,
    })
}

/// Sépare un nom complet. Les mots en capitales sont le nom de famille (`DUPONT Marie`),
/// sinon le dernier mot (`Marie Dupont`).
fn split_full_name(full: &str) -> (Option<String>, Option<String>) {
    let words: Vec<&str> = full.split_whitespace().collect();
    if words.len() < 2 {
        return (None, None);
    }
    let is_upper = |word: &&str| {
        word.chars().filter(|c| c.is_alphabetic()).count() > 1
            && word.chars().all(|c| !c.is_lowercase())
    };
    let (upper, other): (Vec<&str>, Vec<&str>) =
        words.iter().copied().partition(|word| is_upper(word));
    if !upper.is_empty() && !other.is_empty() {
        return (Some(other.join(" ")), Some(upper.join(" ")));
    }
    let (last, first) = words.split_last().expect("au moins deux mots");
    (Some(first.join(" ")), Some((*last).to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Url {
        Url::parse("https://extranet.exemple.fr").unwrap()
    }

    #[test]
    fn parses_the_html_fixture() {
        let profile = parse_profile(include_str!("../fixtures/profile.html"), &base()).unwrap();
        assert_eq!(
            profile,
            ExtranetProfile {
                id: Some("20231234".into()),
                first_name: "Marie".into(),
                last_name: "Dupont".into(),
                email: Some("marie.dupont@ynov.com".into()),
                program: Some("Bachelor Informatique".into()),
                campus: Some("Bordeaux Ynov Campus".into()),
                academic_year: Some("B3 - 2026-2027".into()),
                photo_url: Some("https://extranet.exemple.fr/photos/20231234.jpg".into()),
            }
        );
    }

    #[test]
    fn parses_json_and_full_names() {
        let profile = parse_profile(
            r#"{"student": {"fullName": "DUPONT Marie Claire", "mail": "m@ynov.com", "campus": "Lyon"}}"#,
            &base(),
        )
        .unwrap();
        assert_eq!(profile.first_name, "Marie Claire");
        assert_eq!(profile.last_name, "DUPONT");
        assert_eq!(profile.campus.as_deref(), Some("Lyon"));
        assert_eq!(
            split_full_name("Marie Dupont"),
            (Some("Marie".into()), Some("Dupont".into()))
        );
        assert_eq!(split_full_name("Marie"), (None, None));
    }

    #[test]
    fn unknown_layout_is_an_error_not_a_panic() {
        assert!(parse_profile("<html><body><h1>Bienvenue</h1></body></html>", &base()).is_err());
        assert!(parse_profile("{\"oops\": true}", &base()).is_err());
        assert!(parse_profile("[1, 2]", &base()).is_err());
    }
}
