use tauri::{AppHandle, Manager};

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
