use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ShellState {
    Disabled,
    Enabled,
    NeedsRepair,
    Conflict,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellStatus {
    pub state: ShellState,
    pub enabled: bool,
    pub registered_exe: Option<String>,
    pub conflicts: Vec<String>,
    pub message: Option<String>,
}

impl ShellStatus {
    fn disabled() -> Self {
        Self {
            state: ShellState::Disabled,
            enabled: false,
            registered_exe: None,
            conflicts: Vec::new(),
            message: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ValueData {
    kind: u32,
    bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
struct Desired {
    key: &'static str,
    name: Option<&'static str>,
    value: ValueData,
}

impl Desired {
    fn string(key: &'static str, name: Option<&'static str>, text: &str) -> Self {
        Self {
            key,
            name,
            value: ValueData {
                kind: REG_SZ_VALUE,
                bytes: sz_bytes(text),
            },
        }
    }

    fn label(&self) -> String {
        match self.name {
            Some(name) => format!(r"{}\{}", self.key, name),
            None => format!(r"{}\(默认)", self.key),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Journal {
    version: u32,
    exe: String,
    phase: Phase,
    before: Vec<EntrySnapshot>,
    #[serde(default)]
    after: Vec<EntrySnapshot>,
    created_keys: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Phase {
    Prepared,
    Active,
    Restoring,
    Restored,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EntrySnapshot {
    key: String,
    name: Option<String>,
    existed: bool,
    kind: u32,
    bytes: Vec<u8>,
}

impl EntrySnapshot {
    fn value(&self) -> Option<ValueData> {
        self.existed.then(|| ValueData {
            kind: self.kind,
            bytes: self.bytes.clone(),
        })
    }
}

const REG_SZ_VALUE: u32 = 1;
const VERSION: u32 = 1;

const DIRECTORY_SHELL: &str = r"Software\Classes\Directory\shell";
const DIRECTORY_OPEN: &str = r"Software\Classes\Directory\shell\open";
const DIRECTORY_CMD: &str = r"Software\Classes\Directory\shell\open\command";
const DRIVE_SHELL: &str = r"Software\Classes\Drive\shell";
const DRIVE_OPEN: &str = r"Software\Classes\Drive\shell\open";
const DRIVE_CMD: &str = r"Software\Classes\Drive\shell\open\command";
const WIN_E_ROOT: &str = r"Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}";
const WIN_E_SHELL: &str =
    r"Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell";
const WIN_E_OPENNEW: &str =
    r"Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow";
const WIN_E_CMD: &str =
    r"Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow\command";
const BG_SHELL: &str = r"Software\Classes\Directory\Background\shell";
const MENU_DIR: &str = r"Software\Classes\Directory\shell\OpenWithWFX";
const MENU_DIR_CMD: &str = r"Software\Classes\Directory\shell\OpenWithWFX\command";
const MENU_BG: &str = r"Software\Classes\Directory\Background\shell\OpenWithWFX";
const MENU_BG_CMD: &str = r"Software\Classes\Directory\Background\shell\OpenWithWFX\command";
const MENU_DRIVE: &str = r"Software\Classes\Drive\shell\OpenWithWFX";
const MENU_DRIVE_CMD: &str = r"Software\Classes\Drive\shell\OpenWithWFX\command";
const MENU_LABEL: &str = "用 WFX 打开";

#[tauri::command]
pub fn shell_status() -> Result<ShellStatus, String> {
    status_internal()
}

#[tauri::command]
pub fn enable_shell_integration() -> Result<ShellStatus, String> {
    enable_internal()
}

#[tauri::command]
pub fn disable_shell_integration() -> Result<ShellStatus, String> {
    disable_internal()
}

#[tauri::command]
pub fn repair_shell_integration() -> Result<ShellStatus, String> {
    repair_internal()
}

pub fn restore_shell_cli() -> Result<(), String> {
    disable_internal().map(|_| ())
}

pub fn enable_shell_cli() -> Result<(), String> {
    enable_internal().map(|_| ())
}

pub fn reconcile() {
    let Ok(Some(mut journal)) = load_journal() else {
        return;
    };

    match journal.phase {
        Phase::Prepared | Phase::Restoring => {
            let _ = restore_journal(&mut journal);
        }
        Phase::Active => {
            let Ok(exe) = current_exe().map(|path| exe_text(&path)) else {
                return;
            };
            if journal.exe.eq_ignore_ascii_case(&exe) {
                return;
            }
            let expected = if journal.after.is_empty() {
                snapshot_after(&desired_entries(&journal.exe))
            } else {
                journal.after.clone()
            };
            let safe = expected.iter().all(|entry| {
                let Some(value) = entry.value() else {
                    return true;
                };
                match read_value(HKEY_CURRENT_USER, &entry.key, entry.name.as_deref()) {
                    Ok(Some(current)) => {
                        current == value || is_wfx_value(&current, &journal.exe)
                    }
                    Ok(None) => true,
                    Err(_) => false,
                }
            });
            if safe {
                let _ = rewrite_for_exe(&mut journal, &exe);
            }
        }
        Phase::Restored => {}
    }
}

fn current_exe() -> Result<PathBuf, String> {
    let path = std::env::current_exe().map_err(|error| format!("无法定位 WFX 程序：{error}"))?;
    Ok(path)
}

fn exe_text(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

fn quote(path: &str) -> String {
    format!("\"{path}\"")
}

fn open_command(exe: &str) -> String {
    format!("{} --shell-open \"%1\"", quote(exe))
}

fn win_e_command(exe: &str) -> String {
    format!("{} --shell-open", quote(exe))
}

fn menu_command(exe: &str) -> String {
    format!("{} \"%1\"", quote(exe))
}

fn background_menu_command(exe: &str) -> String {
    format!("{} \"%V\"", quote(exe))
}

fn desired_entries(exe: &str) -> Vec<Desired> {
    vec![
        Desired::string(DIRECTORY_SHELL, None, "open"),
        Desired::string(DIRECTORY_CMD, None, &open_command(exe)),
        Desired::string(DRIVE_SHELL, None, "open"),
        Desired::string(DRIVE_CMD, None, &open_command(exe)),
        Desired::string(WIN_E_CMD, None, &win_e_command(exe)),
        Desired::string(WIN_E_CMD, Some("DelegateExecute"), ""),
        Desired::string(MENU_DIR, None, MENU_LABEL),
        Desired::string(MENU_DIR_CMD, None, &menu_command(exe)),
        Desired::string(MENU_BG, None, MENU_LABEL),
        Desired::string(MENU_BG_CMD, None, &background_menu_command(exe)),
        Desired::string(MENU_DRIVE, None, MENU_LABEL),
        Desired::string(MENU_DRIVE_CMD, None, &menu_command(exe)),
    ]
}

fn managed_keys() -> Vec<&'static str> {
    let mut keys = vec![
        DIRECTORY_SHELL,
        DIRECTORY_OPEN,
        DIRECTORY_CMD,
        DRIVE_SHELL,
        DRIVE_OPEN,
        DRIVE_CMD,
        WIN_E_ROOT,
        WIN_E_SHELL,
        WIN_E_OPENNEW,
        WIN_E_CMD,
        BG_SHELL,
        MENU_DIR,
        MENU_DIR_CMD,
        MENU_BG,
        MENU_BG_CMD,
        MENU_DRIVE,
        MENU_DRIVE_CMD,
    ];
    keys.sort();
    keys.dedup();
    keys
}

fn status_internal() -> Result<ShellStatus, String> {
    let exe = exe_text(&current_exe()?);
    let journal = match load_journal() {
        Ok(journal) => journal,
        Err(error) => {
            return Ok(ShellStatus {
                state: ShellState::Conflict,
                enabled: false,
                registered_exe: None,
                conflicts: Vec::new(),
                message: Some(format!("恢复记录无法读取：{error}")),
            });
        }
    };

    let Some(journal) = journal else {
        return Ok(orphan_status(&exe));
    };

    if matches!(journal.phase, Phase::Restored) {
        return Ok(ShellStatus::disabled());
    }

    let expected = if journal.after.is_empty() {
        snapshot_after(&desired_entries(&journal.exe))
    } else {
        journal.after.clone()
    };
    let mut missing = Vec::new();
    let mut conflicts = Vec::new();

    for entry in &expected {
        let Some(value) = entry.value() else {
            continue;
        };
        let label = entry_label(entry);
        match read_value(HKEY_CURRENT_USER, &entry.key, entry.name.as_deref())? {
            Some(current) if current == value => {}
            Some(current)
                if matches!(
                    journal.phase,
                    Phase::Prepared | Phase::Restoring | Phase::Active
                ) && is_foreign_value(&current, &value, entry.name.as_deref(), &journal.exe) =>
            {
                conflicts.push(label);
            }
            _ => missing.push(label),
        }
    }

    let same_exe = journal.exe.eq_ignore_ascii_case(&exe);
    let exe_missing = !Path::new(&journal.exe).is_file();
    let state = if !conflicts.is_empty() {
        ShellState::Conflict
    } else if exe_missing
        || matches!(journal.phase, Phase::Prepared | Phase::Restoring)
        || !missing.is_empty()
        || !same_exe
    {
        ShellState::NeedsRepair
    } else {
        ShellState::Enabled
    };

    let message = match state {
        ShellState::Conflict => Some("部分入口已被其他程序占用".to_string()),
        ShellState::NeedsRepair if exe_missing => {
            Some("注册的 WFX 程序路径不存在（可能移动了程序），请点击修复入口".to_string())
        }
        ShellState::NeedsRepair if !same_exe => {
            Some("WFX 程序位置已变化，需要修复入口".to_string())
        }
        ShellState::NeedsRepair if matches!(journal.phase, Phase::Prepared | Phase::Restoring) => {
            Some("上次操作未完成，请重新启用或恢复".to_string())
        }
        ShellState::NeedsRepair => Some("入口不完整，可以修复".to_string()),
        _ => None,
    };

    Ok(ShellStatus {
        state,
        enabled: state == ShellState::Enabled,
        registered_exe: Some(journal.exe),
        conflicts,
        message,
    })
}

fn orphan_status(exe: &str) -> ShellStatus {
    let desired = desired_entries(exe);
    let present = desired
        .iter()
        .filter(|entry| is_distinctive(entry))
        .filter(|entry| {
            read_value(HKEY_CURRENT_USER, entry.key, entry.name)
                .ok()
                .flatten()
                .is_some_and(|current| current == entry.value || is_wfx_value(&current, exe))
        })
        .count();

    if present == 0 {
        return ShellStatus::disabled();
    }

    ShellStatus {
        state: ShellState::NeedsRepair,
        enabled: false,
        registered_exe: Some(exe.to_string()),
        conflicts: Vec::new(),
        message: Some("检测到没有恢复记录的 WFX 接管配置".to_string()),
    }
}

fn enable_internal() -> Result<ShellStatus, String> {
    let exe = exe_text(&current_exe()?);

    if let Some(mut journal) = load_journal()? {
        match journal.phase {
            Phase::Active => {
                let expected = if journal.after.is_empty() {
                    snapshot_after(&desired_entries(&journal.exe))
                } else {
                    journal.after.clone()
                };
                let mut foreign = Vec::new();
                for entry in &expected {
                    let Some(value) = entry.value() else {
                        continue;
                    };
                    if let Some(current) =
                        read_value(HKEY_CURRENT_USER, &entry.key, entry.name.as_deref())?
                    {
                        if current != value
                            && !is_wfx_value(&current, &journal.exe)
                            && !(entry.name.as_deref() == Some("DelegateExecute")
                                && value_text(&current).is_empty())
                        {
                            foreign.push(entry_label(entry));
                        }
                    }
                }
                if !foreign.is_empty() {
                    return Err(format!(
                        "已有其他程序占用入口：{}",
                        foreign.into_iter().take(3).collect::<Vec<_>>().join("、")
                    ));
                }
                return rewrite_for_exe(&mut journal, &exe);
            }
            Phase::Prepared | Phase::Restoring => restore_journal(&mut journal)?,
            Phase::Restored => {}
        }
    }

    let desired = desired_entries(&exe);
    let conflicts = collect_conflicts(&desired, &exe)?;
    if !conflicts.is_empty() {
        return Err(format!(
            "已有其他程序占用入口：{}。请先恢复对方或手动清理后再试",
            conflicts.into_iter().take(4).collect::<Vec<_>>().join("、")
        ));
    }

    let (before, created_keys) = snapshot(&desired)?;
    let mut journal = Journal {
        version: VERSION,
        exe: exe.clone(),
        phase: Phase::Prepared,
        before,
        after: snapshot_after(&desired),
        created_keys,
    };
    save_journal(&journal)?;

    if !unchanged_since(&journal.before)? {
        let _ = restore_journal(&mut journal);
        return Err("注册表配置在启用过程中发生变化，请重试".to_string());
    }

    if let Err(error) = write_desired(&desired) {
        let recovery = restore_journal(&mut journal);
        return match recovery {
            Ok(()) => Err(error),
            Err(recovery) => Err(format!("{error}；回滚也失败：{recovery}")),
        };
    }

    if let Err(error) = verify_desired(&desired) {
        let recovery = restore_journal(&mut journal);
        return match recovery {
            Ok(()) => Err(error),
            Err(recovery) => Err(format!("{error}；回滚也失败：{recovery}")),
        };
    }

    journal.phase = Phase::Active;
    save_journal(&journal)?;
    let _ = write_emergency_files(&journal);
    status_internal()
}

fn repair_internal() -> Result<ShellStatus, String> {
    let exe = exe_text(&current_exe()?);
    let Some(mut journal) = load_journal()? else {
        return Ok(orphan_status(&exe));
    };

    match journal.phase {
        Phase::Active if journal.exe.eq_ignore_ascii_case(&exe) => status_internal(),
        Phase::Active => rewrite_for_exe(&mut journal, &exe),
        Phase::Prepared | Phase::Restoring => {
            restore_journal(&mut journal)?;
            enable_internal()
        }
        Phase::Restored => enable_internal(),
    }
}

fn disable_internal() -> Result<ShellStatus, String> {
    let exe = exe_text(&current_exe()?);
    match load_journal()? {
        Some(mut journal) => {
            if matches!(journal.phase, Phase::Active | Phase::Prepared | Phase::Restoring) {
                restore_journal(&mut journal)?;
            }
        }
        None => remove_orphans(&exe)?,
    }
    status_internal()
}

fn rewrite_for_exe(journal: &mut Journal, exe: &str) -> Result<ShellStatus, String> {
    let next = desired_entries(exe);
    journal.exe = exe.to_string();
    journal.after = snapshot_after(&next);
    journal.phase = Phase::Prepared;
    save_journal(journal)?;

    if let Err(error) = write_desired(&next).and_then(|_| verify_desired(&next)) {
        let recovery = restore_journal(journal);
        return match recovery {
            Ok(()) => Err(error),
            Err(recovery) => Err(format!("{error}；回滚也失败：{recovery}")),
        };
    }

    journal.phase = Phase::Active;
    save_journal(journal)?;
    let _ = write_emergency_files(journal);
    status_internal()
}

fn collect_conflicts(desired: &[Desired], exe: &str) -> Result<Vec<String>, String> {
    let mut conflicts = Vec::new();

    for key in [DIRECTORY_OPEN, DRIVE_OPEN] {
        if let Some(value) = read_value(HKEY_CURRENT_USER, key, Some("DelegateExecute"))? {
            if !value_text(&value).is_empty() {
                conflicts.push(format!(r"{}\DelegateExecute", key));
            }
        }
    }

    for entry in desired {
        let current = read_value(HKEY_CURRENT_USER, entry.key, entry.name)?;
        if let Some(current) = current {
            if current == entry.value || is_wfx_value(&current, exe) {
                continue;
            }
            if entry.name == Some("DelegateExecute") && value_text(&current).is_empty() {
                continue;
            }
            conflicts.push(entry.label());
            continue;
        }

        if entry.name.is_none()
            && (entry.key == DIRECTORY_CMD || entry.key == DRIVE_CMD || entry.key == WIN_E_CMD)
        {
            if let Some(effective) = read_value(HKEY_CLASSES_ROOT, entry.key, entry.name)? {
                let text = value_text(&effective);
                if !text.is_empty()
                    && !text.to_ascii_lowercase().contains("explorer.exe")
                    && !is_wfx_value(&effective, exe)
                {
                    conflicts.push(entry.label());
                }
            }
        }
    }

    Ok(conflicts)
}

fn is_foreign_value(
    current: &ValueData,
    expected: &ValueData,
    name: Option<&str>,
    exe: &str,
) -> bool {
    if current == expected || is_wfx_value(current, exe) {
        return false;
    }
    !(name == Some("DelegateExecute") && value_text(current).is_empty())
}

fn is_wfx_value(current: &ValueData, exe: &str) -> bool {
    let text = value_text(current);
    if text == MENU_LABEL {
        return true;
    }
    [open_command(exe), win_e_command(exe), menu_command(exe)]
        .iter()
        .any(|candidate| &text == candidate)
        || text.to_ascii_lowercase().contains("\\wfx.exe")
        || text.to_ascii_lowercase().contains("wfx.exe\"")
}

fn is_distinctive(entry: &Desired) -> bool {
    let text = value_text(&entry.value);
    text.contains("--shell-open") || text.to_ascii_lowercase().contains("wfx.exe") || text == MENU_LABEL
}

fn entry_label(entry: &EntrySnapshot) -> String {
    match &entry.name {
        Some(name) => format!(r"{}\{}", entry.key, name),
        None => format!(r"{}\(默认)", entry.key),
    }
}

fn snapshot_after(desired: &[Desired]) -> Vec<EntrySnapshot> {
    desired
        .iter()
        .map(|entry| EntrySnapshot {
            key: entry.key.to_string(),
            name: entry.name.map(str::to_string),
            existed: true,
            kind: entry.value.kind,
            bytes: entry.value.bytes.clone(),
        })
        .collect()
}

fn write_desired(desired: &[Desired]) -> Result<(), String> {
    for entry in desired {
        write_value(HKEY_CURRENT_USER, entry.key, entry.name, &entry.value)?;
    }
    Ok(())
}

fn verify_desired(desired: &[Desired]) -> Result<(), String> {
    for entry in desired {
        let current = read_value(HKEY_CURRENT_USER, entry.key, entry.name)?;
        if current.as_ref() != Some(&entry.value) {
            return Err(format!("写入后核验失败：{}", entry.label()));
        }
    }
    Ok(())
}

fn snapshot(desired: &[Desired]) -> Result<(Vec<EntrySnapshot>, Vec<String>), String> {
    let mut before = Vec::with_capacity(desired.len());
    for entry in desired {
        let current = read_value(HKEY_CURRENT_USER, entry.key, entry.name)?;
        before.push(EntrySnapshot {
            key: entry.key.to_string(),
            name: entry.name.map(str::to_string),
            existed: current.is_some(),
            kind: current.as_ref().map(|value| value.kind).unwrap_or(REG_SZ_VALUE),
            bytes: current.map(|value| value.bytes).unwrap_or_default(),
        });
    }

    let mut created_keys = Vec::new();
    for key in managed_keys() {
        if !key_exists(HKEY_CURRENT_USER, key)? {
            created_keys.push(key.to_string());
        }
    }
    Ok((before, created_keys))
}

fn unchanged_since(before: &[EntrySnapshot]) -> Result<bool, String> {
    for entry in before {
        let current = read_value(HKEY_CURRENT_USER, &entry.key, entry.name.as_deref())?;
        if current.as_ref() != entry.value().as_ref() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn restore_journal(journal: &mut Journal) -> Result<(), String> {
    journal.phase = Phase::Restoring;
    save_journal(journal)?;

    let after = if journal.after.is_empty() {
        snapshot_after(&desired_entries(&journal.exe))
    } else {
        journal.after.clone()
    };
    for (entry, before) in after.iter().zip(journal.before.iter()) {
        let Some(written) = entry.value() else {
            continue;
        };
        let current =
            read_value(HKEY_CURRENT_USER, &entry.key, entry.name.as_deref())?;
        let ours = current
            .as_ref()
            .is_some_and(|current| current == &written || is_wfx_value(current, &journal.exe));
        if ours {
            if let Some(value) = before.value() {
                write_value(HKEY_CURRENT_USER, &entry.key, entry.name.as_deref(), &value)?;
            } else {
                delete_value(HKEY_CURRENT_USER, &entry.key, entry.name.as_deref())?;
            }
        }
    }

    cleanup_created_keys(&journal.created_keys);

    journal.phase = Phase::Restored;
    save_journal(journal)?;
    Ok(())
}

fn remove_orphans(exe: &str) -> Result<(), String> {
    let desired = desired_entries(exe);

    let win_e_ours = desired
        .iter()
        .find(|entry| entry.key == WIN_E_CMD && entry.name.is_none())
        .is_some_and(|entry| {
            read_value(HKEY_CURRENT_USER, entry.key, entry.name)
                .ok()
                .flatten()
                .is_some_and(|current| current == entry.value || is_wfx_value(&current, exe))
        });

    let mut removed_any = false;
    for entry in desired.iter().filter(|entry| is_distinctive(entry)) {
        let Some(current) = read_value(HKEY_CURRENT_USER, entry.key, entry.name)? else {
            continue;
        };
        if current == entry.value || is_wfx_value(&current, exe) {
            delete_value(HKEY_CURRENT_USER, entry.key, entry.name)?;
            removed_any = true;
        }
    }
    if win_e_ours {
        delete_value(HKEY_CURRENT_USER, WIN_E_CMD, Some("DelegateExecute"))?;
        removed_any = true;
    }

    if removed_any {
        let keys = [
            WIN_E_CMD,
            WIN_E_OPENNEW,
            WIN_E_SHELL,
            WIN_E_ROOT,
            BG_SHELL,
            MENU_BG_CMD,
            MENU_BG,
            MENU_DIR_CMD,
            MENU_DIR,
            MENU_DRIVE_CMD,
            MENU_DRIVE,
        ]
        .into_iter()
        .map(str::to_string)
        .collect::<Vec<_>>();
        cleanup_created_keys(&keys);
    }
    Ok(())
}

fn cleanup_created_keys(keys: &[String]) {
    let mut sorted: Vec<&String> = keys.iter().collect();
    sorted.sort_by_key(|key| std::cmp::Reverse(key.matches('\\').count()));
    for key in sorted {
        let _ = delete_key(HKEY_CURRENT_USER, key);
    }
}

fn journal_path() -> Result<PathBuf, String> {
    dirs::config_dir()
        .map(|dir| dir.join("wfx").join("shell-integration.json"))
        .ok_or_else(|| "无法定位配置目录".to_string())
}

fn load_journal() -> Result<Option<Journal>, String> {
    let path = journal_path()?;
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    if bytes.len() > 256 * 1024 {
        return Err("恢复记录过大".to_string());
    }
    let journal: Journal = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    if journal.version != VERSION {
        return Err("恢复记录版本不匹配".to_string());
    }
    Ok(Some(journal))
}

fn save_journal(journal: &Journal) -> Result<(), String> {
    let path = journal_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let text = serde_json::to_vec_pretty(journal).map_err(|error| error.to_string())?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, text).map_err(|error| error.to_string())?;
    if fs::rename(&temporary, &path).is_err() {
        let _ = fs::remove_file(&path);
        fs::rename(&temporary, &path).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn write_emergency_files(journal: &Journal) -> Result<(), String> {
    let path = journal_path()?;
    let Some(dir) = path.parent() else {
        return Ok(());
    };
    fs::create_dir_all(dir).map_err(|error| error.to_string())?;

    let mut reg = String::from("Windows Registry Editor Version 5.00\r\n\r\n");
    reg.push_str("; WFX 默认文件浏览器应急恢复。仅在设置页无法恢复时使用。\r\n\r\n");
    for entry in &journal.before {
        reg.push_str(&format!("[HKCU\\{}]\r\n", entry.key));
        let name = match &entry.name {
            Some(name) => name.as_str(),
            None => "@",
        };
        if entry.existed {
            if entry.kind == REG_SZ_VALUE {
                reg.push_str(&format!(
                    "{}=\"{}\"\r\n\r\n",
                    name,
                    escape_reg_string(&value_text(&ValueData {
                        kind: entry.kind,
                        bytes: entry.bytes.clone(),
                    }))
                ));
            } else {
                reg.push_str(&format!("{}=hex:{}\r\n\r\n", name, hex_bytes(&entry.bytes)));
            }
        } else {
            reg.push_str(&format!("{}=-\r\n\r\n", name));
        }
    }

    let mut created = journal.created_keys.clone();
    created.sort_by_key(|key| std::cmp::Reverse(key.matches('\\').count()));
    created.dedup();
    for key in created {
        reg.push_str(&format!("[-HKCU\\{}]\r\n\r\n", key));
    }

    fs::write(dir.join("restore-shell.reg"), reg).map_err(|error| error.to_string())?;

    let note = format!(
        "WFX 默认文件浏览器应急恢复\r\n\r\n\
         1. 优先打开 WFX，在设置中点击“恢复 Windows 资源管理器”。\r\n\
         2. 如果 WFX 已无法启动，双击本目录的 restore-shell.reg，确认合并。\r\n\
         3. 如果注册表仍无法恢复，按 Win+R 打开 regedit，只删除以下键中指向 WFX 的值：\r\n\
         {}\r\n\r\n\
         当前记录的程序：{}\r\n",
        managed_keys().join("\r\n"),
        journal.exe
    );
    fs::write(dir.join("shell-recovery.txt"), note).map_err(|error| error.to_string())?;
    Ok(())
}

fn escape_reg_string(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn hex_bytes(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn sz_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn value_text(value: &ValueData) -> String {
    if value.kind != REG_SZ_VALUE || value.bytes.len() < 2 {
        return String::new();
    }
    let units: Vec<u16> = value
        .bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

fn wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn pcwstr(value: Option<&str>) -> (*const u16, Option<Vec<u16>>) {
    match value {
        Some(text) => {
            let buffer = wide(text);
            (buffer.as_ptr(), Some(buffer))
        }
        None => (std::ptr::null(), None),
    }
}

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, KEY_CREATE_SUB_KEY, KEY_QUERY_VALUE,
    KEY_READ, KEY_SET_VALUE, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_VALUE_TYPE,
};

fn open_key(root: HKEY, path: &str, access: u32) -> Result<Option<HKEY>, String> {
    let subkey = wide(path);
    let mut key: HKEY = std::ptr::null_mut();
    let code = unsafe { RegOpenKeyExW(root, subkey.as_ptr(), 0, access, &mut key) };
    if code == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if code != ERROR_SUCCESS {
        return Err(format!("打开注册表项 {path} 失败（错误 {code}）"));
    }
    Ok(Some(key))
}

fn key_exists(root: HKEY, path: &str) -> Result<bool, String> {
    match open_key(root, path, KEY_QUERY_VALUE)? {
        Some(key) => {
            unsafe { RegCloseKey(key) };
            Ok(true)
        }
        None => Ok(false),
    }
}

fn create_key(root: HKEY, path: &str) -> Result<HKEY, String> {
    let subkey = wide(path);
    let mut key: HKEY = std::ptr::null_mut();
    let code = unsafe {
        RegCreateKeyExW(
            root,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_READ | KEY_WRITE | KEY_CREATE_SUB_KEY,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        )
    };
    if code != ERROR_SUCCESS {
        return Err(format!("创建注册表项 {path} 失败（错误 {code}）"));
    }
    Ok(key)
}

fn read_value(root: HKEY, path: &str, name: Option<&str>) -> Result<Option<ValueData>, String> {
    let Some(key) = open_key(root, path, KEY_QUERY_VALUE)? else {
        return Ok(None);
    };
    let result = query_value(key, name);
    unsafe { RegCloseKey(key) };
    result
}

fn query_value(key: HKEY, name: Option<&str>) -> Result<Option<ValueData>, String> {
    let (name_ptr, _name_buffer) = pcwstr(name);
    let mut kind: REG_VALUE_TYPE = 0;
    let mut size: u32 = 0;
    let code = unsafe {
        RegQueryValueExW(
            key,
            name_ptr,
            std::ptr::null(),
            &mut kind,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if code == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if code != ERROR_SUCCESS {
        return Err(format!("读取注册表值失败（错误 {code}）"));
    }
    if size > 1024 * 1024 {
        return Err("注册表值过大".to_string());
    }
    let mut bytes = vec![0u8; size as usize];
    let code = unsafe {
        RegQueryValueExW(
            key,
            name_ptr,
            std::ptr::null(),
            &mut kind,
            bytes.as_mut_ptr(),
            &mut size,
        )
    };
    if code != ERROR_SUCCESS {
        return Err(format!("读取注册表值失败（错误 {code}）"));
    }
    bytes.truncate(size as usize);
    Ok(Some(ValueData {
        kind: kind as u32,
        bytes,
    }))
}

fn write_value(
    root: HKEY,
    path: &str,
    name: Option<&str>,
    value: &ValueData,
) -> Result<(), String> {
    let key = create_key(root, path)?;
    let (name_ptr, _name_buffer) = pcwstr(name);
    let code = unsafe {
        RegSetValueExW(
            key,
            name_ptr,
            0,
            value.kind,
            value.bytes.as_ptr(),
            value.bytes.len() as u32,
        )
    };
    unsafe { RegCloseKey(key) };
    if code != ERROR_SUCCESS {
        return Err(format!("写入注册表值 {path} 失败（错误 {code}）"));
    }
    Ok(())
}

fn delete_value(root: HKEY, path: &str, name: Option<&str>) -> Result<(), String> {
    let Some(key) = open_key(root, path, KEY_SET_VALUE)? else {
        return Ok(());
    };
    let (name_ptr, _name_buffer) = pcwstr(name);
    let code = unsafe { RegDeleteValueW(key, name_ptr) };
    unsafe { RegCloseKey(key) };
    if code != ERROR_SUCCESS && code != ERROR_FILE_NOT_FOUND {
        return Err(format!("删除注册表值 {path} 失败（错误 {code}）"));
    }
    Ok(())
}

fn delete_key(root: HKEY, path: &str) -> Result<(), String> {
    let subkey = wide(path);
    let code = unsafe { RegDeleteKeyW(root, subkey.as_ptr()) };
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("删除注册表项 {path} 失败（错误 {code}）"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_quote_the_executable_and_placeholder() {
        assert_eq!(
            open_command(r"C:\Program Files\WFX\wfx.exe"),
            r#""C:\Program Files\WFX\wfx.exe" --shell-open "%1""#
        );
        assert_eq!(
            win_e_command(r"C:\WFX\wfx.exe"),
            r#""C:\WFX\wfx.exe" --shell-open"#
        );
        assert_eq!(menu_command(r"C:\WFX\wfx.exe"), r#""C:\WFX\wfx.exe" "%1""#);
        assert_eq!(
            background_menu_command(r"C:\WFX\wfx.exe"),
            r#""C:\WFX\wfx.exe" "%V""#
        );
    }

    #[test]
    fn registry_strings_round_trip() {
        let bytes = sz_bytes(r"C:\中文 目录\wfx.exe");
        assert_eq!(value_text(&ValueData { kind: REG_SZ_VALUE, bytes }), r"C:\中文 目录\wfx.exe");
    }

    #[test]
    fn journal_is_deserializable_with_expected_phases() {
        let journal = Journal {
            version: VERSION,
            exe: r"C:\WFX\wfx.exe".to_string(),
            phase: Phase::Active,
            before: vec![EntrySnapshot {
                key: DIRECTORY_CMD.to_string(),
                name: None,
                existed: false,
                kind: REG_SZ_VALUE,
                bytes: Vec::new(),
            }],
            after: vec![EntrySnapshot {
                key: DIRECTORY_CMD.to_string(),
                name: None,
                existed: true,
                kind: REG_SZ_VALUE,
                bytes: sz_bytes("command"),
            }],
            created_keys: vec![DIRECTORY_CMD.to_string()],
        };
        let text = serde_json::to_string(&journal).unwrap();
        let restored: Journal = serde_json::from_str(&text).unwrap();
        assert_eq!(restored.phase, Phase::Active);
        assert_eq!(restored.exe, journal.exe);
        assert_eq!(restored.before.len(), 1);
    }

    #[test]
    fn registry_helpers_round_trip_under_a_scratch_key() {
        let path = format!(r"Software\WFXShellTest-{}", std::process::id());
        let _ = delete_key(HKEY_CURRENT_USER, &path);
        assert!(!key_exists(HKEY_CURRENT_USER, &path).unwrap());

        let open = ValueData {
            kind: REG_SZ_VALUE,
            bytes: sz_bytes("open"),
        };
        write_value(HKEY_CURRENT_USER, &path, None, &open).unwrap();
        assert!(key_exists(HKEY_CURRENT_USER, &path).unwrap());
        let read = read_value(HKEY_CURRENT_USER, &path, None).unwrap().unwrap();
        assert_eq!(read, open);
        assert_eq!(value_text(&read), "open");

        let delegate = ValueData {
            kind: REG_SZ_VALUE,
            bytes: sz_bytes(""),
        };
        write_value(HKEY_CURRENT_USER, &path, Some("DelegateExecute"), &delegate).unwrap();
        assert_eq!(
            read_value(HKEY_CURRENT_USER, &path, Some("DelegateExecute"))
                .unwrap()
                .unwrap(),
            delegate
        );

        delete_value(HKEY_CURRENT_USER, &path, Some("DelegateExecute")).unwrap();
        assert!(read_value(HKEY_CURRENT_USER, &path, Some("DelegateExecute"))
            .unwrap()
            .is_none());
        delete_value(HKEY_CURRENT_USER, &path, None).unwrap();
        assert!(read_value(HKEY_CURRENT_USER, &path, None).unwrap().is_none());

        delete_key(HKEY_CURRENT_USER, &path).unwrap();
        assert!(!key_exists(HKEY_CURRENT_USER, &path).unwrap());
    }

    #[test]
    fn emergency_reg_escapes_backslashes() {
        assert_eq!(escape_reg_string(r"C:\a\b"), r"C:\\a\\b");
        assert_eq!(escape_reg_string(r#"a"b"#), r#"a\"b"#);
    }
}
