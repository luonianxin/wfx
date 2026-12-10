use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::state::AppState;

fn invalidate(state: &tauri::State<'_, AppState>) {
    if let Ok(mut cache) = state.cache.lock() {
        cache.clear();
    }
}

const INVALID: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

fn validate_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("名称不能为空".to_string());
    }
    if name == "." || name == ".." {
        return Err("名称无效".to_string());
    }
    if name
        .chars()
        .any(|character| INVALID.contains(&character) || character.is_control())
    {
        return Err("名称不能包含 \\ / : * ? \" < > |".to_string());
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err("名称不能以空格或点结尾".to_string());
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        return Err("这是 Windows 保留名称".to_string());
    }
    Ok(name.to_string())
}

#[tauri::command]
pub fn create_entry(
    state: tauri::State<'_, AppState>,
    parent: String,
    name: String,
    is_dir: bool,
) -> Result<String, String> {
    let created = create_blocking(&parent, &name, is_dir)?;
    invalidate(&state);
    Ok(created)
}

fn create_blocking(parent: &str, name: &str, is_dir: bool) -> Result<String, String> {
    let name = validate_name(name)?;
    let parent = PathBuf::from(parent);
    if !parent.is_dir() {
        return Err(format!("目录不存在：{}", parent.display()));
    }

    let target = parent.join(&name);
    if target.exists() {
        return Err(format!("已存在同名项：{name}"));
    }

    if is_dir {
        fs::create_dir(&target).map_err(|error| error.to_string())?;
    } else {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|error| error.to_string())?;
    }

    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
pub fn rename_entry(
    state: tauri::State<'_, AppState>,
    path: String,
    new_name: String,
) -> Result<String, String> {
    let renamed = rename_blocking(&path, &new_name)?;
    invalidate(&state);
    Ok(renamed)
}

fn rename_blocking(path: &str, new_name: &str) -> Result<String, String> {
    let name = validate_name(new_name)?;
    let source = PathBuf::from(path);
    if !source.exists() {
        return Err("源路径不存在".to_string());
    }

    let parent = source
        .parent()
        .ok_or_else(|| "无法重命名该路径".to_string())?;
    let target = parent.join(&name);

    if target == source {
        return Ok(target.to_string_lossy().to_string());
    }

    let case_only = target.exists()
        && target
            .to_string_lossy()
            .eq_ignore_ascii_case(&source.to_string_lossy());
    if target.exists() && !case_only {
        return Err(format!("已存在同名项：{name}"));
    }

    fs::rename(&source, &target)
        .map_err(|error| format!("无法重命名 {}：{error}", source.display()))?;
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn transfer_entries(
    state: tauri::State<'_, AppState>,
    paths: Vec<String>,
    dest: String,
    cut: bool,
) -> Result<(), String> {
    let result = tauri::async_runtime::spawn_blocking(move || transfer_blocking(paths, dest, cut))
        .await
        .map_err(|error| error.to_string())?;

    if result.is_ok() {
        invalidate(&state);
    }
    result
}

fn transfer_blocking(paths: Vec<String>, dest: String, cut: bool) -> Result<(), String> {
    let dest_dir = PathBuf::from(&dest);
    if !dest_dir.is_dir() {
        return Err(format!("目标目录不存在：{dest}"));
    }
    if paths.is_empty() {
        return Err("没有可粘贴的内容".to_string());
    }

    // Validate every item before touching the filesystem, so one bad item
    // cannot leave the destination half-populated.
    for raw in &paths {
        let source = PathBuf::from(raw);
        if !source.exists() {
            return Err(format!("源不存在：{raw}"));
        }
        let Some(name) = source.file_name() else {
            return Err(format!("无效路径：{raw}"));
        };
        let target = dest_dir.join(name);
        if target.exists() {
            return Err(format!("目标已存在：{}", target.display()));
        }
        if dest_dir.starts_with(&source) {
            return Err(format!("不能把 {} 放进它自己里面", source.display()));
        }
    }

    for raw in paths {
        let source = PathBuf::from(&raw);
        let name = source
            .file_name()
            .ok_or_else(|| format!("无效路径：{raw}"))?;
        let target = dest_dir.join(name);
        if cut {
            move_entry(&source, &target)?;
        } else {
            copy_entry(&source, &target)?;
        }
    }

    Ok(())
}

fn move_entry(source: &Path, target: &Path) -> Result<(), String> {
    // A same-volume rename is atomic and fast; only fall back to copy-then-delete
    // when the rename itself fails (for example across volumes).
    if fs::rename(source, target).is_ok() {
        return Ok(());
    }
    copy_entry(source, target)?;
    remove_entry(source)
}

fn remove_entry(path: &Path) -> Result<(), String> {
    let result = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    result.map_err(|error| error.to_string())
}

fn copy_entry(source: &Path, target: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(source).map_err(|error| error.to_string())?;

    if is_reparse_point(&metadata) {
        return Err(format!(
            "暂不支持复制符号链接或目录联接：{}",
            source.display()
        ));
    }

    if metadata.is_dir() {
        fs::create_dir(target).map_err(|error| error.to_string())?;
        for entry in fs::read_dir(source).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            copy_entry(&entry.path(), &target.join(entry.file_name()))?;
        }
        return Ok(());
    }

    fs::copy(source, target)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(windows)]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // FILE_ATTRIBUTE_REPARSE_POINT covers symlinks, junctions and mount points,
    // which would otherwise let a recursive copy walk in circles.
    metadata.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathInfo {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub created: Option<i64>,
    pub modified: Option<i64>,
    pub accessed: Option<i64>,
    pub readonly: bool,
    pub hidden: bool,
    pub system: bool,
    pub archive: bool,
}

fn to_millis(time: std::io::Result<SystemTime>) -> Option<i64> {
    time.ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
}

#[tauri::command]
pub async fn delete_entry(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || delete_blocking(&path))
        .await
        .map_err(|error| error.to_string())??;
    invalidate(&state);
    Ok(())
}

fn delete_blocking(path: &str) -> Result<(), String> {
    let target = PathBuf::from(path);
    validate_deletable(&target)?;
    trash::delete(&target).map_err(|error| error.to_string())
}

fn validate_deletable(target: &Path) -> Result<(), String> {
    if !target.exists() {
        return Err("路径不存在".to_string());
    }
    if target.parent().is_none() || target.file_name().is_none() {
        return Err("不能删除驱动器根目录".to_string());
    }
    Ok(())
}

#[tauri::command]
pub fn path_info(path: String) -> Result<PathInfo, String> {
    let target = PathBuf::from(&path);
    let metadata = fs::symlink_metadata(&target).map_err(|error| error.to_string())?;
    let is_dir = metadata.is_dir();
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| target.to_string_lossy().to_string());

    let attributes = {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            metadata.file_attributes()
        }
        #[cfg(not(windows))]
        {
            0u32
        }
    };

    Ok(PathInfo {
        name,
        path: target.to_string_lossy().to_string(),
        is_dir,
        size: if is_dir { 0 } else { metadata.len() },
        created: to_millis(metadata.created()),
        modified: to_millis(metadata.modified()),
        accessed: to_millis(metadata.accessed()),
        readonly: metadata.permissions().readonly(),
        hidden: attributes & 0x2 != 0,
        system: attributes & 0x4 != 0,
        archive: attributes & 0x20 != 0,
    })
}

#[tauri::command]
pub fn show_properties(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::{
            ShellExecuteExW, SEE_MASK_INVOKEIDLIST, SHELLEXECUTEINFOW,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW;

        fn wide(text: &str) -> Vec<u16> {
            std::ffi::OsStr::new(text)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect()
        }

        let verb = wide("properties");
        let file = wide(&path);
        let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_INVOKEIDLIST;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.nShow = SW_SHOW;

        let ok = unsafe { ShellExecuteExW(&mut info) };
        if ok == 0 {
            return Err("无法打开属性窗口".to_string());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("仅支持 Windows".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wfx-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rejects_invalid_names() {
        assert!(validate_name("normal.txt").is_ok());
        assert!(validate_name("   ").is_err());
        assert!(validate_name("a/b").is_err());
        assert!(validate_name("a?b").is_err());
        assert!(validate_name("trailing.").is_err());
        assert!(validate_name("CON").is_err());
        assert!(validate_name("con.txt").is_err());
    }

    #[test]
    fn refuses_to_delete_missing_or_root_paths() {
        assert!(validate_deletable(Path::new("C:\\")).is_err());
        assert!(validate_deletable(Path::new("__wfx_missing__")).is_err());

        let root = scratch("delete");
        let file = create_blocking(&root.to_string_lossy(), "note.txt", false).unwrap();
        assert!(validate_deletable(Path::new(&file)).is_ok());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn creates_renames_and_copies() {
        let root = scratch("ops");
        let root_text = root.to_string_lossy().to_string();

        let folder = create_blocking(&root_text, "alpha", true).unwrap();
        assert!(Path::new(&folder).is_dir());
        let file = create_blocking(&root_text, "note.txt", false).unwrap();
        assert!(Path::new(&file).is_file());

        let renamed = rename_blocking(&folder, "beta").unwrap();
        assert!(!Path::new(&folder).exists());
        assert!(Path::new(&renamed).is_dir());

        let dest = root.join("dest");
        fs::create_dir(&dest).unwrap();
        transfer_blocking(vec![renamed.clone()], dest.to_string_lossy().to_string(), false)
            .unwrap();
        assert!(dest.join("beta").is_dir());
        assert!(Path::new(&renamed).is_dir(), "copy must leave the source in place");

        assert!(
            transfer_blocking(vec![renamed.clone()], dest.to_string_lossy().to_string(), true)
                .is_err()
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn moves_entries_and_refuses_self_nesting() {
        let root = scratch("move");
        let root_text = root.to_string_lossy().to_string();
        let folder = create_blocking(&root_text, "alpha", true).unwrap();
        let dest = root.join("dest");
        fs::create_dir(&dest).unwrap();

        transfer_blocking(vec![folder.clone()], dest.to_string_lossy().to_string(), true).unwrap();
        assert!(!Path::new(&folder).exists());
        assert!(dest.join("alpha").is_dir());

        let nested = dest.join("alpha");
        assert!(
            transfer_blocking(
                vec![nested.to_string_lossy().to_string()],
                nested.join("deeper").to_string_lossy().to_string(),
                true,
            )
            .is_err()
        );

        let _ = fs::remove_dir_all(&root);
    }
}
