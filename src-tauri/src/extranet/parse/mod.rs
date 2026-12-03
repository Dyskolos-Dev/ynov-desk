//! Couche d'analyse des pages de l'extranet, isolée par page.
//!
//! Chaque page a son module (`profile`, `grades`, `absences`, `schedule`) avec ses listes
//! d'alias de colonnes/champs en tête de fichier : c'est le seul endroit à modifier si
//! l'extranet change ses libellés. Les fonctions `parse_*` ne paniquent jamais : elles
//! renvoient un message d'erreur, transformé en « la page de l'extranet a changé » par
//! l'appelant (voir `extranet::error::changed`).
//!
//! Les pages réelles n'étant pas connues, l'analyse ne dépend ni des classes CSS ni des
//! positions de colonnes : elle cherche les libellés français usuels, dans du HTML
//! (tableaux, listes de définitions, formulaires) comme dans du JSON. Voir `../README.md`.

pub mod absences;
pub mod grades;
pub mod profile;
pub mod records;
pub mod schedule;
pub mod table;
pub mod text;
