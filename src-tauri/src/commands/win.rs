use tauri::{AppHandle, Manager, State};

use crate::cli::OpenRequest;
use crate::state::AppState;

#[tauri::command]
pub fn take_pending_open(state: State<'_, AppState>) -> Option<OpenRequest> {
    state
        .pending_open
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
}

#[tauri::command]
pub fn win_ready(app: AppHandle) {
    crate::show_main(&app);
}

#[tauri::command]
pub fn win_hide(app: AppHandle) {
    crate::hide_main(&app);
}

#[tauri::command]
pub fn win_toggle(app: AppHandle) {
    crate::toggle_main(&app);
}

#[tauri::command]
pub fn win_is_visible(app: AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false)
}
