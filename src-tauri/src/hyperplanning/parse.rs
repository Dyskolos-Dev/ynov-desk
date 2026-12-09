//! Lecture des notes dans les données d'Hyperplanning (fonctions pures, testées sur les
//! fixtures de `fixtures/`).
//!
//! Hyperplanning (Index Éducation, comme Pronote) échange avec son serveur des messages JSON
//! (« appelfonction ») dont les données utiles sont dans `data` (`donneesSec.donnees` dans les
//! versions plus anciennes et dans Pronote).
//!
//! **Hyperplanning YNOV** (fixture `page_dernieres_notes.json`, relevée sur la vraie page puis
//! anonymisée) : la page « Dernières notes » (`PageDernieresNotes`) reçoit
//! - `listeDevoirs` : les notes, chacune avec `note`, `bareme`, `coefficient`, `date`,
//!   `commentaire` (intitulé), `moyenne`, `noteMin`, `noteMax` (promotion), `estFacultatifBonus`,
//!   `estFacultatifNote`, `estFacultatifSeuil`, et `service` qui ne porte **que l'identifiant**
//!   (`N`) du service ;
//! - `listeServices` : les services, chacun avec son identifiant `N`, `baremeService` et
//!   `matiere` : nom (`L`), `couleur`, `moyenneEtudiant`, `moyenneClasse`, `moyenneMin`,
//!   `moyenneMax`. La matière d'une note se lit donc dans le service de même `N` ;
//! - `moyenneGeneraleEtudiant`, `moyenneGeneralePromo`.
//!
//! La période affichée vient d'un autre message, `PeriodeNotation` (`periodeCourante`, voir
//! [`latest_period`]).
//!
//! **Format Pronote** (fixture `dernieres_notes.json`), gardé pour d'autres versions :
//! `service` porte le nom de la matière, `listeServices` les moyennes (`moyEleve`, `moyClasse`,
//! `moyMin`, `moyMax`, `baremeMoyEleve`), `moyGenerale`, `moyGeneraleClasse`, `periode`,
//! `estBonus`, `estFacultatif`.
//!
//! Les valeurs sont souvent « typées » : `{"_T": 10, "V": "15,50"}` (voir [`plain`]). Les
//! mentions sont codées `|1` (absent), `|2` (dispensé)… (voir [`parse_mark`]) ; les nombres sont
//! écrits à la française (`15,50`).
//!
//! La lecture est tolérante : une clé absente donne `None`, une note illisible est ignorée, et
//! quelques variantes de noms sont acceptées (`listeNotes`, `matiere`…). Elle ne fait jamais
//! confiance à la taille des données (pages distantes) : profondeur et nombre d'éléments bornés.
//! Quand des notes sont illisibles, [`describe_grades`] donne leur forme, sans aucune valeur,
//! pour le journal.

use std::collections::HashMap;

use chrono::NaiveDate;
use serde_json::{Map, Value};

use crate::models::{
    HyperplanningGrade, HyperplanningMarkKind, HyperplanningReport, HyperplanningSubject,
};

/// Profondeur maximale de recherche des données de notes dans un message.
const MAX_DEPTH: usize = 8;
/// Nombre maximal de notes et de matières lues dans un message.
const MAX_GRADES: usize = 2_000;
const MAX_SUBJECTS: usize = 300;
/// Longueur maximale d'un texte gardé (intitulé, matière…), en caractères.
const MAX_TEXT_CHARS: usize = 300;

/// Listes de notes, par ordre de préférence.
const GRADE_LIST_KEYS: [&str; 2] = ["listeDevoirs", "listeNotes"];
/// Listes de matières avec leurs moyennes.
const SUBJECT_LIST_KEYS: [&str; 2] = ["listeServices", "listeMatieres"];
/// Moyenne générale : sa seule présence signale un relevé.
const OVERALL_KEYS: [&str; 3] = ["moyenneGeneraleEtudiant", "moyGenerale", "moyenneGenerale"];
/// Moyenne générale de la classe (promotion).
const OVERALL_CLASS_KEYS: [&str; 2] = ["moyenneGeneralePromo", "moyGeneraleClasse"];
/// Clés de la matière d'une note.
const SUBJECT_KEYS: [&str; 4] = ["service", "matiere", "ue", "enseignement"];
/// Clés de l'intitulé d'une note.
const DESCRIPTION_KEYS: [&str; 4] = ["commentaire", "libelle", "intitule", "devoir"];
/// Matière d'une note dont le service n'est pas dans la liste des services.
pub const UNKNOWN_SUBJECT: &str = "Matière non précisée";

/// Barème par défaut d'une moyenne quand Hyperplanning n'en donne pas.
pub const DEFAULT_OUT_OF: f64 = 20.0;

// ---------------------------------------------------------------------------
// Valeurs élémentaires
// ---------------------------------------------------------------------------

/// Valeur « typée » d'Index Éducation déballée : `{"_T": 10, "V": "15,50"}` → `"15,50"`.
/// Toute autre valeur est rendue telle quelle.
pub fn plain(value: &Value) -> &Value {
    let mut current = value;
    for _ in 0..3 {
        match current {
            Value::Object(map)
                if map.contains_key("V") && (map.contains_key("_T") || map.len() == 1) =>
            {
                current = &map["V"];
            }
            _ => break,
        }
    }
    current
}

/// Texte d'une valeur (chaîne non vide, ou nombre), sans blancs autour, tronqué à
/// [`MAX_TEXT_CHARS`].
fn text(value: &Value) -> Option<String> {
    let text = match plain(value) {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    let text: String = text
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TEXT_CHARS)
        .collect();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Libellé d'une ressource : `{"L": "Mathématiques", "N": "…"}`, ou une simple chaîne.
fn label(value: &Value) -> Option<String> {
    match plain(value) {
        Value::Object(map) => ["L", "libelle", "nom"]
            .iter()
            .find_map(|key| map.get(*key).and_then(text)),
        other => text(other),
    }
}

fn field<'a>(map: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|key| map.get(*key))
}

/// Identifiant d'une ressource (`N`), typée ou non : `{"_T": 24, "V": {"N": "12#ab"}}`.
fn resource_id(value: &Value) -> Option<String> {
    match plain(value) {
        Value::Object(map) => map.get("N").and_then(text),
        _ => None,
    }
}

/// Nombre écrit à la française ou à l'anglaise : « 15,50 », « 15.5 », « 1 234,5 », « +2 ».
/// `None` pour tout autre texte (mentions, codes `|1`…).
pub fn parse_decimal(raw: &str) -> Option<f64> {
    let compact: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '\u{202f}' | '\u{2009}'))
        .collect();
    if compact.is_empty()
        || !compact
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-' | '+'))
        || !compact.chars().any(|c| c.is_ascii_digit())
    {
        return None;
    }
    let value: f64 = compact.replace(',', ".").parse().ok()?;
    value.is_finite().then_some(value)
}

/// Nombre d'une valeur (nombre JSON ou texte, typé ou non).
fn number(value: &Value) -> Option<f64> {
    match plain(value) {
        Value::Number(number) => number.as_f64().filter(|value| value.is_finite()),
        Value::String(text) => parse_decimal(text),
        _ => None,
    }
}

/// Booléen d'une valeur : `true`, `1`, `"true"`.
fn flag(value: Option<&Value>) -> bool {
    match value.map(plain) {
        Some(Value::Bool(value)) => *value,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|value| value != 0.0),
        Some(Value::String(text)) => matches!(text.trim(), "true" | "1"),
        _ => false,
    }
}

/// Date d'Hyperplanning : « 14/11/2026 », « 14/11/2026 08:00:00 » ou ISO « 2026-11-14… ».
pub fn parse_date(value: &Value) -> Option<NaiveDate> {
    let raw = text(value)?;
    let first = raw.split_whitespace().next()?;
    NaiveDate::parse_from_str(first, "%d/%m/%Y")
        .ok()
        .or_else(|| {
            first
                .get(..10)
                .and_then(|day| NaiveDate::parse_from_str(day, "%Y-%m-%d").ok())
        })
}

/// Nombre lisible à la française : `20`, `15,5`, `12,25`.
pub fn format_number(value: f64) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.replace('.', ",")
}

// ---------------------------------------------------------------------------
// Notes et mentions
// ---------------------------------------------------------------------------

/// Note lue : sorte, valeur numérique (si elle compte) et texte affiché.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub kind: HyperplanningMarkKind,
    pub value: Option<f64>,
    pub display: String,
}

impl Mark {
    fn mention(kind: HyperplanningMarkKind) -> Self {
        let (display, value) = match kind {
            HyperplanningMarkKind::Absent => ("Abs", None),
            HyperplanningMarkKind::Exempted => ("Disp", None),
            HyperplanningMarkKind::NotGraded => ("N.Not", None),
            HyperplanningMarkKind::Unfit => ("Inap", None),
            HyperplanningMarkKind::NotReturned => ("N.Rdu", None),
            HyperplanningMarkKind::AbsentZero => ("Abs (0)", Some(0.0)),
            HyperplanningMarkKind::NotReturnedZero => ("N.Rdu (0)", Some(0.0)),
            HyperplanningMarkKind::Congratulations => ("Félicitations", None),
            HyperplanningMarkKind::Grade | HyperplanningMarkKind::Other => ("—", None),
        };
        Self {
            kind,
            value,
            display: display.to_owned(),
        }
    }
}

/// Mention codée par Index Éducation : `|1` absent, `|2` dispensé, `|3` non noté, `|4` inapte,
/// `|5` non rendu, `|6` absent compté 0, `|7` non rendu compté 0, `|8` félicitations.
fn coded_mention(code: &str) -> Option<HyperplanningMarkKind> {
    Some(match code.trim().parse::<u32>().ok()? {
        1 => HyperplanningMarkKind::Absent,
        2 => HyperplanningMarkKind::Exempted,
        3 => HyperplanningMarkKind::NotGraded,
        4 => HyperplanningMarkKind::Unfit,
        5 => HyperplanningMarkKind::NotReturned,
        6 => HyperplanningMarkKind::AbsentZero,
        7 => HyperplanningMarkKind::NotReturnedZero,
        8 => HyperplanningMarkKind::Congratulations,
        _ => return None,
    })
}

/// Mention écrite en toutes lettres (« Abs », « Dispensé », « N.Rdu »…), sans tenir compte de
/// la casse ni des accents.
fn written_mention(raw: &str) -> Option<HyperplanningMarkKind> {
    let folded: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' => 'a',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'û' | 'ù' => 'u',
            'ç' => 'c',
            other => other,
        })
        .filter(|c| !c.is_whitespace())
        .collect();
    let folded = folded.trim_end_matches('.');
    Some(match folded {
        "abs" | "absent" | "absente" => HyperplanningMarkKind::Absent,
        "disp" | "dispense" | "dispensee" => HyperplanningMarkKind::Exempted,
        "n.not" | "nnot" | "nonnote" | "nonnotee" | "nn" => HyperplanningMarkKind::NotGraded,
        "inap" | "inapte" => HyperplanningMarkKind::Unfit,
        "n.rdu" | "nrdu" | "nonrendu" | "nr" => HyperplanningMarkKind::NotReturned,
        "abs(0)" | "abs0" => HyperplanningMarkKind::AbsentZero,
        "n.rdu(0)" | "nrdu0" => HyperplanningMarkKind::NotReturnedZero,
        "felicitations" => HyperplanningMarkKind::Congratulations,
        _ => return None,
    })
}

/// Note d'Hyperplanning : nombre (« 15,50 », `15.5`), mention codée (`|1`) ou écrite (« Abs »),
/// ou autre texte. `None` si la valeur est absente ou vide.
pub fn parse_mark(value: &Value) -> Option<Mark> {
    if let Value::Number(_) = plain(value) {
        let value = number(value)?;
        return Some(Mark {
            kind: HyperplanningMarkKind::Grade,
            value: Some(value),
            display: format_number(value),
        });
    }
    let raw = text(value)?;
    if let Some(code) = raw.strip_prefix('|') {
        return Some(match coded_mention(code) {
            Some(kind) => Mark::mention(kind),
            None => Mark {
                kind: HyperplanningMarkKind::Other,
                value: None,
                display: raw,
            },
        });
    }
    if let Some(value) = parse_decimal(&raw) {
        return Some(Mark {
            kind: HyperplanningMarkKind::Grade,
            value: Some(value),
            display: raw.replace('.', ","),
        });
    }
    if let Some(kind) = written_mention(&raw) {
        return Some(Mark {
            display: raw,
            ..Mark::mention(kind)
        });
    }
    Some(Mark {
        kind: HyperplanningMarkKind::Other,
        value: None,
        display: raw,
    })
}

/// Valeur numérique d'une moyenne ou d'une statistique de classe (une mention n'en a pas).
fn statistic(value: Option<&Value>) -> Option<f64> {
    let mark = parse_mark(value?)?;
    match mark.kind {
        HyperplanningMarkKind::Grade => mark.value,
        _ => None,
    }
}

/// Barème : un nombre strictement positif.
fn out_of(value: Option<&Value>) -> Option<f64> {
    number(value?).filter(|value| *value > 0.0)
}

// ---------------------------------------------------------------------------
// Relevé
// ---------------------------------------------------------------------------

/// Erreur de lecture : des notes sont présentes mais illisibles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub String);

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// `true` si l'objet porte des données de notes : une liste de notes, une moyenne générale,
/// ou une liste de matières dont au moins une a une moyenne (une simple liste de matières se
/// trouve aussi dans d'autres pages).
fn is_grade_data(map: &Map<String, Value>) -> bool {
    if GRADE_LIST_KEYS
        .iter()
        .chain(OVERALL_KEYS.iter())
        .any(|key| map.contains_key(*key))
    {
        return true;
    }
    SUBJECT_LIST_KEYS.iter().any(|key| {
        map.get(*key)
            .and_then(|list| plain(list).as_array())
            .is_some_and(|items| {
                items.iter().take(MAX_SUBJECTS).any(|item| {
                    plain(item).as_object().is_some_and(|subject| {
                        subject.contains_key("moyEleve")
                            || subject_details(subject)
                                .is_some_and(|details| details.contains_key("moyenneEtudiant"))
                    })
                })
            })
    })
}

/// Détails de la matière d'un service Hyperplanning (`matiere` : nom, couleur, moyennes).
fn subject_details(service: &Map<String, Value>) -> Option<&Map<String, Value>> {
    service
        .get("matiere")
        .and_then(|value| plain(value).as_object())
}

/// Objet qui porte les données de notes, cherché en profondeur (enveloppe `donneesSec`,
/// `dataSec`, valeurs typées…). Les listes ne sont pas parcourues.
pub fn find_grade_data(value: &Value) -> Option<&Map<String, Value>> {
    fn search(value: &Value, depth: usize) -> Option<&Map<String, Value>> {
        let Value::Object(map) = plain(value) else {
            return None;
        };
        if is_grade_data(map) {
            return Some(map);
        }
        if depth >= MAX_DEPTH {
            return None;
        }
        map.values().find_map(|child| search(child, depth + 1))
    }
    search(value, 0)
}

/// Éléments d'une liste typée : `{"_T": 24, "V": [ … ]}` ou `[ … ]`. `Err` si la valeur n'est
/// pas une liste.
fn list_items<'a>(value: &'a Value, what: &str) -> Result<&'a [Value], ParseError> {
    match plain(value) {
        Value::Array(items) => Ok(items),
        Value::Null => Ok(&[]),
        _ => Err(ParseError(format!("la liste {what} n'est pas une liste"))),
    }
}

/// Relevé lu dans un message d'Hyperplanning. `Ok(None)` : le message ne porte pas de notes
/// (autre page). `Err` : des notes sont là mais aucune n'a pu être lue.
pub fn parse_report(value: &Value) -> Result<Option<HyperplanningReport>, ParseError> {
    let Some(data) = find_grade_data(value) else {
        return Ok(None);
    };

    // Les matières d'abord : les notes d'Hyperplanning n'en portent que l'identifiant.
    let mut subjects = Vec::new();
    let mut services: HashMap<String, String> = HashMap::new();
    if let Some((key, list)) = SUBJECT_LIST_KEYS
        .iter()
        .find_map(|key| data.get(*key).map(|list| (*key, list)))
    {
        for item in list_items(list, key)?.iter().take(MAX_SUBJECTS) {
            let Some(subject) = parse_subject(item) else {
                continue;
            };
            if let Some(id) = plain(item).get("N").and_then(text) {
                services.insert(id, subject.name.clone());
            }
            subjects.push(subject);
        }
    }

    let mut grades = Vec::new();
    if let Some((key, list)) = GRADE_LIST_KEYS
        .iter()
        .find_map(|key| data.get(*key).map(|list| (*key, list)))
    {
        let items = list_items(list, key)?;
        let mut unreadable = 0usize;
        for item in items.iter().take(MAX_GRADES) {
            match parse_grade(item, &services) {
                Some(grade) => grades.push(grade),
                None => unreadable += 1,
            }
        }
        if grades.is_empty() && unreadable > 0 {
            return Err(ParseError(format!(
                "aucune des {unreadable} notes de {key} n'a pu être lue"
            )));
        }
    }

    assign_ids(&mut grades);
    // Les plus récentes d'abord ; à date égale (ou sans date), l'ordre d'Hyperplanning.
    grades.sort_by_key(|grade| std::cmp::Reverse(grade.date));

    let period = data
        .get("periode")
        .and_then(label)
        .or_else(|| most_common(grades.iter().filter_map(|grade| grade.period.as_deref())));
    Ok(Some(HyperplanningReport {
        period,
        grades,
        subjects,
        overall_average: statistic(field(data, &OVERALL_KEYS)),
        overall_out_of: out_of(data.get("baremeMoyGenerale")),
        overall_class_average: statistic(field(data, &OVERALL_CLASS_KEYS)),
    }))
}

/// Période de notation affichée par Hyperplanning (« Annuel », « Semestre 1 »…), lue dans le
/// message `PeriodeNotation` le plus récent (`periodeCourante`). `None` sans ce message.
pub fn latest_period(messages: &[Value]) -> Option<String> {
    fn search(value: &Value, depth: usize) -> Option<String> {
        let Value::Object(map) = plain(value) else {
            return None;
        };
        if let Some(current) = map.get("periodeCourante") {
            return label(current);
        }
        if depth >= MAX_DEPTH {
            return None;
        }
        map.values().find_map(|child| search(child, depth + 1))
    }
    messages.iter().rev().find_map(|message| search(message, 0))
}

fn most_common<'a>(values: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for value in values {
        match counts.iter_mut().find(|(known, _)| *known == value) {
            Some((_, count)) => *count += 1,
            None => counts.push((value, 1)),
        }
    }
    // À égalité, la première rencontrée.
    let mut best: Option<(&str, usize)> = None;
    for (value, count) in counts {
        if best.is_none_or(|(_, best_count)| count > best_count) {
            best = Some((value, count));
        }
    }
    best.map(|(value, _)| value.to_owned())
}

/// Matière d'une note : son nom (format Pronote), sinon le service de même identifiant dans
/// `services` (Hyperplanning), sinon [`UNKNOWN_SUBJECT`] pour un service inconnu. `None` sans
/// aucune matière.
fn grade_subject(map: &Map<String, Value>, services: &HashMap<String, String>) -> Option<String> {
    let value = field(map, &SUBJECT_KEYS)?;
    if let Some(name) = label(value) {
        return Some(name);
    }
    let id = resource_id(value)?;
    Some(
        services
            .get(&id)
            .cloned()
            .unwrap_or_else(|| UNKNOWN_SUBJECT.to_owned()),
    )
}

/// Note d'un élément de `listeDevoirs` ; `None` sans note ni matière. `services` : nom de la
/// matière de chaque service, par identifiant.
fn parse_grade(item: &Value, services: &HashMap<String, String>) -> Option<HyperplanningGrade> {
    let Value::Object(map) = plain(item) else {
        return None;
    };
    let mark = map.get("note").and_then(parse_mark)?;
    let subject = grade_subject(map, services)?;
    let description = field(map, &DESCRIPTION_KEYS)
        .and_then(text)
        .filter(|description| description != &subject);
    let out_of = out_of(map.get("bareme")).or_else(|| out_of(map.get("baremeParDefaut")));
    Some(HyperplanningGrade {
        id: String::new(),
        subject,
        description,
        period: map.get("periode").and_then(label),
        date: map.get("date").and_then(parse_date),
        kind: mark.kind,
        value: mark.value,
        display_value: mark.display,
        out_of,
        coefficient: map
            .get("coefficient")
            .and_then(number)
            .filter(|coefficient| *coefficient >= 0.0),
        class_average: statistic(field(map, &["moyenne", "moyenneClasse"])),
        class_min: statistic(map.get("noteMin")),
        class_max: statistic(map.get("noteMax")),
        // Hyperplanning : facultative « comme un bonus », « comme une note » ou « comme un
        // seuil » (comptée seulement au-dessus de la moyenne, si elle l'augmente…).
        is_bonus: flag(map.get("estBonus")) || flag(map.get("estFacultatifBonus")),
        is_optional: ["estFacultatif", "estFacultatifNote", "estFacultatifSeuil"]
            .iter()
            .any(|key| flag(map.get(*key))),
    })
}

/// Moyenne d'un élément de `listeServices` ; `None` sans nom. Format Pronote : nom et
/// moyennes dans le service ; Hyperplanning : dans sa `matiere`.
fn parse_subject(item: &Value) -> Option<HyperplanningSubject> {
    let Value::Object(map) = plain(item) else {
        return None;
    };
    let details = subject_details(map);
    // Une clé du service, sinon de sa matière.
    let get = |service_keys: &[&str], details_keys: &[&str]| {
        field(map, service_keys)
            .or_else(|| details.and_then(|details| field(details, details_keys)))
    };
    let name = label(item).or_else(|| map.get("matiere").and_then(label))?;
    Some(HyperplanningSubject {
        name,
        color: get(&["couleur"], &["couleur"])
            .and_then(text)
            .filter(|color| is_css_color(color)),
        average: statistic(get(&["moyEleve", "moyenne"], &["moyenneEtudiant"])),
        out_of: out_of(get(
            &["baremeMoyEleve", "baremeMoyEleveParDefaut", "baremeService"],
            &["bareme"],
        )),
        class_average: statistic(get(&["moyClasse"], &["moyenneClasse"])),
        class_min: statistic(get(&["moyMin"], &["moyenneMin"])),
        class_max: statistic(get(&["moyMax"], &["moyenneMax"])),
    })
}

/// Couleur CSS sûre : `#rgb` ou `#rrggbb` seulement (la valeur vient d'une page distante).
fn is_css_color(raw: &str) -> bool {
    raw.strip_prefix('#')
        .is_some_and(|hex| matches!(hex.len(), 3 | 6) && hex.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Identifiants stables : Hyperplanning change les siens à chaque session, ils sont donc
/// dérivés de la matière, de la date, de l'intitulé et du barème (FNV-1a), suivis d'un rang
/// pour départager deux devoirs identiques. La note n'en fait pas partie : une note modifiée
/// garde son identifiant.
fn assign_ids(grades: &mut [HyperplanningGrade]) {
    let mut seen: HashMap<u64, u32> = HashMap::new();
    for grade in grades {
        let key = format!(
            "{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}",
            grade.subject,
            grade.date.map(|date| date.to_string()).unwrap_or_default(),
            grade.description.as_deref().unwrap_or_default(),
            grade.out_of.map(format_number).unwrap_or_default(),
            grade.period.as_deref().unwrap_or_default(),
        );
        let hash = fnv1a(key.as_bytes());
        let rank = seen.entry(hash).or_insert(0);
        *rank += 1;
        grade.id = if *rank == 1 {
            format!("hp-{hash:016x}")
        } else {
            format!("hp-{hash:016x}-{rank}")
        };
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

// ---------------------------------------------------------------------------
// Diagnostic
// ---------------------------------------------------------------------------

/// Profondeur, nombre de champs et longueur de texte montrés par [`shape`].
const SHAPE_DEPTH: usize = 4;
const SHAPE_FIELDS: usize = 40;
const SHAPE_TEXT_CHARS: usize = 24;
/// Notes décrites par [`describe_grades`].
const SHAPE_GRADES: usize = 3;

/// Texte masqué : chiffres → `9`, lettres → `x`, le reste (ponctuation, espaces) gardé, tronqué à
/// [`SHAPE_TEXT_CHARS`] et suivi de sa longueur s'il est plus long.
fn masked(raw: &str) -> String {
    let mut text: String = raw
        .chars()
        .take(SHAPE_TEXT_CHARS)
        .map(|c| {
            if c.is_numeric() {
                '9'
            } else if c.is_alphabetic() {
                'x'
            } else if c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let length = raw.chars().count();
    if length > SHAPE_TEXT_CHARS {
        text.push_str(&format!("…({length})"));
    }
    text
}

/// Forme d'une valeur, **sans aucune donnée réelle**, pour le journal de diagnostic : clés,
/// types Index Éducation (`_T`, `G`), sortes de valeurs, textes et nombres masqués
/// (`"99/99/9999"`, `"xxxxx xx xxxxx…(31)"`). Une liste montre sa taille et son premier élément.
pub fn shape(value: &Value) -> String {
    fn walk(value: &Value, depth: usize, out: &mut String) {
        match value {
            Value::Null => out.push_str("null"),
            Value::Bool(_) => out.push_str("bool"),
            Value::Number(number) => out.push_str(&masked(&number.to_string())),
            Value::String(text) => {
                out.push('"');
                out.push_str(&masked(text));
                out.push('"');
            }
            Value::Array(items) => {
                out.push_str(&format!("[{}", items.len()));
                if let Some(first) = items.first() {
                    out.push_str(": ");
                    if depth >= SHAPE_DEPTH {
                        out.push('…');
                    } else {
                        walk(first, depth + 1, out);
                    }
                }
                out.push(']');
            }
            Value::Object(map) => {
                if depth >= SHAPE_DEPTH {
                    out.push_str(&format!("{{…{}}}", map.len()));
                    return;
                }
                out.push('{');
                for (index, (key, child)) in map.iter().enumerate() {
                    if index == SHAPE_FIELDS {
                        out.push_str(&format!(", …{}", map.len() - SHAPE_FIELDS));
                        break;
                    }
                    if index > 0 {
                        out.push_str(", ");
                    }
                    // Les clés sont des noms de champs du protocole ; bornées par prudence.
                    out.extend(key.chars().take(40).filter(|c| !c.is_control()));
                    out.push(':');
                    // Types d'Index Éducation : de petits codes, gardés tels quels.
                    match child {
                        Value::Number(number)
                            if matches!(key.as_str(), "_T" | "G")
                                && number.as_u64().is_some_and(|code| code < 1_000) =>
                        {
                            out.push_str(&number.to_string());
                        }
                        _ => walk(child, depth + 1, out),
                    }
                }
                out.push('}');
            }
        }
    }
    let mut out = String::new();
    walk(value, 0, &mut out);
    out
}

/// Forme des données de notes d'un message (clés du relevé, puis les premières notes), pour le
/// journal quand elles sont illisibles. `None` si le message ne porte pas de notes.
pub fn describe_grades(value: &Value) -> Option<String> {
    let data = find_grade_data(value)?;
    let keys: Vec<&str> = data.keys().map(String::as_str).take(SHAPE_FIELDS).collect();
    let mut out = format!("clés : {}", keys.join(", "));
    if let Some((key, list)) = GRADE_LIST_KEYS
        .iter()
        .find_map(|key| data.get(*key).map(|list| (*key, list)))
    {
        match plain(list) {
            Value::Array(items) => {
                out.push_str(&format!(" ; {key} : {} élément(s)", items.len()));
                for (index, item) in items.iter().take(SHAPE_GRADES).enumerate() {
                    out.push_str(&format!(" ; [{index}] {}", shape(item)));
                }
            }
            other => out.push_str(&format!(" ; {key} : {}", shape(other))),
        }
    }
    Some(out)
}

/// Relevé le plus récent parmi des messages capturés (du plus ancien au plus récent) : le
/// dernier message qui porte des notes l'emporte. L'erreur n'est rendue que si aucun relevé
/// n'a pu être lu.
pub fn latest_report(messages: &[Value]) -> Result<Option<HyperplanningReport>, ParseError> {
    let mut error = None;
    for message in messages.iter().rev() {
        match parse_report(message) {
            Ok(Some(report)) => return Ok(Some(report)),
            Ok(None) => {}
            Err(err) => {
                error.get_or_insert(err);
            }
        }
    }
    match error {
        Some(err) => Err(err),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture(name: &str) -> Value {
        let raw = match name {
            "dernieres_notes" => include_str!("fixtures/dernieres_notes.json"),
            "dernieres_notes_data" => include_str!("fixtures/dernieres_notes_data.json"),
            "parametres_utilisateur" => include_str!("fixtures/parametres_utilisateur.json"),
            "page_dernieres_notes" => include_str!("fixtures/page_dernieres_notes.json"),
            "periode_notation" => include_str!("fixtures/periode_notation.json"),
            other => panic!("fixture inconnue : {other}"),
        };
        serde_json::from_str(raw).unwrap()
    }

    fn date(year: i32, month: u32, day: u32) -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(year, month, day)
    }

    #[test]
    fn typed_values_are_unwrapped() {
        assert_eq!(plain(&json!({"_T": 10, "V": "15,50"})), &json!("15,50"));
        assert_eq!(plain(&json!({"V": [1, 2]})), &json!([1, 2]));
        assert_eq!(
            plain(&json!({"_T": 24, "V": {"_T": 10, "V": "x"}})),
            &json!("x")
        );
        // Un objet ordinaire qui a aussi un champ « V » n'est pas déballé.
        let object = json!({"V": 1, "L": "Maths"});
        assert_eq!(plain(&object), &object);
    }

    #[test]
    fn decimals_are_read_the_french_way() {
        assert_eq!(parse_decimal("15,50"), Some(15.5));
        assert_eq!(parse_decimal(" 15.5 "), Some(15.5));
        assert_eq!(parse_decimal("20"), Some(20.0));
        assert_eq!(parse_decimal("1\u{202f}234,5"), Some(1234.5));
        assert_eq!(parse_decimal("-2"), Some(-2.0));
        for garbage in ["", "Abs", "|1", "12/20", "1,2,3", "-", ",", "NaN", "inf"] {
            assert_eq!(parse_decimal(garbage), None, "{garbage:?}");
        }
        assert_eq!(format_number(15.5), "15,5");
        assert_eq!(format_number(20.0), "20");
        assert_eq!(format_number(12.25), "12,25");
    }

    #[test]
    fn marks_numbers_codes_and_mentions() {
        let mark = |value: Value| parse_mark(&value).unwrap();

        let grade = mark(json!({"_T": 10, "V": "15,50"}));
        assert_eq!(grade.kind, HyperplanningMarkKind::Grade);
        assert_eq!(grade.value, Some(15.5));
        assert_eq!(grade.display, "15,50");
        assert_eq!(mark(json!("8.25")).display, "8,25");
        assert_eq!(mark(json!(12)).display, "12");

        for (code, kind, display, value) in [
            ("|1", HyperplanningMarkKind::Absent, "Abs", None),
            ("|2", HyperplanningMarkKind::Exempted, "Disp", None),
            ("|3", HyperplanningMarkKind::NotGraded, "N.Not", None),
            ("|4", HyperplanningMarkKind::Unfit, "Inap", None),
            ("|5", HyperplanningMarkKind::NotReturned, "N.Rdu", None),
            (
                "|6",
                HyperplanningMarkKind::AbsentZero,
                "Abs (0)",
                Some(0.0),
            ),
            (
                "|7",
                HyperplanningMarkKind::NotReturnedZero,
                "N.Rdu (0)",
                Some(0.0),
            ),
            (
                "|8",
                HyperplanningMarkKind::Congratulations,
                "Félicitations",
                None,
            ),
        ] {
            let parsed = mark(json!({"_T": 10, "V": code}));
            assert_eq!(parsed.kind, kind, "{code}");
            assert_eq!(parsed.display, display, "{code}");
            assert_eq!(parsed.value, value, "{code}");
        }

        // Mentions écrites : le texte d'Hyperplanning est gardé.
        for (raw, kind) in [
            ("Abs", HyperplanningMarkKind::Absent),
            ("ABSENT", HyperplanningMarkKind::Absent),
            ("Disp", HyperplanningMarkKind::Exempted),
            ("Dispensé", HyperplanningMarkKind::Exempted),
            ("N.Not", HyperplanningMarkKind::NotGraded),
            ("Non rendu", HyperplanningMarkKind::NotReturned),
        ] {
            let parsed = mark(json!(raw));
            assert_eq!(parsed.kind, kind, "{raw}");
            assert_eq!(parsed.display, raw);
            assert_eq!(parsed.value, None);
        }

        let other = mark(json!("A+"));
        assert_eq!(other.kind, HyperplanningMarkKind::Other);
        assert_eq!(other.display, "A+");
        assert_eq!(mark(json!("|42")).kind, HyperplanningMarkKind::Other);

        for empty in [
            json!(""),
            json!("  "),
            json!(null),
            json!({"_T": 10, "V": ""}),
        ] {
            assert_eq!(parse_mark(&empty), None, "{empty}");
        }
    }

    #[test]
    fn dates_in_both_formats() {
        assert_eq!(parse_date(&json!("14/11/2026")), date(2026, 11, 14));
        assert_eq!(
            parse_date(&json!({"_T": 7, "V": "03/02/2027 08:30:00"})),
            date(2027, 2, 3)
        );
        assert_eq!(
            parse_date(&json!("2026-11-14T00:00:00")),
            date(2026, 11, 14)
        );
        assert_eq!(parse_date(&json!("31/02/2026")), None);
        assert_eq!(parse_date(&json!("demain")), None);
        assert_eq!(parse_date(&json!(12)), None);
    }

    #[test]
    fn latest_grades_page_is_read_in_full() {
        let report = parse_report(&fixture("dernieres_notes")).unwrap().unwrap();
        assert_eq!(report.period.as_deref(), Some("Semestre 1"));
        assert_eq!(report.overall_average, Some(13.42));
        assert_eq!(report.overall_out_of, Some(20.0));
        assert_eq!(report.overall_class_average, Some(12.1));

        // Les plus récentes d'abord.
        let summary: Vec<(&str, Option<&str>, &str)> = report
            .grades
            .iter()
            .map(|grade| {
                (
                    grade.subject.as_str(),
                    grade.description.as_deref(),
                    grade.display_value.as_str(),
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                (
                    "Algorithmique avancée",
                    Some("Projet : graphe des trajets"),
                    "17,00"
                ),
                ("Anglais professionnel", Some("Oral : pitch"), "Abs"),
                ("Bases de données", Some("Partiel"), "8,50"),
                (
                    "Anglais professionnel",
                    Some("Compréhension écrite"),
                    "Disp"
                ),
                ("Algorithmique avancée", Some("Contrôle continu 1"), "14,50"),
                ("Bases de données", None, "N.Rdu (0)"),
            ]
        );

        let project = &report.grades[0];
        assert_eq!(project.kind, HyperplanningMarkKind::Grade);
        assert_eq!(project.value, Some(17.0));
        assert_eq!(project.out_of, Some(20.0));
        assert_eq!(project.coefficient, Some(2.0));
        assert_eq!(project.class_average, Some(13.25));
        assert_eq!(project.class_min, Some(6.0));
        assert_eq!(project.class_max, Some(19.5));
        assert_eq!(project.date, date(2026, 11, 27));
        assert_eq!(project.period.as_deref(), Some("Semestre 1"));
        assert!(!project.is_bonus && !project.is_optional);

        // Barème sur 10, note facultative, moyenne de classe en mention ignorée.
        let partial = &report.grades[2];
        assert_eq!(partial.value, Some(8.5));
        assert_eq!(partial.out_of, Some(10.0));
        assert_eq!(partial.coefficient, Some(1.5));
        assert_eq!(partial.class_average, None);
        assert!(partial.is_optional);

        let absent = &report.grades[1];
        assert_eq!(absent.kind, HyperplanningMarkKind::Absent);
        assert_eq!(absent.value, None);
        assert_eq!(absent.class_average, Some(11.0));

        let zero = &report.grades[5];
        assert_eq!(zero.kind, HyperplanningMarkKind::NotReturnedZero);
        assert_eq!(zero.value, Some(0.0));
        assert_eq!(zero.date, None);

        let subjects: Vec<(&str, Option<f64>, Option<f64>)> = report
            .subjects
            .iter()
            .map(|subject| {
                (
                    subject.name.as_str(),
                    subject.average,
                    subject.class_average,
                )
            })
            .collect();
        assert_eq!(
            subjects,
            [
                ("Algorithmique avancée", Some(15.75), Some(12.4)),
                ("Anglais professionnel", None, Some(13.0)),
                ("Bases de données", Some(11.0), Some(10.2)),
            ]
        );
        assert_eq!(report.subjects[0].color.as_deref(), Some("#3f8fd2"));
        assert_eq!(report.subjects[0].out_of, Some(20.0));
        assert_eq!(report.subjects[0].class_min, Some(4.5));
        assert_eq!(report.subjects[0].class_max, Some(18.0));
        // Couleur douteuse : ignorée.
        assert_eq!(report.subjects[2].color, None);
    }

    /// Format relevé sur le vrai Hyperplanning YNOV (`PageDernieresNotes`, anonymisé) : la note ne
    /// porte que l'identifiant de son service, la matière est dans `listeServices`.
    #[test]
    fn ynov_hyperplanning_latest_grades_are_read_in_full() {
        let report = parse_report(&fixture("page_dernieres_notes"))
            .unwrap()
            .unwrap();
        assert_eq!(report.period, None, "la période vient de PeriodeNotation");
        assert_eq!(report.overall_average, Some(13.42));
        assert_eq!(report.overall_class_average, Some(12.1));
        assert_eq!(report.overall_out_of, None);

        // Les plus récentes d'abord ; à date égale, l'ordre d'Hyperplanning.
        let summary: Vec<(&str, Option<&str>, &str, Option<NaiveDate>)> = report
            .grades
            .iter()
            .map(|grade| {
                (
                    grade.subject.as_str(),
                    grade.description.as_deref(),
                    grade.display_value.as_str(),
                    grade.date,
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                (
                    "Anglais.pro & communication",
                    Some("Quiz"),
                    "Disp",
                    date(2026, 12, 4)
                ),
                (UNKNOWN_SUBJECT, Some("Soutenance"), "14", date(2026, 12, 4)),
                (
                    "Anglais.pro & communication",
                    Some("Oral"),
                    "8,5",
                    date(2026, 12, 2)
                ),
                (
                    "Réseaux & sécurité",
                    Some("TP noté"),
                    "Abs",
                    date(2026, 11, 27)
                ),
                (
                    "Réseaux & sécurité",
                    Some("Partiel réseau"),
                    "13,5",
                    date(2026, 11, 20)
                ),
                (
                    "Développement web",
                    Some("Projet"),
                    "12",
                    date(2026, 10, 13)
                ),
                ("Développement web", None, "15", date(2026, 10, 6)),
            ]
        );

        let first = &report.grades[6];
        assert_eq!(first.kind, HyperplanningMarkKind::Grade);
        assert_eq!(first.value, Some(15.0));
        assert_eq!(first.out_of, Some(20.0));
        assert_eq!(first.coefficient, Some(1.0));
        assert_eq!(first.class_average, Some(12.35));
        assert_eq!(first.class_min, Some(6.0));
        assert_eq!(first.class_max, Some(18.0));
        assert_eq!(first.period, None);
        assert!(!first.is_bonus && !first.is_optional);

        // Coefficient décimal à la française.
        assert_eq!(report.grades[4].coefficient, Some(1.5));
        assert_eq!(report.grades[4].class_min, Some(4.5));

        // Barème sur 10, facultative « comme une note ».
        let oral = &report.grades[2];
        assert_eq!(oral.value, Some(8.5));
        assert_eq!(oral.out_of, Some(10.0));
        assert_eq!(oral.class_average, Some(7.5));
        assert!(oral.is_optional && !oral.is_bonus);

        // Absent : pas de valeur, mais les statistiques de la promotion.
        let absent = &report.grades[3];
        assert_eq!(absent.kind, HyperplanningMarkKind::Absent);
        assert_eq!(absent.value, None);
        assert_eq!(absent.class_max, Some(16.25));

        // Dispensé, facultative « comme un bonus », statistiques vides.
        let quiz = &report.grades[0];
        assert_eq!(quiz.kind, HyperplanningMarkKind::Exempted);
        assert_eq!(quiz.coefficient, Some(0.5));
        assert!(quiz.is_bonus && !quiz.is_optional);
        assert_eq!(
            (quiz.class_average, quiz.class_min, quiz.class_max),
            (None, None, None)
        );

        // Service absent de listeServices : la note est gardée, facultative « comme un seuil ».
        assert!(report.grades[1].is_optional);

        /// Nom, couleur, moyenne, moyenne de la promotion.
        type SubjectRow<'a> = (&'a str, Option<&'a str>, Option<f64>, Option<f64>);
        let subjects: Vec<SubjectRow> = report
            .subjects
            .iter()
            .map(|subject| {
                (
                    subject.name.as_str(),
                    subject.color.as_deref(),
                    subject.average,
                    subject.class_average,
                )
            })
            .collect();
        assert_eq!(
            subjects,
            [
                (
                    "Développement web",
                    Some("#3f8fd2"),
                    Some(13.2),
                    Some(12.71)
                ),
                (
                    "Réseaux & sécurité",
                    Some("#a1c349"),
                    Some(13.5),
                    Some(10.8)
                ),
                // Couleur douteuse ignorée, moyenne vide.
                ("Anglais.pro & communication", None, None, Some(15.0)),
            ]
        );
        let web = &report.subjects[0];
        assert_eq!(web.out_of, Some(20.0));
        assert_eq!((web.class_min, web.class_max), (Some(8.25), Some(17.5)));

        // Identifiants stables et distincts, même à date égale.
        let ids: std::collections::HashSet<&str> = report
            .grades
            .iter()
            .map(|grade| grade.id.as_str())
            .collect();
        assert_eq!(ids.len(), report.grades.len());
    }

    #[test]
    fn grades_whose_service_is_unknown_keep_a_subject() {
        let services = HashMap::from([("1#a".to_owned(), "Maths".to_owned())]);
        let grade = |service: Value| {
            parse_grade(&json!({"note": "12", "service": service}), &services)
                .map(|grade| grade.subject)
        };
        assert_eq!(
            grade(json!({"_T": 24, "V": {"N": "1#a"}})).as_deref(),
            Some("Maths")
        );
        assert_eq!(
            grade(json!({"_T": 24, "V": {"N": "2#b"}})).as_deref(),
            Some(UNKNOWN_SUBJECT)
        );
        // Un nom l'emporte sur l'identifiant.
        assert_eq!(
            grade(json!({"_T": 24, "V": {"N": "1#a", "L": "Physique"}})).as_deref(),
            Some("Physique")
        );
        // Ni nom ni identifiant : illisible.
        assert_eq!(grade(json!({"_T": 24, "V": {}})), None);
        assert_eq!(grade(json!(null)), None);
    }

    #[test]
    fn the_displayed_period_comes_from_periode_notation() {
        let period = fixture("periode_notation");
        let grades = fixture("page_dernieres_notes");
        assert_eq!(parse_report(&period), Ok(None));
        assert_eq!(
            latest_period(&[period.clone(), grades.clone()]).as_deref(),
            Some("Annuel")
        );
        assert_eq!(latest_period(std::slice::from_ref(&grades)), None);
        assert_eq!(latest_period(&[]), None);
        let older = json!({"data": {"periodeCourante": {"L": "Semestre 1"}}});
        assert_eq!(
            latest_period(&[older, period]).as_deref(),
            Some("Annuel"),
            "le plus récent l'emporte"
        );
        // Le relevé reste celui de PageDernieresNotes, même suivi de PeriodeNotation.
        let report = latest_report(&[grades, fixture("periode_notation")])
            .unwrap()
            .unwrap();
        assert_eq!(report.grades.len(), 7);
    }

    #[test]
    fn newer_envelope_and_name_variants_are_read() {
        let report = parse_report(&fixture("dernieres_notes_data"))
            .unwrap()
            .unwrap();
        assert_eq!(report.grades.len(), 3);
        assert!(report.subjects.is_empty());
        assert_eq!(report.overall_average, None);
        assert_eq!(report.period, None);

        let first = &report.grades[0];
        assert_eq!(first.subject, "Réseaux et sécurité");
        assert_eq!(first.description.as_deref(), Some("TP noté : pare-feu"));
        assert_eq!(first.display_value, "12,5");
        assert_eq!(first.value, Some(12.5));
        assert_eq!(first.out_of, Some(20.0), "barème par défaut");
        assert_eq!(first.coefficient, Some(1.0));
        assert!(first.is_bonus);

        assert_eq!(report.grades[1].kind, HyperplanningMarkKind::Absent);
        assert_eq!(report.grades[1].display_value, "Abs");
        assert_eq!(report.grades[2].kind, HyperplanningMarkKind::Other);
        assert_eq!(report.grades[2].display_value, "A");
    }

    #[test]
    fn other_pages_carry_no_grades() {
        assert_eq!(parse_report(&fixture("parametres_utilisateur")), Ok(None));
        // Une liste de matières sans moyenne (emploi du temps…) n'est pas un relevé…
        let timetable =
            json!({"donnees": {"listeServices": {"_T": 24, "V": [{"L": "Maths", "N": "1"}]}}});
        assert_eq!(parse_report(&timetable), Ok(None));
        // … avec des moyennes, si.
        let averages =
            json!({"listeServices": [{"L": "Maths", "moyEleve": {"_T": 10, "V": "12,00"}}]});
        let report = parse_report(&averages).unwrap().unwrap();
        assert!(report.grades.is_empty());
        assert_eq!(report.subjects[0].average, Some(12.0));
        for value in [
            json!(null),
            json!([]),
            json!("texte"),
            json!({"nom": "PageAccueil"}),
        ] {
            assert_eq!(parse_report(&value), Ok(None), "{value}");
        }
    }

    #[test]
    fn unreadable_grades_are_an_error_not_a_crash() {
        let broken = json!({"donnees": {"listeDevoirs": {"_T": 24, "V": [{"N": "1"}, 3, "x"]}}});
        assert!(parse_report(&broken).is_err());
        let not_a_list = json!({"listeDevoirs": {"_T": 24, "V": "oups"}});
        assert!(parse_report(&not_a_list).is_err());

        // Une seule note illisible parmi d'autres est ignorée.
        let mixed = json!({"listeDevoirs": [
            {"note": "12", "service": {"L": "Maths"}},
            {"note": "13"},
        ]});
        assert_eq!(parse_report(&mixed).unwrap().unwrap().grades.len(), 1);

        // Liste vide : un relevé sans note (début d'année), pas une erreur.
        let empty =
            json!({"listeDevoirs": {"_T": 24, "V": []}, "moyGenerale": {"_T": 10, "V": ""}});
        let report = parse_report(&empty).unwrap().unwrap();
        assert!(report.grades.is_empty());
        assert_eq!(report.overall_average, None);
    }

    #[test]
    fn ids_are_stable_across_sessions_and_distinct() {
        let report = parse_report(&fixture("dernieres_notes")).unwrap().unwrap();
        let again = parse_report(&fixture("dernieres_notes")).unwrap().unwrap();
        let ids: Vec<&str> = report
            .grades
            .iter()
            .map(|grade| grade.id.as_str())
            .collect();
        assert_eq!(
            ids,
            again
                .grades
                .iter()
                .map(|grade| grade.id.as_str())
                .collect::<Vec<_>>()
        );
        let unique: std::collections::HashSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len());
        assert!(ids.iter().all(|id| id.starts_with("hp-")));

        // Les identifiants de session d'Hyperplanning (« N ») et la note n'y entrent pas.
        let session = |n: &str, note: &str| json!({"listeDevoirs": [{"N": n, "note": note, "service": {"L": "Maths"}, "date": "01/12/2026"}]});
        let first = parse_report(&session("12#abc", "10")).unwrap().unwrap();
        let second = parse_report(&session("12#xyz", "14")).unwrap().unwrap();
        assert_eq!(first.grades[0].id, second.grades[0].id);

        // Deux devoirs identiques : départagés par leur rang.
        let twins = json!({"listeDevoirs": [
            {"note": "10", "service": "Maths", "date": "01/12/2026"},
            {"note": "12", "service": "Maths", "date": "01/12/2026"},
        ]});
        let twins = parse_report(&twins).unwrap().unwrap();
        assert_ne!(twins.grades[0].id, twins.grades[1].id);
        assert!(twins.grades[1].id.ends_with("-2"));
    }

    #[test]
    fn the_latest_message_with_grades_wins() {
        let older = json!({"listeDevoirs": [{"note": "10", "service": "Maths"}]});
        let newer = json!({"listeDevoirs": [{"note": "18", "service": "Physique"}]});
        let other = fixture("parametres_utilisateur");
        let report = latest_report(&[older.clone(), newer, other.clone()])
            .unwrap()
            .unwrap();
        assert_eq!(report.grades[0].subject, "Physique");
        assert_eq!(latest_report(std::slice::from_ref(&other)), Ok(None));
        assert_eq!(latest_report(&[]), Ok(None));
        let broken = json!({"listeDevoirs": "oups"});
        assert!(latest_report(&[broken.clone(), other]).is_err());
        // Une erreur n'empêche pas un relevé lisible.
        assert!(latest_report(&[older, broken]).unwrap().is_some());
    }

    #[test]
    fn shapes_never_show_real_values() {
        let item = json!({
            "N": "41#Zk8sQ1x",
            "G": 60,
            "_T": 24,
            "note": {"_T": 10, "V": "14,50"},
            "date": {"_T": 7, "V": "02/10/2026"},
            "matiere": {"_T": 24, "V": {"L": "Algorithmique avancée", "N": "12#Aa1"}},
            "commentaire": "Un intitulé bien plus long que vingt-quatre caractères",
            "coefficient": 1.5,
            "estBonus": false,
            "liste": [{"L": "Élève"}, {"L": "autre"}],
            "vide": null,
        });
        let described_item = shape(&item);
        assert_eq!(
            described_item,
            concat!(
                r#"{G:60, N:"99#xx9xx9x", _T:24, coefficient:9.9, "#,
                r#"commentaire:"xx xxxxxxxx xxxx xxxx xx…(54)", date:{V:"99/99/9999", _T:7}, "#,
                r#"estBonus:bool, liste:[2: {L:"xxxxx"}], "#,
                r#"matiere:{V:{L:"xxxxxxxxxxxxx xxxxxxx", N:"99#xx9"}, _T:24}, "#,
                r#"note:{V:"99,99", _T:10}, vide:null}"#
            )
        );
        for real in [
            "Zk8sQ",
            "Algorithmique",
            "14,50",
            "2026",
            "intitulé",
            "Élève",
        ] {
            assert!(!described_item.contains(real), "{real}");
        }

        let report = fixture("dernieres_notes");
        let described = describe_grades(&report).unwrap();
        assert!(
            described.starts_with("clés : baremeMoyGenerale, listeDevoirs, listeServices"),
            "{described}"
        );
        assert!(
            described.contains("listeDevoirs : 6 élément(s)"),
            "{described}"
        );
        assert!(described.contains("[2] {"), "{described}");
        assert!(!described.contains("[3] {"), "{described}");
        assert!(!described.contains("Algorithmique"), "{described}");
        assert_eq!(describe_grades(&fixture("parametres_utilisateur")), None);

        // Profondeur et largeur bornées.
        let mut deep = json!("x");
        for _ in 0..10 {
            deep = json!({ "a": deep });
        }
        assert_eq!(shape(&deep), "{a:{a:{a:{a:{…1}}}}}");
        let wide: Map<String, Value> = (0..60).map(|i| (format!("k{i:02}"), json!(i))).collect();
        assert!(shape(&Value::Object(wide)).ends_with(", …20}"));
    }

    #[test]
    fn sizes_are_bounded() {
        let many: Vec<Value> = (0..MAX_GRADES + 50)
            .map(|index| json!({"note": "10", "service": "Maths", "commentaire": format!("Devoir {index}")}))
            .collect();
        let report = parse_report(&json!({ "listeDevoirs": many }))
            .unwrap()
            .unwrap();
        assert_eq!(report.grades.len(), MAX_GRADES);

        let long = "x".repeat(5_000);
        let report = parse_report(
            &json!({"listeDevoirs": [{"note": "10", "service": "Maths", "commentaire": long}]}),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            report.grades[0]
                .description
                .as_ref()
                .map(|text| text.chars().count()),
            Some(MAX_TEXT_CHARS)
        );

        // Imbrication trop profonde : ignorée sans débordement de pile.
        let mut deep = json!({"listeDevoirs": [{"note": "10", "service": "Maths"}]});
        for _ in 0..MAX_DEPTH + 2 {
            deep = json!({ "donnees": deep });
        }
        assert_eq!(parse_report(&deep), Ok(None));
    }
}
