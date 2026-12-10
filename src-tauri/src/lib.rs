mod cli;
mod commands;
mod settings;
mod state;

use std::str::FromStr;

use tauri::{
    menu::{MenuBuilder, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use cli::{LaunchRequest, OpenRequest};
use state::AppState;

pub fn run() {
    let initial = LaunchRequest::from_env();
    if initial.restore_shell || initial.enable_shell {
        let result = if initial.enable_shell {
            commands::shell::enable_shell_cli()
        } else {
            commands::shell::restore_shell_cli()
        };
        let code = match result {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("{error}");
                1
            }
        };
        std::process::exit(code);
    }

    // ShellExecute inherits the caller's working directory. Never keep a
    // user folder as our CWD: doing so can block renaming or deleting it.
    let _ = std::env::set_current_dir(std::env::temp_dir());

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let request = LaunchRequest::from_args(argv.into_iter().skip(1));
            if request.restore_shell {
                let _ = commands::shell::restore_shell_cli();
                return;
            }
            forward_open(app, request.open);
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        toggle_main(app);
                    }
                })
                .build(),
        )
        .manage(AppState::new())
        .setup(move |app| {
            build_tray(app.handle())?;
            register_from_settings(app.handle());
            commands::shell::reconcile();
            if initial.open.path.is_some() || initial.open.select.is_some() || initial.open.shell_open
            {
                switch_to_normal_window(app.handle());
                if let Ok(mut slot) = app.state::<AppState>().pending_open.lock() {
                    *slot = Some(initial.open.clone());
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(false) = event {
                let should_hide = window
                    .state::<AppState>()
                    .settings
                    .lock()
                    .map(|settings| settings.hide_on_blur)
                    .unwrap_or(false);
                if should_hide {
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::fs::list_dir,
            commands::fs::drives,
            commands::fs::open_target,
            commands::fs::resolve_path,
            commands::fs::stat_entry,
            commands::act::open_entry,
            commands::act::reveal,
            commands::act::copy_path,
            commands::act::run_workspace_command,
            commands::act::open_terminal,
            commands::clipboard::set_file_clipboard,
            commands::clipboard::get_file_clipboard,
            commands::clipboard::clear_file_clipboard,
            commands::fileops::create_entry,
            commands::fileops::rename_entry,
            commands::fileops::transfer_entries,
            commands::fileops::delete_entry,
            commands::fileops::path_info,
            commands::fileops::show_properties,
            commands::settings::get_settings,
            commands::settings::set_settings,
            commands::settings::hotkey_status,
            commands::shell::shell_status,
            commands::shell::enable_shell_integration,
            commands::shell::disable_shell_integration,
            commands::shell::repair_shell_integration,
            commands::win::win_ready,
            commands::win::win_hide,
            commands::win::win_toggle,
            commands::win::win_is_visible,
            commands::win::take_pending_open,
        ])
        .run(tauri::generate_context!())
        .expect("error while running WFX");
}

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        let _ = window.emit("wfx:shown", ());
    }
}

fn switch_to_normal_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_skip_taskbar(false);
        let _ = window.set_always_on_top(false);
    }
}

fn forward_open(app: &AppHandle, request: OpenRequest) {
    if request.path.is_some() || request.select.is_some() || request.shell_open {
        switch_to_normal_window(app);
        let _ = app.emit("wfx:open-path", &request);
    }
    show_main(app);
}

pub fn hide_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

pub fn toggle_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
        } else {
            switch_to_popup_window(app);
            show_main(app);
        }
    }
}

fn switch_to_popup_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_skip_taskbar(true);
        let _ = window.set_always_on_top(true);
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItemBuilder::with_id("show", "显示 / 隐藏").build(app)?;
    let refresh = MenuItemBuilder::with_id("refresh", "刷新当前目录").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "退出").build(app)?;
    let menu = MenuBuilder::new(app).items(&[&show, &refresh, &quit]).build()?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("WFX — 快速文件浏览器")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => toggle_main(app),
            "refresh" => {
                let _ = app.emit("wfx:refresh", ());
            }
            "quit" => app.exit(0),
            _ => {}
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

fn record_hotkey_error(app: &AppHandle, error: Option<String>) {
    if let Ok(mut slot) = app.state::<AppState>().hotkey_error.lock() {
        *slot = error;
    }
}

fn register_from_settings(app: &AppHandle) {
    let hotkey = app
        .state::<AppState>()
        .settings
        .lock()
        .map(|settings| settings.hotkey.clone())
        .unwrap_or_default();

    let failure = match Shortcut::from_str(&hotkey) {
        Ok(shortcut) => app
            .global_shortcut()
            .register(shortcut)
            .err()
            .map(|error| error.to_string()),
        Err(error) => Some(format!("{hotkey}: {error}")),
    };

    match failure {
        None => record_hotkey_error(app, None),
        Some(error) => {
            record_hotkey_error(app, Some(error.clone()));
            let _ = app.emit("wfx:hotkey-failed", error);
        }
    }
}

pub fn swap_hotkey(app: &AppHandle, previous: &str, next: &str) -> Result<(), String> {
    let parsed = Shortcut::from_str(next).map_err(|error| format!("无效的热键：{error}"))?;

    if let Ok(old) = Shortcut::from_str(previous) {
        let _ = app.global_shortcut().unregister(old);
    }

    if let Err(error) = app.global_shortcut().register(parsed) {
        if let Ok(old) = Shortcut::from_str(previous) {
            let _ = app.global_shortcut().register(old);
        }
        return Err(format!("热键注册失败：{error}"));
    }

    record_hotkey_error(app, None);
    Ok(())
}
