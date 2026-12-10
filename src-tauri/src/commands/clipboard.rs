use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use serde::Serialize;
use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
};
use windows_sys::Win32::System::Ole::{CF_HDROP, DROPEFFECT_COPY, DROPEFFECT_MOVE};
use windows_sys::Win32::UI::Shell::{DragQueryFileW, DROPFILES};

const PREFERRED_EFFECT: &str = "Preferred DropEffect";
const MAX_PATHS: u32 = 4096;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardFiles {
    pub paths: Vec<String>,
    pub cut: bool,
}

#[tauri::command]
pub async fn set_file_clipboard(paths: Vec<String>, cut: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || write_files(&paths, cut))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_file_clipboard() -> Result<Option<ClipboardFiles>, String> {
    tauri::async_runtime::spawn_blocking(read_files)
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn clear_file_clipboard() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(clear).await.map_err(|error| error.to_string())?
}

struct ClipboardGuard;

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

fn open_clipboard() -> Result<ClipboardGuard, String> {
    for _ in 0..8 {
        if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
            return Ok(ClipboardGuard);
        }
        sleep(Duration::from_millis(25));
    }
    Err("无法打开系统剪贴板，可能被其他程序占用".to_string())
}

struct GlobalGuard(HGLOBAL);

impl GlobalGuard {
    fn forget(mut self) {
        self.0 = std::ptr::null_mut();
    }
}

impl Drop for GlobalGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { GlobalFree(self.0) };
        }
    }
}

fn alloc_global(size: usize) -> Result<GlobalGuard, String> {
    let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE, size) };
    if handle.is_null() {
        return Err("分配剪贴板内存失败".to_string());
    }
    Ok(GlobalGuard(handle))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn dropfiles_buffer(paths: &[String]) -> Result<Vec<u8>, String> {
    let mut list: Vec<u16> = Vec::new();
    for path in paths {
        list.extend(OsStr::new(path).encode_wide());
        list.push(0);
    }
    if list.is_empty() {
        return Err("没有可复制的路径".to_string());
    }
    list.push(0);

    let header = std::mem::size_of::<DROPFILES>();
    let mut bytes = vec![0u8; header + list.len() * 2];
    unsafe {
        let dropfiles = bytes.as_mut_ptr() as *mut DROPFILES;
        (*dropfiles).pFiles = header as u32;
        (*dropfiles).fWide = 1;
        std::ptr::copy_nonoverlapping(
            list.as_ptr() as *const u8,
            bytes.as_mut_ptr().add(header),
            list.len() * 2,
        );
    }
    Ok(bytes)
}

fn write_files(paths: &[String], cut: bool) -> Result<(), String> {
    let paths: Vec<String> = paths
        .iter()
        .map(|path| path.trim().to_string())
        .filter(|path| !path.is_empty())
        .collect();
    if paths.is_empty() {
        return Err("没有可复制的路径".to_string());
    }
    for path in &paths {
        if !PathBuf::from(path).is_absolute() {
            return Err(format!("剪贴板路径必须是绝对路径：{path}"));
        }
    }

    let bytes = dropfiles_buffer(&paths)?;
    let hdrop = alloc_global(bytes.len())?;
    unsafe {
        let target = GlobalLock(hdrop.0) as *mut u8;
        if target.is_null() {
            return Err("锁定剪贴板内存失败".to_string());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target, bytes.len());
        let _ = GlobalUnlock(hdrop.0);
    }

    let _clipboard = open_clipboard()?;
    unsafe {
        if EmptyClipboard() == 0 {
            return Err("清空系统剪贴板失败".to_string());
        }
        if SetClipboardData(CF_HDROP as u32, hdrop.0).is_null() {
            return Err("写入文件剪贴板失败".to_string());
        }
        hdrop.forget();
    }

    write_preferred_effect(cut)
}

fn write_preferred_effect(cut: bool) -> Result<(), String> {
    let format = unsafe { RegisterClipboardFormatW(wide(PREFERRED_EFFECT).as_ptr()) };
    if format == 0 {
        return Err("注册剪贴板格式失败".to_string());
    }

    let effect = alloc_global(std::mem::size_of::<u32>())?;
    unsafe {
        let target = GlobalLock(effect.0) as *mut u32;
        if target.is_null() {
            return Err("锁定剪贴板内存失败".to_string());
        }
        *target = if cut { DROPEFFECT_MOVE } else { DROPEFFECT_COPY };
        let _ = GlobalUnlock(effect.0);
        if SetClipboardData(format, effect.0).is_null() {
            return Err("写入剪贴板复制/移动标记失败".to_string());
        }
        effect.forget();
    }
    Ok(())
}

fn read_files() -> Result<Option<ClipboardFiles>, String> {
    let _clipboard = open_clipboard()?;
    unsafe {
        let handle = GetClipboardData(CF_HDROP as u32);
        if handle.is_null() {
            return Ok(None);
        }
        let count = DragQueryFileW(handle, u32::MAX, std::ptr::null_mut(), 0);
        if count == 0 {
            return Ok(None);
        }

        let mut paths = Vec::new();
        for index in 0..count.min(MAX_PATHS) {
            let length = DragQueryFileW(handle, index, std::ptr::null_mut(), 0);
            if length == 0 {
                continue;
            }
            let mut buffer = vec![0u16; length as usize + 1];
            let written =
                DragQueryFileW(handle, index, buffer.as_mut_ptr(), buffer.len() as u32);
            if written == 0 {
                continue;
            }
            buffer.truncate(written as usize);
            let path = String::from_utf16_lossy(&buffer);
            if !path.is_empty() && PathBuf::from(&path).is_absolute() {
                paths.push(path);
            }
        }

        if paths.is_empty() {
            return Ok(None);
        }
        Ok(Some(ClipboardFiles {
            paths,
            cut: read_preferred_effect(),
        }))
    }
}

fn read_preferred_effect() -> bool {
    let format = unsafe { RegisterClipboardFormatW(wide(PREFERRED_EFFECT).as_ptr()) };
    if format == 0 {
        return false;
    }
    unsafe {
        let handle = GetClipboardData(format);
        if handle.is_null() {
            return false;
        }
        let target = GlobalLock(handle) as *const u32;
        if target.is_null() {
            return false;
        }
        let effect = *target;
        let _ = GlobalUnlock(handle);
        effect & DROPEFFECT_MOVE != 0
    }
}

fn clear() -> Result<(), String> {
    let _clipboard = open_clipboard()?;
    if unsafe { EmptyClipboard() } == 0 {
        return Err("清空系统剪贴板失败".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropfiles_buffer_contains_a_wide_double_null_terminated_list() {
        let paths = vec![r"C:\中文 目录".to_string(), r"D:\a".to_string()];
        let bytes = dropfiles_buffer(&paths).unwrap();
        let header = std::mem::size_of::<DROPFILES>();
        assert!(bytes.len() > header + 2);

        let dropfiles = unsafe { std::ptr::read_unaligned(bytes.as_ptr() as *const DROPFILES) };
        let p_files = dropfiles.pFiles;
        let f_wide = dropfiles.fWide;
        assert_eq!(p_files as usize, header);
        assert_eq!(f_wide, 1);

        let actual: Vec<u16> = bytes[header..]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let mut expected: Vec<u16> = Vec::new();
        for path in &paths {
            expected.extend(OsStr::new(path).encode_wide());
            expected.push(0);
        }
        expected.push(0);
        assert_eq!(actual, expected);
    }

    #[test]
    fn an_empty_path_list_is_rejected() {
        assert!(dropfiles_buffer(&[]).is_err());
    }

    #[test]
    #[ignore = "writes to the real Windows clipboard"]
    fn clipboard_round_trip() {
        let path = std::env::temp_dir().join(format!(
            "wfx-clipboard-{}.txt",
            std::process::id()
        ));
        std::fs::write(&path, b"wfx").unwrap();
        let text = path.to_string_lossy().to_string();

        write_files(&[text.clone()], false).unwrap();
        let copied = read_files().unwrap().unwrap();
        assert_eq!(copied.paths, vec![text.clone()]);
        assert!(!copied.cut);

        write_files(&[text.clone()], true).unwrap();
        let cut = read_files().unwrap().unwrap();
        assert_eq!(cut.paths, vec![text]);
        assert!(cut.cut);

        clear().unwrap();
        let _ = std::fs::remove_file(path);
    }
}
