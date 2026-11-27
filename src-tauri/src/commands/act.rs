use std::path::Path;
use std::process::Command;

use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;

use crate::state::AppState;

#[tauri::command]
pub fn open_entry(app: AppHandle, path: String) -> Result<(), String> {
    if Path::new(&path).is_dir() {
        open_in_explorer(&path)
    } else {
        app.opener()
            .open_path(path, None::<&str>)
            .map_err(|error| error.to_string())
    }
}

#[tauri::command]
pub fn reveal(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{path}\""))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
    #[cfg(not(windows))]
    {
        let parent = Path::new(&path)
            .parent()
            .map(|parent| parent.to_string_lossy().to_string())
            .unwrap_or(path);
        open_in_explorer(&parent)
    }
}

#[tauri::command]
pub fn copy_path(app: AppHandle, text: String) -> Result<(), String> {
    app.clipboard()
        .write_text(text)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn run_workspace_command(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    let template = state
        .settings
        .lock()
        .map(|settings| settings.workspace_command.clone())
        .unwrap_or_default();

    if template.trim().is_empty() {
        return Err("尚未配置「打开工作区」命令，请在设置中填写".to_string());
    }

    let command_line = template.replace("{path}", &path);
    let args = split_args(&command_line);
    let Some((program, rest)) = args.split_first() else {
        return Err("命令为空".to_string());
    };

    spawn_detached(program, rest)
}

fn open_in_explorer(path: &str) -> Result<(), String> {
    spawn_detached("explorer.exe", &[path.to_string()])
}

fn spawn_detached(program: &str, args: &[String]) -> Result<(), String> {
    let mut command = Command::new(program);
    command.args(args);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    command.spawn().map(|_| ()).map_err(|error| error.to_string())
}

fn split_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for character in input.chars() {
        match quote {
            Some(active) => {
                if character == active {
                    quote = None;
                } else {
                    current.push(character);
                }
            }
            None => match character {
                '"' | '\'' => quote = Some(character),
                c if c.is_whitespace() => {
                    if !current.is_empty() {
                        args.push(std::mem::take(&mut current));
                    }
                }
                c => current.push(c),
            },
        }
    }

    if !current.is_empty() {
        args.push(current);
    }
    args
}
