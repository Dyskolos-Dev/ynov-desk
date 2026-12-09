//! Déroulement d'une lecture des notes dans la webview Hyperplanning masquée (fonctions pures,
//! testées) : attendre la page, laisser la connexion YNOV se faire, ouvrir « Dernières notes »
//! puis conclure.
//!
//! [`Reading::next`] reçoit chaque lecture de la page ([`PageProbe`], ou rien si la page ne
//! répond pas) et dit quoi faire : attendre, ouvrir la rubrique « Résultats », ou conclure
//! ([`Finish`]). Le service (`super::service`) arrête dès qu'un relevé est lu **après**
//! l'ouverture de « Résultats » ([`Reading::has_opened`]) : c'est ce que montre cette rubrique
//! qui fait foi. Un relevé reçu avant (page d'arrivée déjà sur les notes) n'est gardé que si
//! « Résultats » n'envoie rien de plus dans les [`LANDING_FALLBACK_DELAY`] qui suivent son
//! ouverture ([`Reading::landing_fallback_due`]), ou à la fin de la lecture.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::capture::PageProbe;
use crate::portal::unread::is_sign_in_host;

/// Durée maximale d'une lecture.
pub const READ_TIMEOUT: Duration = Duration::from_secs(60);
/// Attente après l'arrivée sur Hyperplanning avant d'ouvrir les notes (démarrage de
/// l'application de la page).
pub const SETTLE_DELAY: Duration = Duration::from_secs(4);
/// Intervalle entre deux tentatives d'ouverture de la page des notes.
pub const OPEN_INTERVAL: Duration = Duration::from_secs(4);
/// Attente, après la première ouverture de « Résultats », des notes qu'elle reçoit avant de
/// garder celles reçues sur la page d'arrivée (rubrique déjà affichée, qui ne les renvoie pas).
pub const LANDING_FALLBACK_DELAY: Duration = Duration::from_secs(10);
/// Nombre maximal de tentatives d'ouverture.
pub const MAX_OPEN_ATTEMPTS: u32 = 5;
/// Attente après la dernière tentative avant de conclure qu'aucune note n'est reconnue.
pub const GIVE_UP_DELAY: Duration = Duration::from_secs(8);
/// Temps laissé sur une page de connexion quand la connexion automatique peut aboutir (compte
/// YNOV enregistré, page CAS ou Microsoft)…
pub const SIGN_IN_WAIT_WITH_ACCOUNT: Duration = Duration::from_secs(30);
/// … et sinon (pas de compte, ou formulaire propre à Hyperplanning, jamais rempli).
pub const SIGN_IN_WAIT: Duration = Duration::from_secs(6);

/// Conclusion d'une lecture sans relevé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finish {
    /// Restée sur une page de connexion : il faut se connecter dans Hyperplanning.
    SignedOut,
    /// Page Hyperplanning affichée, mais aucune note reconnue.
    Unrecognized,
    /// Hyperplanning n'a jamais été atteint (hors ligne, site indisponible).
    Unavailable,
}

/// Ce que le service doit faire après une lecture de la page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Wait,
    /// Exécuter `OPEN_NOTES_SCRIPT`.
    OpenNotes,
    Done(Finish),
}

/// Suivi d'une lecture.
#[derive(Debug, Clone)]
pub struct Reading {
    started: Instant,
    /// Un compte YNOV est enregistré : la connexion CAS ou Microsoft peut se faire seule.
    has_account: bool,
    /// Première lecture sur une page d'Hyperplanning (hors connexion).
    landed_at: Option<Instant>,
    /// Arrivée sur la page de connexion actuelle, et si elle peut se remplir seule.
    sign_in: Option<(Instant, bool)>,
    open_attempts: u32,
    first_open: Option<Instant>,
    last_open: Option<Instant>,
    /// Fonctions Hyperplanning vues (journal quand aucune note n'est reconnue).
    functions: BTreeSet<String>,
}

impl Reading {
    pub fn new(started: Instant, has_account: bool) -> Self {
        Self {
            started,
            has_account,
            landed_at: None,
            sign_in: None,
            open_attempts: 0,
            first_open: None,
            last_open: None,
            functions: BTreeSet::new(),
        }
    }

    /// La rubrique « Résultats » a été ouverte : un relevé lu maintenant est celui qu'elle montre.
    pub fn has_opened(&self) -> bool {
        self.first_open.is_some()
    }

    /// Plus rien n'est attendu de « Résultats » : un relevé reçu sur la page d'arrivée peut être
    /// gardé.
    pub fn landing_fallback_due(&self, now: Instant) -> bool {
        self.first_open
            .is_some_and(|at| now.saturating_duration_since(at) >= LANDING_FALLBACK_DELAY)
    }

    /// Fonctions Hyperplanning vues pendant la lecture.
    pub fn functions(&self) -> impl Iterator<Item = &str> {
        self.functions.iter().map(String::as_str)
    }

    /// Conclusion si le temps est écoulé : d'après la dernière page vue.
    fn timed_out(&self) -> Finish {
        if self.sign_in.is_some() {
            Finish::SignedOut
        } else if self.landed_at.is_some() {
            Finish::Unrecognized
        } else {
            Finish::Unavailable
        }
    }

    /// Étape suivante d'après la lecture de la page à `now` (`None` : pas de réponse).
    pub fn next(&mut self, probe: Option<&PageProbe>, now: Instant) -> Step {
        if let Some(probe) = probe {
            self.observe(probe, now);
        }
        if now.saturating_duration_since(self.started) >= READ_TIMEOUT {
            return Step::Done(self.timed_out());
        }
        if let Some((since, can_fill)) = self.sign_in {
            let wait = if can_fill {
                SIGN_IN_WAIT_WITH_ACCOUNT
            } else {
                SIGN_IN_WAIT
            };
            return if now.saturating_duration_since(since) >= wait {
                Step::Done(Finish::SignedOut)
            } else {
                Step::Wait
            };
        }
        let Some(landed_at) = self.landed_at else {
            return Step::Wait;
        };
        if probe.is_none() || now.saturating_duration_since(landed_at) < SETTLE_DELAY {
            return Step::Wait;
        }
        let due = self
            .last_open
            .is_none_or(|last| now.saturating_duration_since(last) >= OPEN_INTERVAL);
        if self.open_attempts < MAX_OPEN_ATTEMPTS {
            if due {
                self.open_attempts += 1;
                self.first_open.get_or_insert(now);
                self.last_open = Some(now);
                return Step::OpenNotes;
            }
            return Step::Wait;
        }
        let gave_up = self
            .last_open
            .is_none_or(|last| now.saturating_duration_since(last) >= GIVE_UP_DELAY);
        if gave_up {
            Step::Done(Finish::Unrecognized)
        } else {
            Step::Wait
        }
    }

    fn observe(&mut self, probe: &PageProbe, now: Instant) {
        for function in probe.functions.iter().take(64) {
            if self.functions.len() < 64 {
                self.functions.insert(function.chars().take(80).collect());
            }
        }
        let host = probe.host.trim();
        if host.is_empty() {
            // Page vide ou page d'erreur du navigateur (hors ligne) : rien à en conclure.
            return;
        }
        // CAS YNOV ou Microsoft : remplis automatiquement avec le compte YNOV enregistré. Un
        // formulaire de connexion d'Hyperplanning lui-même ne l'est jamais.
        let can_fill = if is_sign_in_host(host) {
            Some(self.has_account)
        } else if probe.password_field {
            Some(false)
        } else {
            None
        };
        match can_fill {
            Some(can_fill) => {
                let since = match self.sign_in {
                    Some((since, previous)) if previous == can_fill => since,
                    _ => now,
                };
                self.sign_in = Some((since, can_fill));
            }
            None => {
                self.sign_in = None;
                self.landed_at.get_or_insert(now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(host: &str) -> PageProbe {
        PageProbe {
            host: host.into(),
            ready: true,
            hooked: true,
            ..PageProbe::default()
        }
    }

    const HP: &str = "hp.exemple.fr";

    /// Rejoue des lectures à intervalle d'une seconde ; renvoie les étapes non `Wait` avec leur
    /// seconde.
    fn run(
        reading: &mut Reading,
        start: Instant,
        pages: &[(u64, Option<PageProbe>)],
    ) -> Vec<(u64, Step)> {
        let mut steps = Vec::new();
        for (second, page) in pages {
            let step = reading.next(page.as_ref(), start + Duration::from_secs(*second));
            if step != Step::Wait {
                steps.push((*second, step));
            }
            if let Step::Done(_) = step {
                break;
            }
        }
        steps
    }

    fn every_second(from: u64, to: u64, page: Option<PageProbe>) -> Vec<(u64, Option<PageProbe>)> {
        (from..=to).map(|second| (second, page.clone())).collect()
    }

    #[test]
    fn signed_in_page_is_opened_a_few_times_then_given_up() {
        let start = Instant::now();
        let mut reading = Reading::new(start, true);
        let steps = run(&mut reading, start, &every_second(1, 59, Some(probe(HP))));
        // Arrivée à 1 s, ouverture à 5 s puis toutes les 4 s (5 fois), abandon 8 s plus tard.
        assert_eq!(
            steps,
            vec![
                (5, Step::OpenNotes),
                (9, Step::OpenNotes),
                (13, Step::OpenNotes),
                (17, Step::OpenNotes),
                (21, Step::OpenNotes),
                (29, Step::Done(Finish::Unrecognized)),
            ]
        );
    }

    #[test]
    fn landing_reports_wait_for_the_results_section() {
        let start = Instant::now();
        let mut reading = Reading::new(start, true);
        let at = |second| start + Duration::from_secs(second);
        for second in 1..=4 {
            assert_eq!(reading.next(Some(&probe(HP)), at(second)), Step::Wait);
        }
        // Avant l'ouverture de « Résultats », un relevé n'est pas définitif.
        assert!(!reading.has_opened());
        assert!(!reading.landing_fallback_due(at(4)));
        assert_eq!(reading.next(Some(&probe(HP)), at(5)), Step::OpenNotes);
        assert!(reading.has_opened());
        // Les relances n'avancent pas l'échéance : elle part de la première ouverture.
        assert_eq!(reading.next(Some(&probe(HP)), at(9)), Step::OpenNotes);
        assert!(!reading.landing_fallback_due(at(14)));
        assert!(reading.landing_fallback_due(at(15)));
    }

    #[test]
    fn sign_in_with_a_saved_account_is_given_time_then_continues() {
        let start = Instant::now();
        let mut reading = Reading::new(start, true);
        let mut pages = every_second(1, 10, Some(probe("sso.ynov.com")));
        pages.extend(every_second(11, 16, Some(probe(HP))));
        let steps = run(&mut reading, start, &pages);
        // Connexion automatique en 10 s, puis arrivée sur Hyperplanning : ouverture après 4 s.
        assert_eq!(steps, vec![(15, Step::OpenNotes)]);
    }

    #[test]
    fn sign_in_pages_end_as_signed_out() {
        let start = Instant::now();
        // Sans compte YNOV : vite.
        let mut reading = Reading::new(start, false);
        let steps = run(
            &mut reading,
            start,
            &every_second(1, 30, Some(probe("sso.ynov.com"))),
        );
        assert_eq!(steps, vec![(7, Step::Done(Finish::SignedOut))]);

        // Avec un compte, mais la connexion échoue (mot de passe refusé) : après 30 s.
        let mut reading = Reading::new(start, true);
        let steps = run(
            &mut reading,
            start,
            &every_second(1, 59, Some(probe("login.microsoftonline.com"))),
        );
        assert_eq!(steps, vec![(31, Step::Done(Finish::SignedOut))]);

        // Formulaire de connexion d'Hyperplanning lui-même : jamais rempli, vite.
        let mut reading = Reading::new(start, true);
        let form = PageProbe {
            password_field: true,
            ..probe(HP)
        };
        let steps = run(&mut reading, start, &every_second(1, 30, Some(form)));
        assert_eq!(steps, vec![(7, Step::Done(Finish::SignedOut))]);
    }

    #[test]
    fn unreachable_or_silent_pages_time_out() {
        let start = Instant::now();
        let mut reading = Reading::new(start, true);
        // Aucune réponse : hors ligne.
        let steps = run(&mut reading, start, &every_second(1, 70, None));
        assert_eq!(steps, vec![(60, Step::Done(Finish::Unavailable))]);

        // Page d'erreur du navigateur (hôte vide) : de même.
        let mut reading = Reading::new(start, true);
        let steps = run(&mut reading, start, &every_second(1, 70, Some(probe(""))));
        assert_eq!(steps, vec![(60, Step::Done(Finish::Unavailable))]);
    }

    #[test]
    fn a_page_that_stops_answering_after_landing_is_unrecognized_at_the_deadline() {
        let start = Instant::now();
        let mut reading = Reading::new(start, true);
        let mut pages = every_second(1, 2, Some(probe(HP)));
        pages.extend(every_second(3, 70, None));
        let steps = run(&mut reading, start, &pages);
        assert_eq!(steps, vec![(60, Step::Done(Finish::Unrecognized))]);
    }

    #[test]
    fn function_names_are_kept_for_the_log() {
        let start = Instant::now();
        let mut reading = Reading::new(start, true);
        let page = PageProbe {
            functions: vec!["FonctionParametres".into(), "PageAccueil".into()],
            ..probe(HP)
        };
        reading.next(Some(&page), start);
        reading.next(Some(&page), start + Duration::from_secs(1));
        assert_eq!(
            reading.functions().collect::<Vec<_>>(),
            ["FonctionParametres", "PageAccueil"]
        );
    }
}
