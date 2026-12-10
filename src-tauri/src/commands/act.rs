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

    if Path::new(program).is_dir() {
        return Err(format!(
            "「{program}」是文件夹，不是可执行文件。要在此处打开 cmd，请使用右键菜单的「打开命令提示符」，或把工作区命令写成 cmd.exe /s /k pushd \"{{path}}\""
        ));
    }

    spawn_detached(program, rest).map_err(|error| {
        format!(
            "无法启动「{program}」：{error}。工作区命令必须以可执行文件开头，例如 cmd.exe /s /k pushd \"{{path}}\" 或 code \"{{path}}\""
        )
    })
}

#[tauri::command]
pub fn open_terminal(path: String, kind: Option<String>) -> Result<(), String> {
    let target = Path::new(&path);
    let dir = if target.is_dir() {
        target.to_path_buf()
    } else {
        target
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| format!("无法定位终端目录：{path}"))?
    };

    let kind = kind.unwrap_or_else(|| "cmd".to_string());
    let (program, args) = terminal_invocation(&kind, &dir)?;
    match spawn_console(&program, &args, &dir) {
        Ok(()) => Ok(()),
        Err(error) if kind == "wt" => {
            let (program, args) = terminal_invocation("cmd", &dir)?;
            spawn_console(&program, &args, &dir)
                .map_err(|fallback| format!("{error}；回退到 cmd 也失败：{fallback}"))
        }
        Err(error) => Err(error),
    }
}

fn terminal_invocation(kind: &str, dir: &Path) -> Result<(String, Vec<String>), String> {
    match kind {
        "powershell" => Ok(("powershell.exe".to_string(), vec!["-NoExit".to_string()])),
        "git-bash" => Ok((find_git_bash()?, Vec::new())),
        "wt" => Ok((
            "wt.exe".to_string(),
            vec!["-d".to_string(), dir.to_string_lossy().to_string()],
        )),
        "cmd" => Ok(("cmd.exe".to_string(), vec!["/s".to_string(), "/k".to_string()])),
        other => Err(format!("不支持的终端类型：{other}")),
    }
}

fn find_git_bash() -> Result<String, String> {
    let candidates = [
        Path::new(r"C:\Program Files\Git\git-bash.exe"),
        Path::new(r"C:\Program Files (x86)\Git\git-bash.exe"),
    ];
    candidates
        .iter()
        .find(|path| path.is_file())
        .map(|path| path.to_string_lossy().to_string())
        .or_else(|| {
            std::env::var_os("PATH").and_then(|path| {
                std::env::split_paths(&path)
                    .map(|dir| dir.join("git-bash.exe"))
                    .find(|path| path.is_file())
                    .map(|path| path.to_string_lossy().to_string())
            })
        })
        .ok_or_else(|| "未找到 Git Bash，请先安装 Git for Windows".to_string())
}

fn spawn_console(program: &str, args: &[String], dir: &Path) -> Result<(), String> {
    let mut command = Command::new(program);
    command.args(args).current_dir(dir);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        command.creation_flags(CREATE_NEW_CONSOLE);
    }

    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("无法启动「{program}」：{error}"))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn terminal_commands_use_the_process_working_directory() {
        let (program, args) = terminal_invocation("cmd", Path::new(r"C:\中文 目录")).unwrap();
        assert_eq!(program, "cmd.exe");
        assert_eq!(args, ["/s", "/k"]);

        let (program, args) = terminal_invocation("powershell", Path::new(r"C:\O'Brien")).unwrap();
        assert_eq!(program, "powershell.exe");
        assert_eq!(args, ["-NoExit"]);

        let (program, args) = terminal_invocation("wt", Path::new(r"C:\a b")).unwrap();
        assert_eq!(program, "wt.exe");
        assert_eq!(args, ["-d", r"C:\a b"]);

        assert!(terminal_invocation("unknown", Path::new(r"C:\")).is_err());
    }
}
