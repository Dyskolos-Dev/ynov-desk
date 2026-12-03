//! Enregistrements « libellé → valeur », indépendants du format de la page.
//!
//! Une page de l'extranet peut être du HTML (tableaux, listes de définitions…) ou du JSON
//! (API d'une application monopage). Les deux sont ramenés à des [`Record`] dont les clés
//! sont normalisées (minuscules, sans accents, `firstName` → `first name`) : chaque page
//! associe ensuite ses champs à une liste d'alias, quel que soit le format d'origine.

use scraper::{Html, Selector};
use serde_json::Value;

use super::table::{tables, Table};
use super::text::{element_text, non_empty, normalize_label};

/// Ensemble de champs (clé normalisée, valeur texte), dans l'ordre de la source.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Record {
    pub fields: Vec<(String, String)>,
    /// Regroupement (ligne intermédiaire d'un tableau, ex. « Semestre 1 »).
    pub group: Option<String>,
    /// Titre ou légende du tableau d'origine.
    pub context: Option<String>,
}

fn usable(field: &(String, String)) -> Option<(&str, String)> {
    non_empty(&field.1).map(|value| (field.0.as_str(), value))
}

impl Record {
    /// Premier champ non vide dont la clé vaut l'un des `aliases` (prioritaire) ou commence par
    /// l'un d'eux suivi d'un espace. Renvoie la clé trouvée et la valeur.
    pub fn get_with_key(&self, aliases: &[&str]) -> Option<(&str, String)> {
        aliases
            .iter()
            .find_map(|alias| {
                self.fields
                    .iter()
                    .filter(|(key, _)| key == alias)
                    .find_map(usable)
            })
            .or_else(|| {
                aliases.iter().find_map(|alias| {
                    let prefix = format!("{alias} ");
                    self.fields
                        .iter()
                        .filter(|(key, _)| key.starts_with(&prefix))
                        .find_map(usable)
                })
            })
    }

    /// Voir [`Record::get_with_key`].
    pub fn get(&self, aliases: &[&str]) -> Option<String> {
        self.get_with_key(aliases).map(|(_, value)| value)
    }

    /// Comme [`Record::get`], mais seulement sur une clé exactement égale à un alias.
    pub fn get_exact(&self, aliases: &[&str]) -> Option<String> {
        aliases.iter().find_map(|alias| {
            self.fields
                .iter()
                .filter(|(key, _)| key == alias)
                .find_map(|(_, value)| non_empty(value))
        })
    }
}

/// Clé JSON normalisée : `firstName` → `first name`, `date_debut` → `date debut`.
pub fn json_key(raw: &str) -> String {
    let mut spaced = String::with_capacity(raw.len() + 4);
    let mut previous_lower = false;
    for ch in raw.chars() {
        if ch.is_uppercase() && previous_lower {
            spaced.push(' ');
        }
        previous_lower = ch.is_lowercase() || ch.is_ascii_digit();
        spaced.push(ch);
    }
    normalize_label(&spaced)
}

/// `true` si le corps ressemble à du JSON.
pub fn looks_like_json(body: &str) -> bool {
    matches!(body.trim_start().chars().next(), Some('{' | '['))
}

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

/// Objet JSON aplati sur un niveau (`{"course": {"name": "X"}}` → `course name = X`).
fn object_record(object: &serde_json::Map<String, Value>) -> Record {
    let mut fields = Vec::new();
    for (key, value) in object {
        let key = json_key(key);
        match value {
            Value::Object(inner) => {
                for (inner_key, inner_value) in inner {
                    if let Some(text) = scalar(inner_value) {
                        fields.push((format!("{key} {}", json_key(inner_key)), text));
                    }
                }
            }
            Value::Array(items) => {
                let texts: Vec<String> = items.iter().filter_map(scalar).collect();
                if !texts.is_empty() {
                    fields.push((key, texts.join(", ")));
                }
            }
            other => {
                if let Some(text) = scalar(other) {
                    fields.push((key, text));
                }
            }
        }
    }
    Record {
        fields,
        ..Record::default()
    }
}

/// Liste d'objets d'un document JSON : le tableau racine, ou le premier tableau d'objets
/// trouvé sous l'une des clés `preferred` puis sous n'importe quelle clé.
/// `Err` si le JSON est invalide ou ne contient pas de liste.
pub fn json_records(body: &str, preferred: &[&str]) -> Result<Vec<Record>, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|err| format!("JSON invalide ({err})"))?;
    let objects = |items: &Vec<Value>| -> Vec<Record> {
        items
            .iter()
            .filter_map(Value::as_object)
            .map(object_record)
            .collect()
    };
    match &value {
        Value::Array(items) => Ok(objects(items)),
        Value::Object(map) => {
            let array_under = |key: &str| {
                map.iter()
                    .find(|(k, _)| json_key(k) == key)
                    .and_then(|(_, v)| v.as_array())
            };
            preferred
                .iter()
                .find_map(|key| array_under(key))
                .or_else(|| {
                    map.values()
                        .filter_map(Value::as_array)
                        .find(|items| items.iter().any(Value::is_object))
                })
                .map(objects)
                .ok_or_else(|| "aucune liste trouvée dans la réponse JSON".to_owned())
        }
        _ => Err("réponse JSON inattendue".to_owned()),
    }
}

/// Objet JSON racine (ou sous l'une des clés `preferred`), aplati.
pub fn json_object(body: &str, preferred: &[&str]) -> Result<Record, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|err| format!("JSON invalide ({err})"))?;
    let map = value
        .as_object()
        .ok_or_else(|| "objet JSON attendu".to_owned())?;
    let nested = preferred.iter().find_map(|key| {
        map.iter()
            .find(|(k, _)| json_key(k) == *key)
            .and_then(|(_, v)| v.as_object())
    });
    Ok(object_record(nested.unwrap_or(map)))
}

/// Lignes de tous les tableaux qui ont les colonnes `required`.
pub fn table_records(document: &Html, required: &[&[&str]]) -> Option<Vec<Record>> {
    let matching: Vec<Table> = tables(document)
        .into_iter()
        .filter(|table| table.has_columns(required))
        .collect();
    if matching.is_empty() {
        return None;
    }
    Some(
        matching
            .iter()
            .flat_map(|table| {
                table.rows.iter().map(|row| Record {
                    fields: table
                        .headers
                        .iter()
                        .cloned()
                        .zip(row.cells.iter().cloned())
                        .collect(),
                    group: row.group.clone(),
                    context: table.context.clone(),
                })
            })
            .collect(),
    )
}

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("sélecteur CSS invalide dans le code")
}

/// Paires libellé/valeur d'une page de fiche : `dl > dt + dd`, lignes de tableau à deux
/// cellules, `label[for]` + champ (`input`, `select`, `textarea` ou élément) et `[data-field]`.
pub fn labelled_values(document: &Html) -> Record {
    let mut fields = Vec::new();

    for list in document.select(&selector("dl")) {
        let mut label: Option<String> = None;
        for child in list.child_elements().flat_map(|child| {
            // Les `<div>` qui regroupent `dt`/`dd` sont autorisés en HTML5.
            if child.value().name() == "div" {
                child.child_elements().collect::<Vec<_>>()
            } else {
                vec![child]
            }
        }) {
            match child.value().name() {
                "dt" => label = Some(normalize_label(&element_text(child))),
                "dd" => {
                    if let Some(label) = label.take() {
                        fields.push((label, element_text(child)));
                    }
                }
                _ => {}
            }
        }
    }

    for row in document.select(&selector("tr")) {
        let cells: Vec<_> = row
            .child_elements()
            .filter(|cell| matches!(cell.value().name(), "td" | "th"))
            .collect();
        if let [label, value] = cells.as_slice() {
            fields.push((normalize_label(&element_text(*label)), element_text(*value)));
        }
    }

    for label in document.select(&selector("label[for]")) {
        let Some(id) = label.attr("for").filter(|id| !id.contains(['"', '\\'])) else {
            continue;
        };
        let Ok(target) = Selector::parse(&format!("[id=\"{id}\"]")) else {
            continue;
        };
        if let Some(field) = document.select(&target).next() {
            let value = field
                .attr("value")
                .map(str::to_owned)
                .unwrap_or_else(|| element_text(field));
            fields.push((normalize_label(&element_text(label)), value));
        }
    }

    for element in document.select(&selector("[data-field]")) {
        if let Some(name) = element.attr("data-field") {
            let value = element
                .attr("data-value")
                .map(str::to_owned)
                .unwrap_or_else(|| element_text(element));
            fields.push((json_key(name), value));
        }
    }

    Record {
        fields,
        ..Record::default()
    }
}

/// `true` si le texte de la page contient l'un des messages « liste vide » (`aucune note`…).
pub fn has_empty_message(document: &Html, phrases: &[&str]) -> bool {
    let body = normalize_label(&element_text(document.root_element()));
    phrases.iter().any(|phrase| body.contains(phrase))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_json_keys() {
        assert_eq!(json_key("firstName"), "first name");
        assert_eq!(json_key("date_debut"), "date debut");
        assert_eq!(json_key("photoURL"), "photo url");
        assert_eq!(json_key("allDay"), "all day");
    }

    #[test]
    fn record_lookup_prefers_exact_keys() {
        let record = Record {
            fields: vec![
                ("note 20".into(), "14".into()),
                ("note".into(), " ".into()),
                ("nom complet".into(), "DUPONT Marie".into()),
                ("nom".into(), "Dupont".into()),
            ],
            ..Record::default()
        };
        // « note » exact est vide : on se rabat sur le préfixe.
        assert_eq!(
            record.get_with_key(&["note"]),
            Some(("note 20", "14".into()))
        );
        assert_eq!(record.get(&["nom"]), Some("Dupont".into()));
        assert_eq!(record.get_exact(&["prenom"]), None);
    }

    #[test]
    fn reads_json_lists_and_objects() {
        let list = json_records(
            r#"{"meta": {"count": 1}, "data": [{"courseName": "Réseaux", "teacher": {"name": "M. Martin"}, "tags": ["a", "b"]}]}"#,
            &["grades"],
        )
        .unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].get(&["course name"]), Some("Réseaux".into()));
        assert_eq!(list[0].get(&["teacher name"]), Some("M. Martin".into()));
        assert_eq!(list[0].get(&["tags"]), Some("a, b".into()));
        assert!(json_records(r#"{"a": 1}"#, &[]).is_err());
        assert!(json_records("<html>", &[]).is_err());

        let object = json_object(r#"{"student": {"firstName": "Marie"}}"#, &["student"]).unwrap();
        assert_eq!(object.get(&["first name"]), Some("Marie".into()));
    }

    #[test]
    fn collects_labelled_values() {
        let document = Html::parse_document(
            r#"<dl><dt>Prénom</dt><dd>Marie</dd><div><dt>Nom</dt><dd>Dupont</dd></div></dl>
               <table><tr><th>Campus</th><td>Bordeaux</td></tr></table>
               <label for="mail">Email</label><input id="mail" value="marie@ynov.com">
               <span data-field="programName">Bachelor Informatique</span>"#,
        );
        let record = labelled_values(&document);
        assert_eq!(record.get(&["prenom"]), Some("Marie".into()));
        assert_eq!(record.get(&["nom"]), Some("Dupont".into()));
        assert_eq!(record.get(&["campus"]), Some("Bordeaux".into()));
        assert_eq!(record.get(&["email"]), Some("marie@ynov.com".into()));
        assert_eq!(
            record.get(&["program name"]),
            Some("Bachelor Informatique".into())
        );
        assert!(has_empty_message(
            &Html::parse_document("<p>Aucune note publiée</p>"),
            &["aucune note"]
        ));
    }
}
