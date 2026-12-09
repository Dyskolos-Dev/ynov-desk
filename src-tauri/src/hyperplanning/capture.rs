//! Scripts exécutés dans la page Hyperplanning (webview `portal-hyperplanning`) et lecture de
//! leurs résultats.
//!
//! - [`CAPTURE_SCRIPT`] (script d'initialisation de la webview, avant les scripts de la page) :
//!   observe les données **déjà déchiffrées** par l'application Hyperplanning (`JSON.parse`,
//!   `Response.json`, réponses XHR en JSON) et garde une copie de celles qui portent des notes
//!   (`listeDevoirs`, `listeServices`, `moyGenerale`…) ou la période affichée
//!   (`periodeCourante`, message `PeriodeNotation`), au plus [`MAX_CAPTURES`]. Rien n'est
//!   envoyé ni modifié : la page fonctionne exactement comme avant. Les noms des fonctions
//!   appelées (« PageDernieresNotes »…) sont aussi notés, pour le journal quand aucune note
//!   n'est reconnue.
//! - [`PROBE_SCRIPT`] (toutes les secondes pendant une lecture) : renvoie l'hôte de la page, la
//!   présence d'un champ mot de passe et **retire** les copies faites ([`PageProbe`]).
//! - [`OPEN_NOTES_SCRIPT`] : ouvre « Dernières notes » dans la rubrique « Résultats » comme le
//!   ferait un clic de l'étudiant ; sans rubrique « Résultats », la page « Dernières notes » ou
//!   le menu « Notes ». Seuls des éléments dont le texte est exactement l'un de ces libellés sont
//!   cliqués : jamais un bouton de formulaire ni un lien vers un autre site.

use serde::Deserialize;

/// Nombre maximal de messages copiés en attente de lecture (les plus anciens sont oubliés).
pub const MAX_CAPTURES: usize = 6;
/// Taille maximale d'un message copié (caractères).
pub const MAX_CAPTURE_CHARS: usize = 4_000_000;

/// Script d'initialisation de la webview Hyperplanning. Ne fait rien sur les pages de
/// connexion (CAS YNOV, Microsoft) ni dans un cadre.
pub const CAPTURE_SCRIPT: &str = r#"(() => {
  'use strict';
  try {
    if (window.top !== window) return;
    const KEY = '__ynovDeskGrades';
    if (Object.prototype.hasOwnProperty.call(window, KEY)) return;
    const host = String(location.hostname || '').toLowerCase();
    const SIGN_IN = ['sso.ynov.com', 'login.microsoftonline.com', 'login.microsoft.com', 'login.live.com'];
    if (SIGN_IN.indexOf(host) !== -1) return;
    const MARKERS = ['listeDevoirs', 'listeNotes', 'listeServices', 'listeMatieres', 'moyGenerale', 'moyenneGenerale', 'periodeCourante'];
    const MAX_ITEMS = 6;
    const MAX_NAMES = 30;
    const MAX_LENGTH = 4000000;
    const MAX_NODES = 400;
    const MAX_DEPTH = 8;
    const store = { items: [], names: [] };
    Object.defineProperty(window, KEY, { value: store });
    const own = Object.prototype.hasOwnProperty;
    const stringify = JSON.stringify;
    const hasMarker = (root) => {
      const stack = [[root, 0]];
      let nodes = 0;
      while (stack.length) {
        const [node, depth] = stack.pop();
        if (++nodes > MAX_NODES) return false;
        if (!node || typeof node !== 'object' || Array.isArray(node)) continue;
        for (const key of MARKERS) if (own.call(node, key)) return true;
        if (depth >= MAX_DEPTH) continue;
        for (const key in node) {
          if (!own.call(node, key)) continue;
          const child = node[key];
          if (child && typeof child === 'object' && !Array.isArray(child)) stack.push([child, depth + 1]);
        }
      }
      return false;
    };
    const remember = (value) => {
      try {
        if (!value || typeof value !== 'object') return;
        const name = value.nom;
        if (typeof name === 'string' && name.length <= 80 && store.names.indexOf(name) === -1) {
          store.names.push(name);
          if (store.names.length > MAX_NAMES) store.names.shift();
        }
        if (!hasMarker(value)) return;
        const text = stringify(value);
        if (typeof text !== 'string' || text.length > MAX_LENGTH) return;
        store.items.push(text);
        if (store.items.length > MAX_ITEMS) store.items.shift();
      } catch (error) {
        // Jamais d'effet sur la page.
      }
    };
    const parse = JSON.parse;
    JSON.parse = function parse_(text, reviver) {
      const value = parse.apply(JSON, arguments);
      remember(value);
      return value;
    };
    if (typeof Response === 'function' && Response.prototype && typeof Response.prototype.json === 'function') {
      const json = Response.prototype.json;
      Response.prototype.json = function () {
        return json.apply(this, arguments).then((value) => {
          remember(value);
          return value;
        });
      };
    }
    if (typeof XMLHttpRequest === 'function') {
      const send = XMLHttpRequest.prototype.send;
      XMLHttpRequest.prototype.send = function () {
        try {
          this.addEventListener('load', function () {
            try {
              if (this.responseType === 'json') remember(this.response);
            } catch (error) {}
          });
        } catch (error) {}
        return send.apply(this, arguments);
      };
    }
  } catch (error) {
    // Jamais d'effet sur la page.
  }
})();"#;

/// Script de lecture : résultat [`PageProbe`] (objet JSON), `null` en cas d'erreur. Retire les
/// messages copiés par [`CAPTURE_SCRIPT`] (chacun n'est lu qu'une fois).
pub const PROBE_SCRIPT: &str = r#"(() => {
  try {
    const store = window.__ynovDeskGrades;
    let password = false;
    for (const input of document.querySelectorAll('input[type="password"]')) {
      const rect = input.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        password = true;
        break;
      }
    }
    const probe = {
      host: String(location.hostname || ''),
      ready: document.readyState === 'complete',
      hooked: !!store,
      passwordField: password,
      captures: [],
      functions: []
    };
    if (store) {
      probe.captures = store.items.splice(0, store.items.length);
      probe.functions = store.names.slice();
    }
    return probe;
  } catch (error) {
    return null;
  }
})()"#;

/// Script d'ouverture des notes : renvoie `"page"` (entrée « Dernières notes » cliquée : dans le
/// sous-menu de la rubrique « Résultats », ou, sans cette rubrique, un lien de la page), `"menu"`
/// (rubrique « Résultats », à défaut menu « Notes », ouverte, puis l'entrée des notes cliquée si
/// elle vient d'apparaître) ou `"none"` (rien trouvé).
///
/// Dans Hyperplanning, « Résultats » (`li[role=menuitem].item-menu_niveau0`) contient son
/// sous-menu (« Dernières notes », « Relevé de notes », « Bulletin »), présent et mesurable dans
/// la page même replié : cliquer « Résultats » ne fait que le déplier, c'est l'entrée
/// « Dernières notes » qu'il faut cliquer (`PeriodeNotation` puis `PageDernieresNotes`).
pub const OPEN_NOTES_SCRIPT: &str = r#"(() => {
  try {
    // La rubrique « Résultats » d'abord : c'est elle que l'étudiant consulte pour ses notes.
    const SECTIONS = ['resultats', 'mes resultats', 'results'];
    const PAGES = ['dernieres notes', 'mes notes', 'releve de notes', 'notes', 'last grades', 'my grades', 'grades'];
    const MENUS = ['notes', 'grades'];
    const norm = (text) => String(text || '')
      .normalize('NFD')
      .replace(/[̀-ͯ]/g, '')
      .replace(/[\s  ]+/g, ' ')
      .trim()
      .toLowerCase();
    const visible = (el) => {
      const rect = el.getBoundingClientRect();
      return rect.width > 0 && rect.height > 0;
    };
    const safe = (el) => {
      if (el.closest('form button[type="submit"], input, textarea, select, [contenteditable="true"]')) return false;
      const link = el.closest('a[href]');
      if (link) {
        const href = String(link.getAttribute('href') || '').trim().toLowerCase();
        if (href.startsWith('javascript:')) return false;
        try {
          if (new URL(href, location.href).origin !== location.origin) return false;
        } catch (error) {
          return false;
        }
      }
      return true;
    };
    // Élément dont le texte (ou l'aria-label) est l'un des libellés, le premier libellé l'emportant ;
    // dans `root` (la page par défaut), visible si `shown`.
    const find = (labels, root, shown) => {
      let best = null;
      let rank = labels.length;
      const scope = root || document.body;
      if (!scope) return null;
      for (const el of scope.querySelectorAll('*')) {
        const raw = el.textContent || '';
        if (raw.length > 60) continue;
        const aria = norm(el.getAttribute('aria-label'));
        let index = labels.indexOf(norm(raw));
        if (index === -1 && aria) index = labels.indexOf(aria);
        if (index === -1 || index > rank || (shown !== false && !visible(el)) || !safe(el)) continue;
        // Même libellé : l'élément le plus profond (le clic remonte vers ses parents).
        if (index < rank || (best && best.contains(el))) {
          best = el;
          rank = index;
        }
      }
      return best;
    };
    const click = (el) => {
      const rect = el.getBoundingClientRect();
      const init = {
        bubbles: true,
        cancelable: true,
        view: window,
        button: 0,
        clientX: rect.left + rect.width / 2,
        clientY: rect.top + rect.height / 2
      };
      const Pointer = typeof PointerEvent === 'function' ? PointerEvent : MouseEvent;
      el.dispatchEvent(new Pointer('pointerdown', init));
      el.dispatchEvent(new MouseEvent('mousedown', init));
      el.dispatchEvent(new Pointer('pointerup', init));
      el.dispatchEvent(new MouseEvent('mouseup', init));
      el.dispatchEvent(new MouseEvent('click', init));
    };
    // Ouvre la rubrique, puis l'entrée des notes si le clic vient de l'afficher (sous-menu) :
    // une entrée déjà visible avant (encart d'accueil…) n'est pas suivie.
    const openMenu = (menu) => {
      const shown = find(PAGES);
      click(menu);
      setTimeout(() => {
        try {
          const next = find(PAGES);
          if (next && next !== shown && !menu.contains(next)) click(next);
        } catch (error) {}
      }, 600);
      return 'menu';
    };
    const section = find(SECTIONS);
    if (section) {
      // Sous-menu de la rubrique (Hyperplanning) : l'entrée des notes est cliquée directement,
      // même repliée.
      const item = section.closest('[role="menuitem"], li') || section.parentElement;
      const entry = item ? find(PAGES, item, false) : null;
      if (entry && entry !== section && !entry.contains(section)) {
        click(entry);
        return 'page';
      }
      return openMenu(section);
    }
    const page = find(PAGES.filter((label) => !MENUS.includes(label)));
    if (page) {
      click(page);
      return 'page';
    }
    const menu = find(MENUS);
    return menu ? openMenu(menu) : 'none';
  } catch (error) {
    return 'none';
  }
})()"#;

/// Résultat de [`PROBE_SCRIPT`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PageProbe {
    /// `location.hostname`.
    pub host: String,
    /// `document.readyState === 'complete'`.
    pub ready: bool,
    /// [`CAPTURE_SCRIPT`] est en place dans la page.
    pub hooked: bool,
    /// Un champ mot de passe est affiché (page de connexion d'Hyperplanning).
    pub password_field: bool,
    /// Messages copiés depuis la lecture précédente (JSON), du plus ancien au plus récent.
    pub captures: Vec<String>,
    /// Fonctions Hyperplanning appelées depuis le chargement de la page.
    pub functions: Vec<String>,
}

impl PageProbe {
    /// Messages copiés lisibles (JSON valide, taille bornée), du plus ancien au plus récent.
    pub fn messages(&self) -> Vec<serde_json::Value> {
        self.captures
            .iter()
            .rev()
            .take(MAX_CAPTURES)
            .rev()
            .filter(|text| text.len() <= MAX_CAPTURE_CHARS * 4)
            .filter_map(|text| serde_json::from_str(text).ok())
            .collect()
    }
}

/// Lit la valeur renvoyée par `eval_with_callback` : l'objet JSON, ou une chaîne qui le
/// contient. `None` si le script a échoué (`null`) ou si la réponse est illisible.
pub fn parse_probe(raw: &str) -> Option<PageProbe> {
    if let Ok(probe) = serde_json::from_str::<Option<PageProbe>>(raw) {
        return probe;
    }
    let inner = serde_json::from_str::<String>(raw).ok()?;
    serde_json::from_str::<Option<PageProbe>>(&inner)
        .ok()
        .flatten()
}

/// Résultat de [`OPEN_NOTES_SCRIPT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenResult {
    Page,
    Menu,
    None,
}

/// Lit la valeur renvoyée par [`OPEN_NOTES_SCRIPT`] (`"page"`, éventuellement encodée deux
/// fois) ; toute autre valeur vaut [`OpenResult::None`].
pub fn parse_open_result(raw: &str) -> OpenResult {
    let mut value = raw.trim().to_owned();
    for _ in 0..2 {
        match serde_json::from_str::<String>(&value) {
            Ok(inner) => value = inner,
            Err(_) => break,
        }
    }
    match value.as_str() {
        "page" => OpenResult::Page,
        "menu" => OpenResult::Menu,
        _ => OpenResult::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_results_are_read_defensively() {
        let object = r#"{"host":"hp.exemple.fr","ready":true,"hooked":true,"passwordField":false,"captures":["{\"listeDevoirs\":[]}"],"functions":["DernieresNotes"]}"#;
        let expected = PageProbe {
            host: "hp.exemple.fr".into(),
            ready: true,
            hooked: true,
            password_field: false,
            captures: vec![r#"{"listeDevoirs":[]}"#.into()],
            functions: vec!["DernieresNotes".into()],
        };
        assert_eq!(parse_probe(object), Some(expected.clone()));
        // Résultat renvoyé sous forme de chaîne JSON.
        let wrapped = serde_json::to_string(object).unwrap();
        assert_eq!(parse_probe(&wrapped), Some(expected));
        assert_eq!(parse_probe("{}"), Some(PageProbe::default()));
        for garbage in [
            "null",
            "",
            "undefined",
            "42",
            "\"oups\"",
            r#"{"host":3}"#,
            "[1]",
        ] {
            assert_eq!(parse_probe(garbage), None, "{garbage:?}");
        }
    }

    #[test]
    fn captured_messages_skip_invalid_json() {
        let probe = PageProbe {
            captures: vec![
                r#"{"a":1}"#.into(),
                "pas du json".into(),
                r#"{"listeDevoirs":[]}"#.into(),
            ],
            ..PageProbe::default()
        };
        assert_eq!(
            probe.messages(),
            vec![
                serde_json::json!({"a": 1}),
                serde_json::json!({"listeDevoirs": []})
            ]
        );
        let many = PageProbe {
            captures: (0..MAX_CAPTURES + 3)
                .map(|index| format!("{index}"))
                .collect(),
            ..PageProbe::default()
        };
        let kept = many.messages();
        assert_eq!(kept.len(), MAX_CAPTURES);
        assert_eq!(kept.last(), Some(&serde_json::json!(MAX_CAPTURES + 2)));
    }

    #[test]
    fn open_results() {
        assert_eq!(parse_open_result(r#""page""#), OpenResult::Page);
        assert_eq!(parse_open_result(r#""\"menu\"""#), OpenResult::Menu);
        assert_eq!(parse_open_result(r#""none""#), OpenResult::None);
        assert_eq!(parse_open_result("null"), OpenResult::None);
        assert_eq!(parse_open_result(""), OpenResult::None);
    }

    #[test]
    fn capture_script_only_observes() {
        // Observe les données déjà déchiffrées par la page…
        for needed in [
            "JSON.parse",
            "Response.prototype.json",
            "XMLHttpRequest",
            "listeDevoirs",
        ] {
            assert!(CAPTURE_SCRIPT.contains(needed), "{needed}");
        }
        // … n'envoie rien, ne lit ni cookies ni formulaires, et rend la page telle quelle.
        for forbidden in [
            "fetch(",
            ".open(",
            "sendBeacon",
            "cookie",
            "localStorage",
            "password",
            "innerHTML",
            ".click(",
        ] {
            assert!(!CAPTURE_SCRIPT.contains(forbidden), "{forbidden}");
        }
        assert!(CAPTURE_SCRIPT.contains("return value;"));
        // Inactif sur les pages de connexion.
        for host in crate::portal::sso::SSO_HOSTS
            .iter()
            .chain(crate::portal::sso::MICROSOFT_LOGIN_HOSTS)
        {
            assert!(CAPTURE_SCRIPT.contains(&format!("'{host}'")), "{host}");
        }
    }

    #[test]
    fn probe_and_open_scripts_stay_read_only() {
        for script in [PROBE_SCRIPT, OPEN_NOTES_SCRIPT] {
            for forbidden in [
                "fetch(",
                "XMLHttpRequest",
                "sendBeacon",
                "cookie",
                "localStorage",
                ".value =",
            ] {
                assert!(!script.contains(forbidden), "{forbidden}");
            }
        }
        // Le champ mot de passe est seulement détecté, jamais lu.
        assert!(!PROBE_SCRIPT.contains(".value"));
        // Seuls des libellés de navigation sont cliqués, jamais un envoi de formulaire.
        assert!(OPEN_NOTES_SCRIPT.contains("dernieres notes"));
        // La rubrique « Résultats » est ouverte en premier.
        let sections = OPEN_NOTES_SCRIPT
            .find("const section = find(SECTIONS)")
            .unwrap();
        let pages = OPEN_NOTES_SCRIPT.find("const page = find(PAGES").unwrap();
        assert!(sections < pages);
        assert!(OPEN_NOTES_SCRIPT.contains("'resultats'"));
        assert!(OPEN_NOTES_SCRIPT.contains(r#"form button[type="submit"]"#));
        assert!(!OPEN_NOTES_SCRIPT.contains(".submit("));
        // Hyperplanning : l'entrée « Dernières notes » est cherchée dans l'élément de menu de la
        // rubrique (même repliée) et cliquée directement, avant tout dépliage de la rubrique.
        let entry = OPEN_NOTES_SCRIPT
            .find(r#"section.closest('[role="menuitem"], li')"#)
            .unwrap();
        let direct = OPEN_NOTES_SCRIPT.find("find(PAGES, item, false)").unwrap();
        let unfold = OPEN_NOTES_SCRIPT.find("return openMenu(section)").unwrap();
        assert!(sections < entry && entry < direct && direct < unfold);
    }

    #[test]
    fn the_displayed_period_is_captured_too() {
        assert!(CAPTURE_SCRIPT.contains("'periodeCourante'"));
    }
}
