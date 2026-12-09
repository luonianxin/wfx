use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;
use tauri::State;

use crate::state::AppState;

pub const MAX_ENTRIES: usize = 20_000;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_hidden: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirListing {
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<Entry>,
    pub truncated: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryStat {
    pub size: u64,
    pub modified: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveInfo {
    pub name: String,
    pub path: String,
    pub kind: String,
}

fn cache_key(path: &str, include_hidden: bool, include_files: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    path.to_lowercase().hash(&mut hasher);
    include_hidden.hash(&mut hasher);
    include_files.hash(&mut hasher);
    hasher.finish()
}

#[tauri::command]
pub async fn list_dir(
    state: State<'_, AppState>,
    path: String,
    include_hidden: bool,
    include_files: bool,
    force: bool,
) -> Result<DirListing, String> {
    let key = cache_key(&path, include_hidden, include_files);

    if !force {
        if let Ok(mut cache) = state.cache.lock() {
            if let Some(hit) = cache.get(key) {
                return Ok(hit);
            }
        }
    }

    let requested = path.clone();
    let listing = tauri::async_runtime::spawn_blocking(move || {
        read_dir_blocking(&requested, include_hidden, include_files)
    })
    .await
    .map_err(|error| error.to_string())??;

    if let Ok(mut cache) = state.cache.lock() {
        cache.put(key, listing.clone());
    }

    Ok(listing)
}

fn read_dir_blocking(
    path: &str,
    include_hidden: bool,
    include_files: bool,
) -> Result<DirListing, String> {
    let dir = PathBuf::from(path);
    let reader = std::fs::read_dir(&dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?;

    let mut entries = Vec::new();
    let mut truncated = false;

    for item in reader.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        let Ok(file_type) = item.file_type() else {
            continue;
        };
        let is_dir = file_type.is_dir();
        if !is_dir && !include_files {
            continue;
        }
        let is_hidden = entry_is_hidden(&item, &name);
        if is_hidden && !include_hidden {
            continue;
        }
        if entries.len() >= MAX_ENTRIES {
            truncated = true;
            break;
        }
        entries.push(Entry {
            name,
            path: item.path().to_string_lossy().to_string(),
            is_dir,
            is_hidden,
        });
    }

    entries.sort_by(|left, right| {
        right
            .is_dir
            .cmp(&left.is_dir)
            .then_with(|| natural_cmp(&left.name, &right.name))
    });

    Ok(DirListing {
        path: dir.to_string_lossy().to_string(),
        parent: dir
            .parent()
            .map(|parent| parent.to_string_lossy().to_string()),
        entries,
        truncated,
    })
}

fn entry_is_hidden(entry: &std::fs::DirEntry, name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // On Windows the directory entry carries the find data, so this does not
        // cost an extra filesystem round trip per item.
        return entry
            .metadata()
            .map(|metadata| metadata.file_attributes() & 0x2 != 0)
            .unwrap_or(false);
    }
    #[cfg(not(windows))]
    {
        let _ = entry;
        false
    }
}

fn natural_cmp(left: &str, right: &str) -> Ordering {
    let mut left_chars = left.chars().peekable();
    let mut right_chars = right.chars().peekable();

    loop {
        match (left_chars.peek().copied(), right_chars.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(left_char), Some(right_char)) => {
                if left_char.is_ascii_digit() && right_char.is_ascii_digit() {
                    let mut left_number = String::new();
                    while let Some(digit) = left_chars.peek().copied().filter(|c| c.is_ascii_digit()) {
                        left_number.push(digit);
                        left_chars.next();
                    }
                    let mut right_number = String::new();
                    while let Some(digit) = right_chars.peek().copied().filter(|c| c.is_ascii_digit()) {
                        right_number.push(digit);
                        right_chars.next();
                    }
                    let left_trimmed = left_number.trim_start_matches('0');
                    let right_trimmed = right_number.trim_start_matches('0');
                    let ordering = left_trimmed
                        .len()
                        .cmp(&right_trimmed.len())
                        .then_with(|| left_trimmed.cmp(right_trimmed));
                    if ordering != Ordering::Equal {
                        return ordering;
                    }
                    continue;
                }

                let left_lower = left_char.to_ascii_lowercase();
                let right_lower = right_char.to_ascii_lowercase();
                if left_lower != right_lower {
                    return left_lower.cmp(&right_lower);
                }
                left_chars.next();
                right_chars.next();
            }
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenTarget {
    pub path: String,
    pub select: Option<String>,
}

#[tauri::command]
pub fn open_target(input: String) -> Result<OpenTarget, String> {
    let expanded = expand_env(&input);
    let path = PathBuf::from(expanded);
    if path.is_dir() {
        return Ok(OpenTarget {
            path: normalize_display(&path),
            select: None,
        });
    }
    if path.is_file() {
        let parent = path
            .parent()
            .ok_or_else(|| format!("无法定位文件所在目录：{}", path.display()))?;
        return Ok(OpenTarget {
            path: normalize_display(parent),
            select: Some(normalize_display(&path)),
        });
    }
    Err(format!("路径不存在：{}", input))
}

#[tauri::command]
pub fn resolve_path(input: String, base: Option<String>) -> Result<String, String> {
    let expanded = expand_env(&input);
    let mut candidate = PathBuf::from(expanded);

    if !candidate.is_absolute() {
        let anchor = base
            .or_else(|| dirs::home_dir().map(|home| home.to_string_lossy().to_string()))
            .unwrap_or_else(|| "C:\\".to_string());
        candidate = Path::new(&anchor).join(candidate);
    }

    if candidate.is_dir() {
        Ok(normalize_display(&candidate))
    } else {
        Err(format!("目录不存在：{}", candidate.display()))
    }
}

pub fn normalize_display(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\");
    let trimmed = text.trim_end_matches('\\');
    if trimmed.is_empty() || trimmed.ends_with(':') {
        format!("{trimmed}\\")
    } else {
        trimmed.to_string()
    }
}

fn expand_env(input: &str) -> String {
    let mut text = input.trim().to_string();

    if text == "~" {
        return dirs::home_dir()
            .map(|home| home.to_string_lossy().to_string())
            .unwrap_or(text);
    }
    if let Some(rest) = text
        .strip_prefix("~\\")
        .or_else(|| text.strip_prefix("~/"))
    {
        let home = dirs::home_dir()
            .map(|home| home.to_string_lossy().to_string())
            .unwrap_or_default();
        text = format!("{home}\\{rest}");
    }

    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(current) = chars.next() {
        if current != '%' {
            out.push(current);
            continue;
        }
        let mut name = String::new();
        let mut closed = false;
        for next in chars.by_ref() {
            if next == '%' {
                closed = true;
                break;
            }
            name.push(next);
        }
        if !closed {
            out.push('%');
            out.push_str(&name);
            continue;
        }
        match std::env::var(&name) {
            Ok(value) => out.push_str(&value),
            Err(_) => {
                out.push('%');
                out.push_str(&name);
                out.push('%');
            }
        }
    }
    out
}

#[tauri::command]
pub async fn stat_entry(path: String) -> Result<EntryStat, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let metadata = std::fs::metadata(&path).map_err(|error| error.to_string())?;
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as i64);
        Ok(EntryStat {
            size: metadata.len(),
            modified,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn drives() -> Vec<DriveInfo> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
        use windows_sys::Win32::System::WindowsProgramming::{
            DRIVE_CDROM, DRIVE_FIXED, DRIVE_NO_ROOT_DIR, DRIVE_RAMDISK, DRIVE_REMOTE,
            DRIVE_REMOVABLE,
        };

        let mask = unsafe { GetLogicalDrives() };
        let mut drives = Vec::new();

        for index in 0..26u32 {
            if mask & (1 << index) == 0 {
                continue;
            }
            let letter = (b'A' + index as u8) as char;
            let root = format!("{letter}:\\");
            let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
            let drive_type = unsafe { GetDriveTypeW(wide.as_ptr()) };
            let kind = match drive_type {
                DRIVE_REMOVABLE => "removable",
                DRIVE_FIXED => "fixed",
                DRIVE_REMOTE => "network",
                DRIVE_CDROM => "cdrom",
                DRIVE_RAMDISK => "ram",
                DRIVE_NO_ROOT_DIR => continue,
                _ => "unknown",
            };
            drives.push(DriveInfo {
                name: root.clone(),
                path: root,
                kind: kind.to_string(),
            });
        }
        drives
    }
    #[cfg(not(windows))]
    {
        vec![DriveInfo {
            name: "/".to_string(),
            path: "/".to_string(),
            kind: "fixed".to_string(),
        }]
    }
}
