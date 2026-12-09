//! Nouvelles notes Hyperplanning : comparaison avec les notes déjà vues et notifications
//! Windows (fonctions pures, testées).
//!
//! L'état ([`PollState`]) est gardé dans la table `kv` (`super::POLL_STATE_KV_KEY`). Comme pour
//! Moodle (`crate::moodle`) :
//! - le premier passage de la vérification en arrière-plan ne signale rien : les notes
//!   présentes sont marquées comme vues ;
//! - une note apparue, ou dont la valeur change, est signalée une fois ;
//! - au-delà de [`MAX_SEPARATE_TOASTS`] notes à la fois, une seule notification les regroupe.
//!
//! Les notes lues en dehors de la vérification en arrière-plan (page Notes ouverte, page
//! Hyperplanning consultée dans l'application, autre période choisie) sont marquées comme vues
//! sans notification : l'étudiant les a sous les yeux. Une note vue reste connue
//! [`FORGET_AFTER_DAYS`] jours après sa dernière lecture, même absente d'un relevé (autre
//! période affichée) : elle n'est pas signalée de nouveau à son retour.

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use super::parse::format_number;
use crate::models::{HyperplanningGrade, HyperplanningMarkKind, HyperplanningReport};

/// Au-delà, les nouvelles notes sont regroupées en une seule notification.
pub const MAX_SEPARATE_TOASTS: usize = 3;
/// Durée pendant laquelle une note vue reste connue après sa dernière lecture.
pub const FORGET_AFTER_DAYS: i64 = 400;

/// État persistant du suivi des notes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PollState {
    /// `false` tant que la vérification en arrière-plan n'a pas lu les notes une première fois.
    pub initialized: bool,
    /// Notes vues, par identifiant ([`HyperplanningGrade::id`]).
    pub seen: BTreeMap<String, SeenGrade>,
}

/// Note vue : une valeur différente sera signalée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeenGrade {
    pub value: String,
    /// Dernière lecture (secondes Unix).
    pub seen_at: i64,
}

/// Note apparue ou modifiée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewGrade {
    pub subject: String,
    pub description: Option<String>,
    /// Note lisible : « 15,50 / 20 », « Abs ».
    pub value: String,
}

/// Note lisible : la note d'Hyperplanning, suivie du barème si elle est chiffrée
/// (« 15,50 / 20 », « Abs »).
pub fn grade_value(grade: &HyperplanningGrade) -> String {
    match (grade.kind, grade.out_of) {
        (HyperplanningMarkKind::Grade, Some(out_of)) => {
            format!("{} / {}", grade.display_value, format_number(out_of))
        }
        _ => grade.display_value.clone(),
    }
}

/// Compare le relevé aux notes déjà vues, met l'état à jour et renvoie les notes à signaler :
/// aucune si `notify` est faux (lecture faite à la demande) ou au premier passage.
pub fn plan(
    state: &mut PollState,
    report: &HyperplanningReport,
    notify: bool,
    now: DateTime<Utc>,
) -> Vec<NewGrade> {
    let now_seconds = now.timestamp();
    let mut fresh = Vec::new();
    for grade in &report.grades {
        let value = grade_value(grade);
        let changed = state
            .seen
            .get(&grade.id)
            .is_none_or(|seen| seen.value != value);
        if notify && state.initialized && changed {
            fresh.push(NewGrade {
                subject: grade.subject.clone(),
                description: grade.description.clone(),
                value: value.clone(),
            });
        }
        state.seen.insert(
            grade.id.clone(),
            SeenGrade {
                value,
                seen_at: now_seconds,
            },
        );
    }
    let horizon = (now - Duration::days(FORGET_AFTER_DAYS)).timestamp();
    state.seen.retain(|_, seen| seen.seen_at >= horizon);
    if notify {
        state.initialized = true;
    }
    fresh
}

/// Oublie les notes vues : le passage suivant sera de nouveau silencieux (notifications des
/// notes désactivées).
pub fn forget(state: &mut PollState) {
    state.initialized = false;
    state.seen.clear();
}

/// Notifications Windows à afficher : `(titre, texte)`.
pub fn toasts(grades: &[NewGrade]) -> Vec<(String, String)> {
    if grades.len() > MAX_SEPARATE_TOASTS {
        let lines: Vec<String> = grades
            .iter()
            .take(MAX_SEPARATE_TOASTS)
            .map(|grade| format!("{} : {}", grade.subject, grade.value))
            .collect();
        return vec![(
            format!("{} nouvelles notes sur Hyperplanning", grades.len()),
            format!("{}…", lines.join("\n")),
        )];
    }
    grades
        .iter()
        .map(|grade| {
            (
                format!("Nouvelle note en {} : {}", grade.subject, grade.value),
                grade
                    .description
                    .clone()
                    .unwrap_or_else(|| "Nouvelle note sur Hyperplanning".to_owned()),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(day: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(1_796_256_000 + day * 86_400, 0).unwrap()
    }

    fn grade(
        id: &str,
        subject: &str,
        display: &str,
        kind: HyperplanningMarkKind,
    ) -> HyperplanningGrade {
        HyperplanningGrade {
            id: id.into(),
            subject: subject.into(),
            description: Some(format!("Devoir {id}")),
            period: None,
            date: None,
            kind,
            value: None,
            display_value: display.into(),
            out_of: Some(20.0),
            coefficient: Some(1.0),
            class_average: None,
            class_min: None,
            class_max: None,
            is_bonus: false,
            is_optional: false,
        }
    }

    fn report(grades: Vec<HyperplanningGrade>) -> HyperplanningReport {
        HyperplanningReport {
            grades,
            ..HyperplanningReport::default()
        }
    }

    const NUMBER: HyperplanningMarkKind = HyperplanningMarkKind::Grade;

    #[test]
    fn values_show_the_scale_for_numbers_only() {
        assert_eq!(
            grade_value(&grade("a", "Maths", "15,50", NUMBER)),
            "15,50 / 20"
        );
        let mut on_ten = grade("a", "Maths", "8", NUMBER);
        on_ten.out_of = Some(10.0);
        assert_eq!(grade_value(&on_ten), "8 / 10");
        assert_eq!(
            grade_value(&grade("a", "Maths", "Abs", HyperplanningMarkKind::Absent)),
            "Abs"
        );
        let mut no_scale = grade("a", "Maths", "12", NUMBER);
        no_scale.out_of = None;
        assert_eq!(grade_value(&no_scale), "12");
    }

    #[test]
    fn first_background_pass_is_silent_then_new_and_changed_grades_are_signalled_once() {
        let mut state = PollState::default();
        let mut grades = vec![
            grade("a", "Maths", "12", NUMBER),
            grade("b", "Anglais", "Disp", HyperplanningMarkKind::Exempted),
        ];
        assert!(plan(&mut state, &report(grades.clone()), true, at(0)).is_empty());
        assert!(state.initialized);
        assert!(plan(&mut state, &report(grades.clone()), true, at(0)).is_empty());

        grades[0].display_value = "13".into();
        grades.push(grade("c", "Physique", "Abs", HyperplanningMarkKind::Absent));
        assert_eq!(
            plan(&mut state, &report(grades.clone()), true, at(1)),
            vec![
                NewGrade {
                    subject: "Maths".into(),
                    description: Some("Devoir a".into()),
                    value: "13 / 20".into(),
                },
                NewGrade {
                    subject: "Physique".into(),
                    description: Some("Devoir c".into()),
                    value: "Abs".into(),
                },
            ]
        );
        assert!(plan(&mut state, &report(grades), true, at(1)).is_empty());
    }

    #[test]
    fn grades_read_on_demand_are_marked_seen_without_notification() {
        let mut state = PollState {
            initialized: true,
            ..PollState::default()
        };
        let grades = vec![grade("a", "Maths", "12", NUMBER)];
        // Page Notes ouverte : rien n'est signalé…
        assert!(plan(&mut state, &report(grades.clone()), false, at(0)).is_empty());
        // … et la vérification suivante ne la signale pas non plus.
        assert!(plan(&mut state, &report(grades), true, at(0)).is_empty());

        // Avant tout passage en arrière-plan, une lecture à la demande ne lance pas le suivi.
        let mut fresh = PollState::default();
        plan(
            &mut fresh,
            &report(vec![grade("x", "Maths", "9", NUMBER)]),
            false,
            at(0),
        );
        assert!(!fresh.initialized);
        assert!(fresh.seen.contains_key("x"));
    }

    #[test]
    fn grades_of_another_period_are_kept_then_forgotten_after_a_long_time() {
        let mut state = PollState::default();
        let first = vec![grade("s1", "Maths", "12", NUMBER)];
        let second = vec![grade("s2", "Maths", "14", NUMBER)];
        plan(&mut state, &report(first.clone()), true, at(0));
        // Autre période affichée : la note du semestre 1 reste connue…
        plan(&mut state, &report(second.clone()), false, at(10));
        assert!(plan(&mut state, &report(first.clone()), true, at(20)).is_empty());
        // … jusqu'à plus d'un an sans être revue.
        plan(
            &mut state,
            &report(second),
            true,
            at(20 + FORGET_AFTER_DAYS + 1),
        );
        assert!(!state.seen.contains_key("s1"));
        assert_eq!(
            plan(
                &mut state,
                &report(first),
                true,
                at(20 + FORGET_AFTER_DAYS + 2)
            )
            .len(),
            1
        );
    }

    #[test]
    fn disabling_notifications_forgets_the_grades() {
        let mut state = PollState::default();
        plan(
            &mut state,
            &report(vec![grade("a", "Maths", "12", NUMBER)]),
            true,
            at(0),
        );
        forget(&mut state);
        assert_eq!(state, PollState::default());
        assert!(plan(
            &mut state,
            &report(vec![grade("b", "Maths", "9", NUMBER)]),
            true,
            at(1)
        )
        .is_empty());
    }

    #[test]
    fn toasts_name_the_subject_and_group_many_grades() {
        let one = NewGrade {
            subject: "Bases de données".into(),
            description: Some("Partiel".into()),
            value: "8,50 / 10".into(),
        };
        assert_eq!(
            toasts(std::slice::from_ref(&one)),
            vec![(
                "Nouvelle note en Bases de données : 8,50 / 10".to_owned(),
                "Partiel".to_owned()
            )]
        );
        let unnamed = NewGrade {
            description: None,
            ..one.clone()
        };
        assert_eq!(toasts(&[unnamed])[0].1, "Nouvelle note sur Hyperplanning");

        let many: Vec<NewGrade> = (1..=5)
            .map(|n| NewGrade {
                subject: format!("Matière {n}"),
                description: None,
                value: format!("{n} / 20"),
            })
            .collect();
        assert_eq!(toasts(&many[..3]).len(), 3);
        assert_eq!(
            toasts(&many),
            vec![(
                "5 nouvelles notes sur Hyperplanning".to_owned(),
                "Matière 1 : 1 / 20\nMatière 2 : 2 / 20\nMatière 3 : 3 / 20…".to_owned()
            )]
        );
        assert!(toasts(&[]).is_empty());
    }

    #[test]
    fn poll_state_survives_serialization() {
        let mut state = PollState::default();
        plan(
            &mut state,
            &report(vec![grade("a", "Maths", "12", NUMBER)]),
            true,
            at(0),
        );
        let json = serde_json::to_string(&state).unwrap();
        assert!(json.contains("seenAt"));
        assert_eq!(serde_json::from_str::<PollState>(&json).unwrap(), state);
        assert_eq!(
            serde_json::from_str::<PollState>("{}").unwrap(),
            PollState::default()
        );
    }
}
