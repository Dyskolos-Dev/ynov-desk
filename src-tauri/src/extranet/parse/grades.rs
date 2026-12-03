//! Page « notes ».
//!
//! HTML : tous les tableaux qui ont une colonne matière (`Matière`, `Module`, `Cours`…) et
//! une colonne note (`Note`, `Résultat`, `Moyenne`…). La période vient d'une colonne
//! `Semestre`/`Période`, d'une ligne de regroupement ou du titre du tableau.
//! JSON : liste d'objets (racine ou sous `grades` / `notes` / `data` / `items`).

use scraper::Html;

use super::records::{has_empty_message, json_records, looks_like_json, table_records, Record};
use super::text::{
    normalize_label, paris_to_utc, parse_date, parse_grade, parse_number, stable_id,
};
use crate::models::{Grade, GradeSource};

const SUBJECT: &[&str] = &[
    "matiere",
    "module",
    "cours",
    "enseignement",
    "unite d enseignement",
    "ue",
    "discipline",
    "course",
    "course name",
    "subject",
];
const GRADE: &[&str] = &[
    "note", "resultat", "moyenne", "grade", "score", "value", "mark",
];
const ITEM: &[&str] = &[
    "evaluation",
    "epreuve",
    "examen",
    "controle",
    "devoir",
    "intitule",
    "libelle",
    "item",
    "item name",
    "assessment",
];
const MAX: &[&str] = &["sur", "bareme", "note max", "max", "maximum", "out of"];
const COEFFICIENT: &[&str] = &["coefficient", "coef", "coeff", "ponderation", "weight"];
const FEEDBACK: &[&str] = &[
    "appreciation",
    "commentaire",
    "observation",
    "remarque",
    "feedback",
    "comment",
];
const DATE: &[&str] = &[
    "date",
    "date de l evaluation",
    "date evaluation",
    "publie le",
    "graded at",
];
const PERIOD: &[&str] = &[
    "semestre",
    "periode",
    "trimestre",
    "bloc",
    "annee",
    "period",
    "semester",
];
const EMPTY: &[&str] = &[
    "aucune note",
    "pas de note",
    "aucun resultat",
    "aucune evaluation",
];

/// Lit la page des notes.
pub fn parse_grades(body: &str) -> Result<Vec<Grade>, String> {
    let records =
        if looks_like_json(body) {
            json_records(body, &["grades", "notes", "data", "items", "results"])?
        } else {
            let document = Html::parse_document(body);
            match table_records(&document, &[SUBJECT, GRADE]) {
                Some(records) => records,
                None if has_empty_message(&document, EMPTY) => return Ok(Vec::new()),
                None => return Err(
                    "tableau des notes introuvable (colonnes « Matière » et « Note » attendues)"
                        .into(),
                ),
            }
        };
    let grades: Vec<Grade> = records.iter().filter_map(grade_from).collect();
    if grades.is_empty() && records.iter().any(|record| record.get(SUBJECT).is_none()) {
        return Err("lignes de notes illisibles (matière absente)".into());
    }
    Ok(grades)
}

/// Une ligne sans note (évaluation pas encore corrigée) est ignorée.
fn grade_from(record: &Record) -> Option<Grade> {
    let course_name = record.get(SUBJECT)?;
    let (grade_key, display) = record.get_with_key(GRADE)?;
    let (value, inline_max) = parse_grade(&display);
    // « Note /20 » : le barème est dans l'en-tête.
    let header_max = grade_key.split_whitespace().skip(1).find_map(parse_number);
    let max = record
        .get(MAX)
        .and_then(|max| parse_number(&max))
        .or(inline_max)
        .or(header_max)
        .filter(|max| *max > 0.0);
    let item_name = record.get(ITEM).unwrap_or_else(|| course_name.clone());
    let period = record
        .get(PERIOD)
        .or_else(|| record.group.clone())
        .or_else(|| {
            record.context.clone().filter(|context| {
                let label = normalize_label(context);
                PERIOD.iter().any(|word| label.contains(word))
            })
        });
    let date = record.get(DATE);
    let graded_at = date
        .as_deref()
        .and_then(parse_date)
        .map(|date| paris_to_utc(date, chrono::NaiveTime::MIN));
    Some(Grade {
        id: stable_id(
            "extranet-grade",
            &[
                &course_name,
                &item_name,
                period.as_deref().unwrap_or_default(),
                date.as_deref().unwrap_or_default(),
            ],
        ),
        source: GradeSource::Extranet,
        course_id: None,
        course_name,
        item_name,
        period,
        value,
        display_value: Some(display),
        min: None,
        max,
        percentage: value.zip(max).map(|(value, max)| value / max * 100.0),
        coefficient: record.get(COEFFICIENT).and_then(|coef| parse_number(&coef)),
        feedback: record.get(FEEDBACK),
        graded_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_html_fixture() {
        let grades = parse_grades(include_str!("../fixtures/grades.html")).unwrap();
        assert_eq!(grades.len(), 4, "{grades:#?}");

        let algo = &grades[0];
        assert_eq!(algo.course_name, "Algorithmique avancée");
        assert_eq!(algo.item_name, "Partiel");
        assert_eq!(algo.period.as_deref(), Some("Semestre 1"));
        assert_eq!(algo.value, Some(14.5));
        assert_eq!(algo.display_value.as_deref(), Some("14,50"));
        assert_eq!(algo.max, Some(20.0));
        assert_eq!(algo.percentage, Some(72.5));
        assert_eq!(algo.coefficient, Some(3.0));
        assert_eq!(algo.feedback.as_deref(), Some("Bon travail"));
        assert_eq!(
            algo.graded_at.map(|d| d.to_rfc3339()).as_deref(),
            Some("2026-10-14T22:00:00+00:00")
        );
        assert_eq!(algo.source, GradeSource::Extranet);

        // Barème dans la cellule (« 8/10 »).
        let oral = &grades[1];
        assert_eq!((oral.value, oral.max), (Some(8.0), Some(10.0)));
        assert_eq!(oral.feedback, None);

        // Note non numérique conservée telle quelle.
        let absent = &grades[2];
        assert_eq!(absent.value, None);
        assert_eq!(absent.display_value.as_deref(), Some("ABS"));
        assert_eq!(absent.percentage, None);

        // Deuxième tableau, période depuis la ligne de regroupement ; la ligne sans note
        // (« Projet », pas encore corrigé) est ignorée.
        assert_eq!(grades[3].period.as_deref(), Some("Semestre 2"));
        assert_eq!(grades[3].course_name, "Réseaux");

        // Identifiants stables et uniques.
        let again = parse_grades(include_str!("../fixtures/grades.html")).unwrap();
        assert_eq!(grades, again);
        let mut ids: Vec<_> = grades.iter().map(|g| g.id.clone()).collect();
        ids.dedup();
        assert_eq!(ids.len(), grades.len());
    }

    #[test]
    fn parses_json_and_empty_pages() {
        let grades = parse_grades(
            r#"{"grades": [{"courseName": "Anglais", "evaluation": "Oral", "grade": 16, "outOf": 20, "coefficient": "1,5"}]}"#,
        )
        .unwrap();
        assert_eq!(grades.len(), 1);
        assert_eq!(grades[0].course_name, "Anglais");
        assert_eq!(grades[0].value, Some(16.0));
        assert_eq!(grades[0].max, Some(20.0));
        assert_eq!(grades[0].coefficient, Some(1.5));

        assert_eq!(
            parse_grades("<p>Aucune note n'a encore été publiée.</p>").unwrap(),
            Vec::new()
        );
        assert!(parse_grades("<table><tr><th>Foo</th><th>Bar</th></tr></table>").is_err());
        assert!(parse_grades(r#"[{"foo": "bar"}]"#).is_err());
    }
}
