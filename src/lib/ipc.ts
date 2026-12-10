import { invoke } from "@tauri-apps/api/core";
import type {
  ClipboardFiles,
  DirListing,
  DriveInfo,
  EntryStat,
  OpenRequest,
  OpenTarget,
  PathInfo,
  Settings,
  ShellStatus,
} from "@/types";

export const listDir = (
  path: string,
  includeHidden: boolean,
  includeFiles: boolean,
  force = false,
) => invoke<DirListing>("list_dir", { path, includeHidden, includeFiles, force });

export const getDrives = () => invoke<DriveInfo[]>("drives");

export const resolvePath = (input: string, base?: string) =>
  invoke<string>("resolve_path", { input, base: base ?? null });

export const openTarget = (input: string) => invoke<OpenTarget>("open_target", { input });

export const statEntry = (path: string) => invoke<EntryStat>("stat_entry", { path });

export const openEntry = (path: string) => invoke<void>("open_entry", { path });

export const revealPath = (path: string) => invoke<void>("reveal", { path });

export const copyPath = (text: string) => invoke<void>("copy_path", { text });

export const runWorkspaceCommand = (path: string) =>
  invoke<void>("run_workspace_command", { path });

export const openTerminal = (
  path: string,
  kind: "cmd" | "powershell" | "git-bash" | "wt" = "cmd",
) => invoke<void>("open_terminal", { path, kind });

export const createEntry = (parent: string, name: string, isDir: boolean) =>
  invoke<string>("create_entry", { parent, name, isDir });

export const renameEntry = (path: string, newName: string) =>
  invoke<string>("rename_entry", { path, newName });

export const transferEntries = (paths: string[], dest: string, cut: boolean) =>
  invoke<void>("transfer_entries", { paths, dest, cut });

export const deleteEntry = (path: string) => invoke<void>("delete_entry", { path });

export const showProperties = (path: string) => invoke<void>("show_properties", { path });

export const pathInfo = (path: string) => invoke<PathInfo>("path_info", { path });

export const getSettings = () => invoke<Settings>("get_settings");

export const setSettings = (settings: Settings) => invoke<void>("set_settings", { settings });

export const hotkeyStatus = () => invoke<string | null>("hotkey_status");

export const shellStatus = () => invoke<ShellStatus>("shell_status");

export const enableShell = () => invoke<ShellStatus>("enable_shell_integration");

export const disableShell = () => invoke<ShellStatus>("disable_shell_integration");

export const repairShell = () => invoke<ShellStatus>("repair_shell_integration");

export const takePendingOpen = () => invoke<OpenRequest | null>("take_pending_open");

export const setFileClipboard = (paths: string[], cut: boolean) =>
  invoke<void>("set_file_clipboard", { paths, cut });

export const getFileClipboard = () => invoke<ClipboardFiles | null>("get_file_clipboard");

export const clearFileClipboard = () => invoke<void>("clear_file_clipboard");

export const winReady = () => invoke<void>("win_ready");

export const winHide = () => invoke<void>("win_hide");

export const winToggle = () => invoke<void>("win_toggle");
