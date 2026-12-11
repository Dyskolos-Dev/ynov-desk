//! Ynov Desktop : point d'entrée du backend Tauri.
//!
//! Ce fichier assemble l'application : plugins, état partagé (base SQLite, réglages),
//! icône de la zone de notification et enregistrement de **toutes** les commandes IPC.
//! Les fonctionnalités vivent dans leur dossier (`auth/`, `moodle/`, `portal/`,
//! `hyperplanning/`, `calendar/`, `updater/`) et n'ont pas besoin de modifier ce fichier : leurs tables
//! passent par `MIGRATIONS` et leur démarrage par `init` (voir chaque `mod.rs`).

pub mod auth;
pub mod calendar;
pub mod db;
pub mod error;
pub mod http;
pub mod hyperplanning;
pub mod models;
pub mod moodle;
pub mod portal;
pub mod secrets;
pub mod settings;
pub mod shortcut;
pub mod updater;

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime, Window, WindowEvent};
use tauri_plugin_window_state::StateFlags;

use crate::db::Db;
use crate::settings::SettingsState;

/// Libellé de la fenêtre principale (voir `tauri.conf.json`).
pub const MAIN_WINDOW: &str = "main";
/// Argument passé par le démarrage automatique : l'application démarre réduite dans la
/// zone de notification.
pub const MINIMIZED_ARG: &str = "--minimized";

/// Icône de la zone de notification et de la barre de titre : la variante petite taille du
/// logo (« Y » agrandi, traits épaissis, sans ombre floue), nette en 16 et 32 px.
/// `default_window_icon()` est l'entrée la plus grande de `icon.ico` (le logo complet avec son
/// ombre, flou une fois réduit). Décodée à la compilation : ne peut pas échouer au lancement.
const SMALL_ICON: Image<'static> = tauri::include_image!("./icons/32x32.png");

/// Identifiant de l'icône de la zone de notification (son infobulle donne aussi le nombre de
/// messages non lus, voir `portal::unread`).
pub(crate) const TRAY_ID: &str = "main";
const MENU_OPEN: &str = "open";
const MENU_QUIT: &str = "quit";

/// Affiche, restaure et met au premier plan la fenêtre principale, avec les sites intégrés
/// qu'elle montrait et la pastille des messages non lus sur son icône de la barre des tâches.
///
/// `get_window` et non `get_webview_window` : dès qu'un site intégré est affiché, la fenêtre
/// a plusieurs webviews et `get_webview_window` renvoie `None`.
pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_window(MAIN_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    portal::resume(app);
    // Windows oublie la pastille quand la fenêtre quitte la barre des tâches.
    portal::unread::restore_taskbar_badge(app);
}

/// Masque la fenêtre dans la zone de notification, sites intégrés compris (voir [`portal::suspend`]).
/// Utilisé par la fermeture de la fenêtre (`close_to_tray`) et par le raccourci global.
pub fn hide_to_tray<R: Runtime>(window: &Window<R>) {
    let _ = window.hide();
    portal::suspend(window.app_handle());
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();

    let db = Db::open(&handle.path().app_data_dir()?.join(db::DB_FILE_NAME))?;
    for (namespace, migrations) in [
        (auth::NAMESPACE, auth::MIGRATIONS),
        (moodle::NAMESPACE, moodle::MIGRATIONS),
        (calendar::NAMESPACE, calendar::MIGRATIONS),
    ] {
        db.migrate(namespace, migrations)?;
    }
    let settings = SettingsState::load(&db)?;
    app.manage(db);
    app.manage(settings);

    auth::init(&handle)?;
    moodle::init(&handle)?;
    portal::init(&handle)?;
    hyperplanning::init(&handle)?;
    calendar::init(&handle)?;
    updater::init(&handle)?;

    // Démarrage automatique recréé sous le nouveau nom après « Ynov Desk » → « Ynov Desktop ».
    settings::restore_autostart(&handle);

    build_tray(&handle)?;
    // Petite icône de la barre de titre (la barre des tâches garde celle de l'exécutable).
    if let Some(window) = handle.get_window(MAIN_WINDOW) {
        if let Err(err) = window.set_icon(SMALL_ICON) {
            log::warn!("icône de la fenêtre non appliquée : {err}");
        }
    }
    // Un raccourci refusé par Windows est journalisé et signalé dans Paramètres, jamais fatal.
    shortcut::init(&handle);

    // La fenêtre est créée masquée (`visible: false`) pour ne pas apparaître au démarrage
    // automatique ; on l'affiche dans tous les autres cas.
    if !std::env::args().any(|arg| arg == MINIMIZED_ARG) {
        show_main_window(&handle);
    }
    log::info!("Ynov Desktop {} démarré", handle.package_info().version);
    Ok(())
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, MENU_OPEN, "Ouvrir", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quitter", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(SMALL_ICON)
        .tooltip(&app.package_info().name)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_OPEN => show_main_window(app),
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn on_window_event(window: &Window, event: &WindowEvent) {
    // Fenêtre réaffichée ou recréée dans la barre des tâches (le bouton de la barre des tâches
    // peut naître après `show`) : la pastille des messages non lus est réappliquée.
    if let WindowEvent::Focused(true) = event {
        if window.label() == MAIN_WINDOW {
            portal::unread::restore_taskbar_badge(window.app_handle());
        }
        return;
    }
    if let WindowEvent::CloseRequested { api, .. } = event {
        if window.label() != MAIN_WINDOW {
            return;
        }
        let close_to_tray = window
            .try_state::<SettingsState>()
            .is_some_and(|settings| settings.get().close_to_tray);
        if close_to_tray {
            api.prevent_close();
            hide_to_tray(window);
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    http::install_crypto_provider();

    let log_level = if cfg!(debug_assertions) {
        log::LevelFilter::Debug
    } else {
        log::LevelFilter::Info
    };

    tauri::Builder::default()
        // Doit rester le premier plugin : une seconde instance réveille la première puis se ferme.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .level_for("ynov_desk_lib", log_level)
                .build(),
        )
        .plugin(
            // La visibilité n'est pas restaurée : c'est `setup` qui décide d'afficher la fenêtre.
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(StateFlags::all() & !StateFlags::VISIBLE)
                .build(),
        )
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg(MINIMIZED_ARG)
                .build(),
        )
        // Sans gestionnaire global : chaque raccourci est enregistré avec le sien (`shortcut.rs`).
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(setup)
        .on_window_event(on_window_event)
        .invoke_handler(tauri::generate_handler![
            // Authentification
            auth::commands::moodle_login,
            auth::commands::moodle_logout,
            auth::commands::auth_status,
            // Moodle
            moodle::commands::list_courses,
            moodle::commands::get_course_contents,
            moodle::commands::download_file,
            moodle::commands::sync_course_files,
            moodle::commands::list_assignments,
            moodle::commands::list_notifications,
            moodle::commands::list_grades,
            // Sites intégrés (extranet, Hyperplanning, Messagerie, Teams, OneDrive, sites ajoutés)
            portal::commands::portal_show,
            portal::commands::portal_set_bounds,
            portal::commands::portal_hide,
            portal::commands::portal_hide_all,
            portal::commands::portal_reload,
            portal::commands::portal_navigate_home,
            portal::commands::portal_open_external,
            portal::commands::portal_unread_counts,
            portal::commands::ynov_sso_status,
            portal::commands::ynov_sso_save,
            portal::commands::ynov_sso_clear,
            // Notes Hyperplanning
            hyperplanning::commands::hyperplanning_grades,
            // Calendrier
            calendar::commands::list_events,
            calendar::commands::add_ical_subscription,
            calendar::commands::remove_ical_subscription,
            calendar::commands::list_ical_subscriptions,
            calendar::commands::refresh_calendars,
            // Mises à jour
            updater::commands::check_update,
            updater::commands::install_update,
            // Réglages
            settings::get_settings,
            settings::save_settings,
            shortcut::get_shortcut_status,
        ])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer Ynov Desktop");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_and_title_bar_use_the_small_tile_icon() {
        assert_eq!((SMALL_ICON.width(), SMALL_ICON.height()), (32, 32));
        assert_eq!(SMALL_ICON.rgba().len(), 32 * 32 * 4);
    }
}
