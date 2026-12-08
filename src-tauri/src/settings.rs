//! Réglages de l'application : lecture, validation, persistance et commandes.
//!
//! Les réglages sont stockés en JSON dans la table `kv` (clé [`SETTINGS_KEY`]) et gardés en
//! mémoire dans [`SettingsState`] (`app.state::<SettingsState>().get()` depuis n'importe quel
//! module). Chaque enregistrement émet l'événement [`SETTINGS_CHANGED_EVENT`] avec les
//! nouveaux réglages.

use std::path::Path;
use std::sync::RwLock;

use tauri::{AppHandle, Emitter, State};
use tauri_plugin_autostart::ManagerExt;
use url::Url;

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::{Settings, HOME_ROUTE, MAIN_NAV_ROUTES, SETTINGS_ROUTE};
use crate::shortcut;

/// Clé des réglages dans la table `kv`.
pub const SETTINGS_KEY: &str = "settings";
/// Événement émis après chaque enregistrement, avec les réglages en charge utile.
pub const SETTINGS_CHANGED_EVENT: &str = "settings-changed";
/// Bornes de l'intervalle de synchronisation, en minutes.
pub const SYNC_INTERVAL_RANGE: std::ops::RangeInclusive<u32> = 5..=1440;

/// Réglages courants, partagés dans l'état Tauri.
pub struct SettingsState {
    inner: RwLock<Settings>,
}

impl SettingsState {
    /// Charge les réglages enregistrés, ou les valeurs par défaut.
    pub fn load(db: &Db) -> AppResult<Self> {
        let settings = db.kv_get::<Settings>(SETTINGS_KEY)?.unwrap_or_default();
        Ok(Self {
            inner: RwLock::new(settings),
        })
    }

    /// Copie des réglages courants.
    pub fn get(&self) -> Settings {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn replace(&self, settings: Settings) {
        *self
            .inner
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = settings;
    }
}

/// Valide et normalise des réglages reçus du frontend.
pub fn normalize(mut settings: Settings) -> AppResult<Settings> {
    settings.moodle_base_url = normalize_base_url(&settings.moodle_base_url, "Moodle")?;
    settings.extranet_base_url = normalize_base_url(&settings.extranet_base_url, "l'extranet")?;
    settings.hyperplanning_url = normalize_page_url(settings.hyperplanning_url.as_deref())?;

    if !SYNC_INTERVAL_RANGE.contains(&settings.sync_interval_minutes) {
        return Err(AppError::InvalidInput(format!(
            "L'intervalle de synchronisation doit être compris entre {} et {} minutes.",
            SYNC_INTERVAL_RANGE.start(),
            SYNC_INTERVAL_RANGE.end()
        )));
    }

    settings.download_dir = match settings.download_dir.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(dir) if Path::new(dir).is_absolute() => Some(dir.to_owned()),
        Some(_) => {
            return Err(AppError::InvalidInput(
                "Le dossier de téléchargement doit être un chemin absolu.".into(),
            ))
        }
    };

    normalize_sidebar(&mut settings)?;
    settings.global_shortcut = normalize_shortcut(settings.global_shortcut.as_deref())?;

    Ok(settings)
}

/// Raccourci global : `None` ou vide → désactivé, sinon une combinaison (au moins un
/// modificateur Ctrl, Alt, Maj ou Super, plus une touche) que le plugin sait lire.
fn normalize_shortcut(raw: Option<&str>) -> AppResult<Option<String>> {
    let raw = match raw.map(str::trim) {
        None | Some("") => return Ok(None),
        Some(raw) => raw,
    };
    shortcut::parse(raw).map_err(|reason| {
        AppError::InvalidInput(format!(
            "Le raccourci « {raw} » n'est pas valide : {reason}. Exemple : Ctrl+Alt+Y."
        ))
    })?;
    Ok(Some(raw.to_owned()))
}

/// Barre latérale : ordre complet et sans doublon des rubriques principales (routes inconnues
/// retirées, rubriques manquantes ajoutées à la fin dans l'ordre par défaut), rubriques
/// masquées valides (Paramètres ne peut pas l'être, au moins une rubrique reste visible) et page
/// de démarrage visible, sinon l'accueil.
fn normalize_sidebar(settings: &mut Settings) -> AppResult<()> {
    let mut order: Vec<String> = Vec::with_capacity(MAIN_NAV_ROUTES.len());
    let known = settings
        .sidebar_order
        .iter()
        .map(|route| route.trim())
        .chain(MAIN_NAV_ROUTES);
    for route in known {
        if MAIN_NAV_ROUTES.contains(&route) && !order.iter().any(|seen| seen == route) {
            order.push(route.to_owned());
        }
    }

    let hidden: Vec<String> = order
        .iter()
        .filter(|route| {
            settings
                .hidden_nav_items
                .iter()
                .any(|hidden| hidden.trim() == route.as_str())
        })
        .cloned()
        .collect();
    if hidden.len() == order.len() {
        return Err(AppError::InvalidInput(
            "Au moins une rubrique doit rester visible dans la barre latérale.".into(),
        ));
    }

    let start = settings.start_page.trim();
    let start_visible = start == SETTINGS_ROUTE
        || (order.iter().any(|route| route == start) && !hidden.iter().any(|route| route == start));
    settings.start_page = if start_visible { start } else { HOME_ROUTE }.to_owned();

    settings.sidebar_order = order;
    settings.hidden_nav_items = hidden;
    Ok(())
}

/// Vérifie qu'une URL de base est une adresse web valide et la renvoie sans `/` final.
/// HTTPS est obligatoire, sauf pour `localhost` (tests).
fn normalize_base_url(raw: &str, label: &str) -> AppResult<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(AppError::InvalidInput(format!(
            "L'adresse de {label} est obligatoire."
        )));
    }
    let invalid = || {
        AppError::InvalidInput(format!(
            "L'adresse de {label} n'est pas valide (exemple : https://exemple.fr)."
        ))
    };
    let url = Url::parse(raw).map_err(|_| invalid())?;
    let host = url.host_str().ok_or_else(invalid)?;
    let is_local = matches!(host, "localhost" | "127.0.0.1" | "[::1]");
    match url.scheme() {
        "https" => {}
        "http" if is_local => {}
        _ => {
            return Err(AppError::InvalidInput(format!(
                "L'adresse de {label} doit commencer par https://."
            )))
        }
    }
    if url.query().is_some() || url.fragment().is_some() || !url.username().is_empty() {
        return Err(invalid());
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

/// Adresse de la page Hyperplanning : vide → `None`, sinon une adresse `http(s)://` avec un
/// hôte. Les paramètres (`?identifiant=…`) sont gardés : Hyperplanning en a souvent besoin.
fn normalize_page_url(raw: Option<&str>) -> AppResult<Option<String>> {
    let raw = match raw.map(str::trim) {
        None | Some("") => return Ok(None),
        Some(raw) => raw,
    };
    let invalid = || {
        AppError::InvalidInput(
            "L'adresse de la page Hyperplanning n'est pas valide : copiez-la depuis la barre d'adresse de votre navigateur (elle commence par https://).".into(),
        )
    };
    let url = Url::parse(raw).map_err(|_| invalid())?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none_or(str::is_empty) {
        return Err(invalid());
    }
    Ok(Some(url.into()))
}

fn apply_autostart(app: &AppHandle, enabled: bool) -> AppResult<()> {
    let autolaunch = app.autolaunch();
    let current = autolaunch
        .is_enabled()
        .map_err(|err| AppError::Internal(format!("démarrage automatique : {err}")))?;
    if current == enabled {
        return Ok(());
    }
    let result = if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    result.map_err(|err| AppError::Internal(format!("démarrage automatique : {err}")))
}

/// Réglages courants. `launchAtStartup` reflète l'état réel du démarrage automatique de Windows.
#[tauri::command]
pub fn get_settings(app: AppHandle, state: State<'_, SettingsState>) -> AppResult<Settings> {
    let mut settings = state.get();
    match app.autolaunch().is_enabled() {
        Ok(enabled) => settings.launch_at_startup = enabled,
        Err(err) => log::warn!("lecture du démarrage automatique impossible : {err}"),
    }
    Ok(settings)
}

/// Valide, applique (démarrage automatique) et enregistre les réglages. Renvoie les réglages
/// normalisés tels qu'enregistrés.
#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    db: State<'_, Db>,
    state: State<'_, SettingsState>,
    settings: Settings,
) -> AppResult<Settings> {
    let settings = normalize(settings)?;
    apply_autostart(&app, settings.launch_at_startup)?;
    db.kv_set(SETTINGS_KEY, &settings)?;
    let previous = state.get().global_shortcut;
    state.replace(settings.clone());
    // Un raccourci refusé par Windows n'empêche pas l'enregistrement : son motif est dans
    // `get_shortcut_status`.
    shortcut::sync(
        &app,
        previous.as_deref(),
        settings.global_shortcut.as_deref(),
    );
    if let Err(err) = app.emit(SETTINGS_CHANGED_EVENT, &settings) {
        log::warn!("émission de {SETTINGS_CHANGED_EVENT} impossible : {err}");
    }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Accent, Density, TextSize, Theme};

    #[test]
    fn defaults_are_valid_and_already_normalized() {
        let defaults = Settings::default();
        assert_eq!(normalize(defaults.clone()).unwrap(), defaults);
        assert_eq!(defaults.moodle_base_url, "https://moodle.learn.ynov.com");
        assert_eq!(defaults.extranet_base_url, "https://extranet.ynov.com");
    }

    #[test]
    fn base_urls_are_trimmed_and_lose_their_trailing_slash() {
        let settings = normalize(Settings {
            moodle_base_url: "  https://moodle.example.com/moodle/  ".into(),
            extranet_base_url: "https://extranet.ynov.com/".into(),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(
            settings.moodle_base_url,
            "https://moodle.example.com/moodle"
        );
        assert_eq!(settings.extranet_base_url, "https://extranet.ynov.com");
    }

    #[test]
    fn rejects_invalid_or_insecure_urls() {
        for url in [
            "",
            "moodle.learn.ynov.com",
            "ftp://moodle.learn.ynov.com",
            "http://moodle.learn.ynov.com",
            "https://moodle.learn.ynov.com/?a=b",
            "https://user@moodle.learn.ynov.com",
        ] {
            let result = normalize(Settings {
                moodle_base_url: url.into(),
                ..Settings::default()
            });
            assert_eq!(
                result.unwrap_err().kind(),
                "invalidInput",
                "URL acceptée à tort : {url:?}"
            );
        }
        let local = normalize(Settings {
            moodle_base_url: "http://localhost:8080/".into(),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(local.moodle_base_url, "http://localhost:8080");
    }

    #[test]
    fn hyperplanning_url_is_optional_and_must_be_a_web_address() {
        let normalize_hp = |url: Option<&str>| {
            normalize(Settings {
                hyperplanning_url: url.map(str::to_owned),
                ..Settings::default()
            })
            .map(|settings| settings.hyperplanning_url)
        };
        assert_eq!(normalize_hp(None).unwrap(), None);
        assert_eq!(normalize_hp(Some("   ")).unwrap(), None);
        assert_eq!(
            normalize_hp(Some(
                "  https://ynov.index-education.net/hp/etudiant?identifiant=ABC  "
            ))
            .unwrap()
            .as_deref(),
            Some("https://ynov.index-education.net/hp/etudiant?identifiant=ABC")
        );
        assert_eq!(
            normalize_hp(Some("http://hp.exemple.fr"))
                .unwrap()
                .as_deref(),
            Some("http://hp.exemple.fr/")
        );
        for url in [
            "hp.exemple.fr",
            "ftp://hp.exemple.fr",
            "javascript:alert(1)",
            "file:///C:/notes.html",
        ] {
            assert_eq!(
                normalize_hp(Some(url)).unwrap_err().kind(),
                "invalidInput",
                "URL acceptée à tort : {url:?}"
            );
        }
    }

    #[test]
    fn validates_sync_interval_and_download_dir() {
        let too_short = normalize(Settings {
            sync_interval_minutes: 1,
            ..Settings::default()
        });
        assert!(too_short.is_err());

        let blank_dir = normalize(Settings {
            download_dir: Some("   ".into()),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(blank_dir.download_dir, None);

        let relative_dir = normalize(Settings {
            download_dir: Some("cours".into()),
            ..Settings::default()
        });
        assert!(relative_dir.is_err());
    }

    fn routes(list: &[&str]) -> Vec<String> {
        list.iter().map(|&route| route.to_owned()).collect()
    }

    #[test]
    fn default_sidebar_shows_every_item_in_order_and_starts_on_home() {
        let defaults = Settings::default();
        assert_eq!(defaults.sidebar_order, routes(&MAIN_NAV_ROUTES));
        assert!(defaults.hidden_nav_items.is_empty());
        assert_eq!(defaults.start_page, HOME_ROUTE);
        assert_eq!(defaults.accent, Accent::Violet);
        assert_eq!(defaults.text_size, TextSize::Normal);
        assert_eq!(defaults.density, Density::Comfortable);
    }

    #[test]
    fn sidebar_order_drops_unknown_and_duplicate_routes_and_appends_missing_ones() {
        let settings = normalize(Settings {
            sidebar_order: routes(&[
                "/calendar",
                "/inconnu",
                " /courses ",
                "/calendar",
                "/settings",
                "/",
            ]),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(
            settings.sidebar_order,
            routes(&[
                "/calendar",
                "/courses",
                "/",
                "/assignments",
                "/grades",
                "/extranet"
            ])
        );

        let empty = normalize(Settings {
            sidebar_order: Vec::new(),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(empty.sidebar_order, routes(&MAIN_NAV_ROUTES));
    }

    #[test]
    fn hidden_items_are_valid_main_routes_and_one_stays_visible() {
        let settings = normalize(Settings {
            sidebar_order: routes(&["/extranet", "/grades"]),
            hidden_nav_items: routes(&["/grades", "/settings", "/inconnu", "/extranet", "/grades"]),
            ..Settings::default()
        })
        .unwrap();
        // Paramètres ne peut pas être masqué ; ordre de la barre, sans doublon.
        assert_eq!(settings.hidden_nav_items, routes(&["/extranet", "/grades"]));

        let all_hidden = normalize(Settings {
            hidden_nav_items: routes(&MAIN_NAV_ROUTES),
            ..Settings::default()
        });
        assert_eq!(all_hidden.unwrap_err().kind(), "invalidInput");

        let one_left = normalize(Settings {
            hidden_nav_items: routes(&MAIN_NAV_ROUTES[1..]),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(one_left.hidden_nav_items.len(), MAIN_NAV_ROUTES.len() - 1);
    }

    #[test]
    fn start_page_falls_back_to_home_when_hidden_or_unknown() {
        let start = |page: &str, hidden: &[&str]| {
            normalize(Settings {
                start_page: page.into(),
                hidden_nav_items: routes(hidden),
                ..Settings::default()
            })
            .unwrap()
            .start_page
        };
        assert_eq!(start("/calendar", &[]), "/calendar");
        assert_eq!(start(" /grades ", &[]), "/grades");
        assert_eq!(start("/settings", &["/courses"]), "/settings");
        assert_eq!(start("/calendar", &["/calendar"]), "/");
        assert_eq!(start("/inconnu", &[]), "/");
        assert_eq!(start("", &[]), "/");
        assert_eq!(start("https://exemple.fr", &[]), "/");
        // Accueil masqué : il reste la page de repli.
        assert_eq!(start("/", &["/"]), "/");
    }

    #[test]
    fn global_shortcut_defaults_to_ctrl_alt_y_and_stays_normalized() {
        let defaults = Settings::default();
        assert_eq!(defaults.global_shortcut.as_deref(), Some("Ctrl+Alt+Y"));
        let settings = normalize(Settings {
            global_shortcut: Some("  Ctrl+Shift+K ".into()),
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(settings.global_shortcut.as_deref(), Some("Ctrl+Shift+K"));
    }

    #[test]
    fn global_shortcut_null_or_blank_means_off() {
        for value in [None, Some(""), Some("   ")] {
            let settings = normalize(Settings {
                global_shortcut: value.map(str::to_owned),
                ..Settings::default()
            })
            .unwrap();
            assert_eq!(settings.global_shortcut, None, "{value:?}");
        }
    }

    #[test]
    fn global_shortcut_needs_a_modifier_and_a_key_the_plugin_accepts() {
        for value in [
            "Y",
            "F5",
            "Ctrl",
            "Ctrl+Alt",
            "Ctrl+",
            "Ctrl+Y+Z",
            "Ctrl+Alt+Inconnue",
            "n'importe quoi",
        ] {
            let result = normalize(Settings {
                global_shortcut: Some(value.into()),
                ..Settings::default()
            });
            assert_eq!(
                result.unwrap_err().kind(),
                "invalidInput",
                "raccourci accepté à tort : {value:?}"
            );
        }
        for value in ["Ctrl+Alt+Y", "Alt+Space", "Super+Shift+F12", "Ctrl+Comma"] {
            let result = normalize(Settings {
                global_shortcut: Some(value.into()),
                ..Settings::default()
            });
            assert!(result.is_ok(), "raccourci refusé à tort : {value:?}");
        }
    }

    #[test]
    fn state_loads_saved_settings() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(SettingsState::load(&db).unwrap().get(), Settings::default());

        let saved = Settings {
            theme: Theme::Dark,
            ..Settings::default()
        };
        db.kv_set(SETTINGS_KEY, &saved).unwrap();
        let state = SettingsState::load(&db).unwrap();
        assert_eq!(state.get(), saved);

        state.replace(Settings::default());
        assert_eq!(state.get().theme, Theme::System);
    }
}
