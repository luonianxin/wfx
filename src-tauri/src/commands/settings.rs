use tauri::{AppHandle, State};

use crate::settings::Settings;
use crate::state::AppState;

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state
        .settings
        .lock()
        .map(|settings| settings.clone())
        .unwrap_or_default()
}

#[tauri::command]
pub fn hotkey_status(state: State<'_, AppState>) -> Option<String> {
    state
        .hotkey_error
        .lock()
        .ok()
        .and_then(|slot| slot.clone())
}

#[tauri::command]
pub fn set_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<(), String> {
    let previous_hotkey = state
        .settings
        .lock()
        .map(|current| current.hotkey.clone())
        .unwrap_or_default();

    settings.save()?;

    if let Ok(mut guard) = state.settings.lock() {
        *guard = settings.clone();
    }

    if previous_hotkey != settings.hotkey {
        crate::reregister_hotkey(&app, &previous_hotkey, &settings.hotkey);
    }

    Ok(())
}
