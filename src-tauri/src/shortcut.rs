//! Raccourci clavier global : affiche ou masque Ynov Desktop depuis n'importe quelle application.
//!
//! Le raccourci (`Settings::global_shortcut`, `Ctrl+Alt+Y` par défaut, `null` = désactivé) est
//! enregistré auprès de Windows au démarrage ([`init`]) puis à chaque enregistrement des
//! réglages ([`sync`]), sans redémarrage. Un enregistrement refusé (raccourci déjà pris par une
//! autre application, par exemple) n'est jamais fatal : il est journalisé et son motif est
//! conservé dans [`ShortcutState`] pour que Paramètres l'affiche (commande
//! [`get_shortcut_status`]).
//!
//! Le raccourci n'agit qu'à l'appui de la touche, pas au relâchement.

use std::str::FromStr;
use std::sync::Mutex;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState as KeyState};

use crate::models::ShortcutStatus;
use crate::settings::SettingsState;
use crate::{hide_to_tray, show_main_window, MAIN_WINDOW};

/// État courant de l'enregistrement du raccourci, partagé dans l'état Tauri.
#[derive(Default)]
pub struct ShortcutState {
    status: Mutex<ShortcutStatus>,
}

impl ShortcutState {
    fn get(&self) -> ShortcutStatus {
        self.status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn set(&self, status: ShortcutStatus) {
        *self
            .status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = status;
    }
}

/// Lit un raccourci (`Ctrl+Alt+Y`) avec l'analyseur du plugin, et exige au moins un modificateur
/// (Ctrl, Alt, Maj ou Super) : une touche seule bloquerait la frappe dans toutes les applications.
pub fn parse(raw: &str) -> Result<Shortcut, String> {
    let shortcut = Shortcut::from_str(raw.trim()).map_err(|err| err.to_string())?;
    if shortcut.mods.is_empty() {
        return Err("il faut au moins un modificateur (Ctrl, Alt, Maj ou Win)".into());
    }
    Ok(shortcut)
}

/// Ce que fait le raccourci selon l'état de la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Toggle {
    Show,
    Hide,
}

/// Fenêtre visible, non réduite et au premier plan → on la masque ; dans tous les autres cas
/// (masquée, réduite, ou visible derrière une autre application) → on l'affiche.
fn next_toggle(visible: bool, minimized: bool, focused: bool) -> Toggle {
    if visible && !minimized && focused {
        Toggle::Hide
    } else {
        Toggle::Show
    }
}

fn toggle_main_window(app: &AppHandle) {
    let Some(window) = app.get_window(MAIN_WINDOW) else {
        return;
    };
    let flag = |value: tauri::Result<bool>| value.unwrap_or(false);
    match next_toggle(
        flag(window.is_visible()),
        flag(window.is_minimized()),
        flag(window.is_focused()),
    ) {
        Toggle::Hide => hide_to_tray(&window),
        Toggle::Show => show_main_window(app),
    }
}

/// Message affichable pour un enregistrement refusé.
fn registration_error(shortcut: &str, err: &tauri_plugin_global_shortcut::Error) -> String {
    format!(
        "Le raccourci {shortcut} n'a pas pu être enregistré : il est probablement déjà utilisé par une autre application ou par Windows. Choisissez une autre combinaison. ({err})"
    )
}

/// Remplace le raccourci enregistré par `shortcut` (`None` = aucun). Ne renvoie jamais d'erreur :
/// le résultat est dans le statut renvoyé et conservé dans [`ShortcutState`].
pub fn apply(app: &AppHandle, shortcut: Option<&str>) -> ShortcutStatus {
    let status = match try_apply(app, shortcut) {
        Ok(registered) => ShortcutStatus {
            registered,
            error: None,
        },
        Err(error) => {
            log::warn!("raccourci global non enregistré : {error}");
            ShortcutStatus {
                registered: false,
                error: Some(error),
            }
        }
    };
    if let Some(state) = app.try_state::<ShortcutState>() {
        state.set(status.clone());
    }
    status
}

fn try_apply(app: &AppHandle, shortcut: Option<&str>) -> Result<bool, String> {
    let manager = app.global_shortcut();
    // Ynov Desktop n'enregistre qu'un seul raccourci : on libère l'ancien, quel qu'il soit.
    manager
        .unregister_all()
        .map_err(|err| format!("L'ancien raccourci n'a pas pu être libéré : {err}"))?;
    let Some(raw) = shortcut else {
        return Ok(false);
    };
    let parsed = parse(raw).map_err(|err| format!("Raccourci {raw} invalide : {err}."))?;
    manager
        .on_shortcut(parsed, |app, _shortcut, event| {
            if event.state == KeyState::Pressed {
                toggle_main_window(app);
            }
        })
        .map_err(|err| registration_error(raw, &err))?;
    Ok(true)
}

/// Enregistre le raccourci des réglages au démarrage.
pub fn init(app: &AppHandle) {
    app.manage(ShortcutState::default());
    let shortcut = app.state::<SettingsState>().get().global_shortcut;
    apply(app, shortcut.as_deref());
}

/// Applique un changement de réglage. Le raccourci n'est ré-enregistré que s'il a changé, ou
/// s'il n'est pas actif alors qu'il devrait l'être (l'autre application l'a peut-être libéré).
pub fn sync(app: &AppHandle, previous: Option<&str>, next: Option<&str>) -> ShortcutStatus {
    let current = app
        .try_state::<ShortcutState>()
        .map(|state| state.get())
        .unwrap_or_default();
    if previous != next || (next.is_some() && !current.registered) {
        apply(app, next)
    } else {
        current
    }
}

/// État de l'enregistrement du raccourci global, pour Paramètres.
#[tauri::command]
pub fn get_shortcut_status(state: State<'_, ShortcutState>) -> ShortcutStatus {
    state.get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modifier_and_key_combinations() {
        for raw in [
            "Ctrl+Alt+Y",
            " ctrl + shift + k ",
            "Super+Space",
            "Alt+F4",
            "Ctrl+Alt+Shift+Digit1",
            "Ctrl+Alt+ArrowUp",
            "Ctrl+Comma",
        ] {
            let result = parse(raw);
            assert!(
                result.is_ok(),
                "raccourci refusé à tort : {raw:?} ({result:?})"
            );
        }
    }

    #[test]
    fn rejects_missing_modifier_missing_key_or_unknown_key() {
        for raw in [
            "",
            "   ",
            "Y",
            "F5",
            "Ctrl",
            "Ctrl+Alt",
            "Ctrl+",
            "Ctrl++",
            "Ctrl+Y+Z",
            "Y+Ctrl",
            "Ctrl+Alt+Wxyz",
            "Ctrl+Alt+Y+",
            "Win+Y",
        ] {
            assert!(parse(raw).is_err(), "raccourci accepté à tort : {raw:?}");
        }
    }

    #[test]
    fn missing_modifier_has_a_clear_message() {
        assert!(parse("Y").unwrap_err().contains("modificateur"));
    }

    #[test]
    fn toggle_hides_only_a_visible_focused_window() {
        assert_eq!(next_toggle(true, false, true), Toggle::Hide);
        assert_eq!(next_toggle(false, false, false), Toggle::Show);
        assert_eq!(next_toggle(true, true, false), Toggle::Show);
        assert_eq!(next_toggle(true, true, true), Toggle::Show);
        // Visible mais derrière une autre application : on la ramène au premier plan.
        assert_eq!(next_toggle(true, false, false), Toggle::Show);
    }
}
