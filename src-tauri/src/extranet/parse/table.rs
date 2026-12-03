//! Lecture générique des tableaux HTML par **nom de colonne**.
//!
//! Plutôt que de dépendre de classes CSS ou de positions de colonnes (fragiles), les pages
//! de l'extranet sont lues en cherchant le tableau dont les en-têtes contiennent les
//! colonnes attendues (« Matière », « Note »…), quelle que soit leur position.

use scraper::{ElementRef, Html, Selector};

use super::text::{element_text, non_empty, normalize_label};

/// Ligne d'un tableau.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub cells: Vec<String>,
    /// Dernière ligne de regroupement rencontrée (une seule cellule, ex. « Semestre 1 »).
    pub group: Option<String>,
}

/// Tableau HTML lu, en-têtes normalisés (voir [`normalize_label`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// Légende (`<caption>`) ou dernier titre (`h1`…`h5`) qui précède le tableau.
    pub context: Option<String>,
    pub headers: Vec<String>,
    pub rows: Vec<Row>,
}

impl Table {
    /// Index de la première colonne dont l'en-tête vaut l'un des `aliases` ou commence par
    /// l'un d'eux suivi d'un espace (`note 20` pour `note`). Les correspondances exactes
    /// passent avant les préfixes.
    pub fn column(&self, aliases: &[&str]) -> Option<usize> {
        aliases
            .iter()
            .find_map(|alias| self.headers.iter().position(|header| header == alias))
            .or_else(|| {
                aliases.iter().find_map(|alias| {
                    self.headers
                        .iter()
                        .position(|header| header.starts_with(&format!("{alias} ")))
                })
            })
    }

    /// `true` si chacun des groupes d'alias correspond à une colonne.
    pub fn has_columns(&self, required: &[&[&str]]) -> bool {
        required
            .iter()
            .all(|aliases| self.column(aliases).is_some())
    }
}

/// Valeur non vide de la cellule `column` de `row`.
pub fn cell(row: &Row, column: Option<usize>) -> Option<String> {
    column
        .and_then(|index| row.cells.get(index))
        .and_then(|value| non_empty(value))
}

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("sélecteur CSS invalide dans le code")
}

/// Tous les tableaux du document, dans l'ordre.
pub fn tables(document: &Html) -> Vec<Table> {
    let walk = selector("h1, h2, h3, h4, h5, table");
    let caption = selector("caption");
    let mut last_heading: Option<String> = None;
    let mut out = Vec::new();
    for element in document.select(&walk) {
        if element.value().name() != "table" {
            last_heading = non_empty(&element_text(element));
            continue;
        }
        let context = element
            .select(&caption)
            .next()
            .and_then(|caption| non_empty(&element_text(caption)))
            .or_else(|| last_heading.clone());
        if let Some(table) = read_table(element, context) {
            out.push(table);
        }
    }
    out
}

/// Premier tableau qui possède toutes les colonnes `required`.
pub fn find_table(document: &Html, required: &[&[&str]]) -> Option<Table> {
    tables(document)
        .into_iter()
        .find(|table| table.has_columns(required))
}

/// Lignes du tableau (sans celles des tableaux imbriqués).
fn table_rows(table: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    let mut rows = Vec::new();
    for child in table.child_elements() {
        match child.value().name() {
            "tr" => rows.push(child),
            "thead" | "tbody" | "tfoot" => rows.extend(
                child
                    .child_elements()
                    .filter(|row| row.value().name() == "tr"),
            ),
            _ => {}
        }
    }
    rows
}

fn row_cells(row: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    row.child_elements()
        .filter(|cell| matches!(cell.value().name(), "td" | "th"))
        .collect()
}

fn read_table(table: ElementRef<'_>, context: Option<String>) -> Option<Table> {
    let rows = table_rows(table);
    // En-têtes : première ligne qui contient des <th>, sinon la première ligne.
    let header_index = rows
        .iter()
        .position(|row| row_cells(*row).iter().any(|c| c.value().name() == "th"))
        .unwrap_or(0);
    let header_row = rows.get(header_index)?;
    let headers: Vec<String> = row_cells(*header_row)
        .into_iter()
        .map(|cell| normalize_label(&element_text(cell)))
        .collect();
    if headers.iter().all(String::is_empty) {
        return None;
    }

    let mut group = None;
    let mut body = Vec::new();
    for row in rows.into_iter().skip(header_index + 1) {
        let cells: Vec<String> = row_cells(row).into_iter().map(element_text).collect();
        if cells.iter().all(|cell| non_empty(cell).is_none()) {
            continue;
        }
        if cells.len() == 1 && headers.len() > 1 {
            group = non_empty(&cells[0]);
            continue;
        }
        body.push(Row {
            cells,
            group: group.clone(),
        });
    }
    Some(Table {
        context,
        headers,
        rows: body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HTML: &str = r#"
        <h2>Mes notes</h2>
        <table>
          <thead><tr><th>Matière</th><th>Note /20</th><th>Coef.</th></tr></thead>
          <tbody>
            <tr><td colspan="3">Semestre 1</td></tr>
            <tr><td>Algorithmique</td><td>14,5</td><td>2</td></tr>
            <tr><td></td><td></td><td></td></tr>
            <tr><td colspan="3">Semestre 2</td></tr>
            <tr><td>Réseaux <table><tr><td>imbriqué</td></tr></table></td><td>12</td><td>1</td></tr>
          </tbody>
        </table>
        <table><caption>Légende</caption><tr><td>A</td><td>B</td></tr><tr><td>1</td><td>2</td></tr></table>
    "#;

    #[test]
    fn reads_tables_by_header_name() {
        let document = Html::parse_document(HTML);
        let all = tables(&document);
        assert_eq!(all.len(), 3);

        let grades = &all[0];
        assert_eq!(grades.context.as_deref(), Some("Mes notes"));
        assert_eq!(grades.headers, ["matiere", "note 20", "coef"]);
        assert_eq!(grades.column(&["note"]), Some(1));
        assert_eq!(grades.column(&["coefficient", "coef"]), Some(2));
        assert_eq!(grades.column(&["absent"]), None);
        assert_eq!(grades.rows.len(), 2);
        assert_eq!(grades.rows[0].group.as_deref(), Some("Semestre 1"));
        assert_eq!(
            cell(&grades.rows[0], grades.column(&["matiere"])).as_deref(),
            Some("Algorithmique")
        );
        assert_eq!(grades.rows[1].group.as_deref(), Some("Semestre 2"));
        // Les lignes du tableau imbriqué ne sont pas mélangées à celles du tableau parent.
        assert_eq!(grades.rows[1].cells[1], "12");

        assert_eq!(all[2].context.as_deref(), Some("Légende"));
        assert_eq!(all[2].headers, ["a", "b"]);

        assert!(find_table(&document, &[&["matiere"], &["note"]]).is_some());
        assert!(find_table(&document, &[&["matiere"], &["salle"]]).is_none());
    }
}
