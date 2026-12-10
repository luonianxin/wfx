import { reactive } from "vue";
import type {
  ColumnState,
  DriveInfo,
  Entry,
  MenuState,
  OpenRequest,
  PathInfo,
  PromptState,
  Settings,
  ShellStatus,
} from "@/types";
import * as ipc from "@/lib/ipc";

export const store = reactive({
  ready: false,
  columns: [] as ColumnState[],
  active: 0,
  settings: null as Settings | null,
  settingsOpen: false,
  drives: [] as DriveInfo[],
  status: "",
  pathEditRequest: 0,
  hotkeyError: "",
  clipboard: null as { paths: string[]; cut: boolean } | null,
  prompt: null as PromptState | null,
  menu: null as MenuState | null,
  info: null as PathInfo | null,
  pendingDelete: null as Entry | null,
  shell: null as ShellStatus | null,
});

let requestSequence = 0;
let statusTimer: number | undefined;
let saveTimer: number | undefined;

export function flash(message: string) {
  store.status = message;
  window.clearTimeout(statusTimer);
  statusTimer = window.setTimeout(() => {
    store.status = "";
  }, 2600);
}

export function activeColumn(): ColumnState | undefined {
  return store.columns[store.active];
}

export function filteredEntries(column: ColumnState): Entry[] {
  const needle = column.filter.trim().toLowerCase();
  if (!needle) return column.entries;
  return column.entries.filter((entry) => entry.name.toLowerCase().startsWith(needle));
}

export function currentEntry(): Entry | null {
  const column = activeColumn();
  if (!column) return null;
  return filteredEntries(column)[column.selected] ?? null;
}

function makeColumn(path: string): ColumnState {
  return {
    path,
    entries: [],
    selected: -1,
    filter: "",
    loading: true,
    error: null,
    truncated: false,
    loadId: 0,
  };
}

function currentSettings(): Settings {
  return (
    store.settings ?? {
      hotkey: "Ctrl+Alt+Space",
      showHidden: false,
      includeFiles: true,
      hideOnBlur: false,
      lastDir: null,
      workspaceCommand: "",
    }
  );
}

function parentOf(path: string): string | null {
  const normalized = path.replace(/[\\/]+$/, "");
  if (/^[A-Za-z]:$/.test(normalized)) return null;
  if (/^\\\\[^\\]+\\([^\\]+)$/.test(normalized)) return null; // UNC share root
  const index = Math.max(normalized.lastIndexOf("\\"), normalized.lastIndexOf("/"));
  if (index < 0) return null;
  const parent = normalized.slice(0, index);
  if (!parent || /^\\\\[^\\]+$/.test(parent)) return null;
  return /^[A-Za-z]:$/.test(parent) ? `${parent}\\` : parent;
}

async function load(column: ColumnState, force = false, silent = false) {
  const id = ++requestSequence;
  column.loadId = id;
  if (!silent) {
    column.loading = true;
    column.error = null;
  }

  const settings = currentSettings();
  const previousName = filteredEntries(column)[column.selected]?.name ?? null;

  try {
    const listing = await ipc.listDir(
      column.path,
      settings.showHidden,
      settings.includeFiles,
      force,
    );
    if (column.loadId !== id) return;
    column.entries = listing.entries;
    column.truncated = listing.truncated;
    column.loading = false;

    const rows = filteredEntries(column);
    if (!rows.length) {
      column.selected = -1;
      return;
    }
    const previousIndex = previousName
      ? rows.findIndex((entry) => entry.name === previousName)
      : -1;
    column.selected = previousIndex >= 0 ? previousIndex : 0;
  } catch (error) {
    if (column.loadId !== id) return;
    if (silent) {
      if (!column.entries.length) column.loading = false;
      return;
    }
    column.entries = [];
    column.truncated = false;
    column.loading = false;
    column.error = String(error);
  }
}

async function pushColumn(index: number, path: string): Promise<ColumnState> {
  store.columns.splice(index, store.columns.length - index, makeColumn(path));
  const column = store.columns[index];
  await load(column);
  return column;
}

async function syncPreview(index: number) {
  const column = store.columns[index];
  if (!column) return;

  const entry = filteredEntries(column)[column.selected];
  const desired = entry?.isDir ? entry.path : null;
  const existing = store.columns[index + 1];

  if (!desired) {
    if (store.columns.length > index + 1) {
      store.columns.splice(index + 1);
    }
    return;
  }
  if (existing && existing.path === desired) return;

  await pushColumn(index + 1, desired);
}

export async function openPath(path: string) {
  store.active = 0;
  const column = await pushColumn(0, path);
  await syncPreview(0);
  remember(column.path);
}

export async function openPathAndSelect(input: string, selectPath?: string | null) {
  const target = await ipc.openTarget(input);
  await openPath(target.path);
  const wanted = selectPath ?? target.select;
  if (!wanted) return;
  const column = store.columns[0];
  if (!column) return;
  const needle = wanted.toLowerCase();
  const index = column.entries.findIndex(
    (entry) => entry.path.toLowerCase() === needle || entry.name.toLowerCase() === needle,
  );
  if (index >= 0) await select(index);
}

export async function openFromShell(request: OpenRequest) {
  try {
    if (request.path) {
      await openPathAndSelect(request.path, request.select);
      return;
    }
    if (request.shellOpen) {
      const home = await ipc.resolvePath("~").catch(() => null);
      const fallback = store.settings?.lastDir ?? home;
      if (fallback) await openPath(fallback);
    }
  } catch (error) {
    flash(String(error));
  }
}

export async function select(index: number) {
  const column = activeColumn();
  if (!column) return;
  const rows = filteredEntries(column);
  if (!rows.length) return;
  column.selected = Math.max(0, Math.min(index, rows.length - 1));
  await syncPreview(store.active);
}

export function move(delta: number) {
  const column = activeColumn();
  if (!column) return;
  const rows = filteredEntries(column);
  if (!rows.length) return;
  const next = column.selected < 0 ? 0 : column.selected + delta;
  void select(Math.max(0, Math.min(next, rows.length - 1)));
}

export function moveToEdge(edge: "start" | "end") {
  const column = activeColumn();
  if (!column) return;
  const rows = filteredEntries(column);
  if (!rows.length) return;
  void select(edge === "start" ? 0 : rows.length - 1);
}

export async function focusColumn(index: number, entryIndex?: number) {
  const column = store.columns[index];
  if (!column) return;
  store.active = index;
  if (typeof entryIndex === "number") {
    const rows = filteredEntries(column);
    if (rows.length) {
      column.selected = Math.max(0, Math.min(entryIndex, rows.length - 1));
    }
  }
  store.columns.splice(index + 1);
  await syncPreview(index);
}

export async function activateEntry(columnIndex: number, entryIndex: number) {
  await focusColumn(columnIndex, entryIndex);
  await descend();
}

export async function descend() {
  const column = activeColumn();
  if (!column) return;
  const entry = filteredEntries(column)[column.selected];
  if (!entry) return;

  if (!entry.isDir) {
    await openSelected(entry);
    return;
  }

  await syncPreview(store.active);
  const child = store.columns[store.active + 1];
  if (!child) return;

  store.active += 1;
  const rows = filteredEntries(child);
  child.selected = rows.length ? 0 : -1;
  await syncPreview(store.active);
}

export async function ascend() {
  if (store.active > 0) {
    store.active -= 1;
    store.columns.splice(store.active + 1);
    return;
  }
  const root = store.columns[0];
  if (!root) return;
  const parent = parentOf(root.path);
  if (!parent) return;
  await openPath(parent);
}

export async function refresh(options: { silent?: boolean; flash?: boolean } = {}) {
  if (!store.columns.length) return;
  const columns = [...store.columns];
  await Promise.all(columns.map((column) => load(column, true, options.silent)));
  await syncPreview(store.active);
  if (options.flash !== false && !options.silent) flash("已刷新");
}

export async function refreshVisible() {
  await refresh({ silent: true });
}

export async function loadShellStatus() {
  try {
    store.shell = await ipc.shellStatus();
  } catch (error) {
    flash(String(error));
  }
}

export async function enableShellIntegration() {
  store.shell = await ipc.enableShell();
  flash("已接管默认文件夹打开");
}

export async function disableShellIntegration() {
  store.shell = await ipc.disableShell();
  flash("已恢复 Windows 资源管理器");
}

export async function repairShellIntegration() {
  store.shell = await ipc.repairShell();
  flash("已修复入口路径");
}

export async function reloadActive(selectName?: string) {
  const column = activeColumn();
  if (!column) return;
  await load(column);
  if (selectName) {
    const rows = filteredEntries(column);
    const index = rows.findIndex(
      (entry) => entry.name.toLowerCase() === selectName.toLowerCase(),
    );
    if (index >= 0) column.selected = index;
  }
  await syncPreview(store.active);
}

function baseName(path: string): string {
  const normalized = path.replace(/[\\/]+$/, "");
  const index = Math.max(normalized.lastIndexOf("\\"), normalized.lastIndexOf("/"));
  return index >= 0 ? normalized.slice(index + 1) : normalized;
}

export function openContextMenu(x: number, y: number, entry: Entry | null) {
  store.menu = { x, y, path: entry?.path ?? null, isDir: entry?.isDir ?? false };
}

export function closeContextMenu() {
  store.menu = null;
}

export function beginCreate(kind: "folder" | "file") {
  const column = activeColumn();
  if (!column) return;
  store.menu = null;
  store.prompt = {
    mode: kind,
    title: kind === "folder" ? "新建文件夹" : "新建文件",
    label: "名称",
    value: kind === "folder" ? "新建文件夹" : "新建文本文档.txt",
    parent: column.path,
  };
}

export function beginRename() {
  const entry = currentEntry();
  if (!entry) return;
  store.menu = null;
  store.prompt = {
    mode: "rename",
    title: "重命名",
    label: "新名称",
    value: entry.name,
    target: entry.path,
  };
}

export async function submitPrompt(value: string) {
  const prompt = store.prompt;
  if (!prompt) return;

  if (prompt.mode === "rename") {
    const newPath = await ipc.renameEntry(prompt.target ?? "", value);
    store.prompt = null;
    await reloadActive(baseName(newPath));
    flash("已重命名");
    return;
  }

  const created = await ipc.createEntry(
    prompt.parent ?? "",
    value,
    prompt.mode === "folder",
  );
  store.prompt = null;
  await reloadActive(baseName(created));
  flash(prompt.mode === "folder" ? "已新建文件夹" : "已新建文件");
}

export async function copySelection(cut: boolean) {
  const entry = currentEntry();
  if (!entry) return;
  store.clipboard = { paths: [entry.path], cut };
  try {
    await ipc.setFileClipboard([entry.path], cut);
    flash(cut ? `已剪切：${entry.name}` : `已复制：${entry.name}`);
  } catch (error) {
    flash(`已复制到应用内，但系统剪贴板写入失败：${error}`);
  }
}

export async function paste(dest?: string) {
  const target = dest ?? activeColumn()?.path;
  if (!target) return;

  let clip = store.clipboard;
  try {
    const system = await ipc.getFileClipboard();
    if (system && system.paths.length) clip = system;
  } catch {
    // A locked clipboard should not block the in-app fallback.
  }
  if (!clip || !clip.paths.length) return;

  try {
    await ipc.transferEntries(clip.paths, target, clip.cut);
    if (clip.cut) {
      store.clipboard = null;
      await ipc.clearFileClipboard().catch(() => undefined);
    }
    await reloadActive();
    flash(clip.cut ? "已移动" : "已粘贴");
  } catch (error) {
    flash(String(error));
  }
}

export async function showProperties() {
  const entry = currentEntry();
  if (!entry) return;
  store.menu = null;
  try {
    store.info = await ipc.pathInfo(entry.path);
  } catch (error) {
    flash(String(error));
  }
}

export function requestDelete() {
  const entry = currentEntry();
  if (!entry) return;
  store.menu = null;
  store.pendingDelete = entry;
}

export function cancelDelete() {
  store.pendingDelete = null;
}

export async function confirmDelete() {
  const entry = store.pendingDelete;
  if (!entry) return;
  store.pendingDelete = null;
  try {
    await ipc.deleteEntry(entry.path);
    await reloadActive();
    flash(`已移到回收站：${entry.name}`);
  } catch (error) {
    flash(String(error));
  }
}

export function closeInfo() {
  store.info = null;
}

export async function openSystemProperties() {
  const info = store.info;
  if (!info) return;
  try {
    await ipc.showProperties(info.path);
  } catch (error) {
    flash(String(error));
  }
}

export async function setFilter(text: string) {
  const column = activeColumn();
  if (!column) return;
  column.filter = text;
  const rows = filteredEntries(column);
  column.selected = rows.length ? 0 : -1;
  await syncPreview(store.active);
}

export function appendFilter(character: string) {
  const column = activeColumn();
  if (!column) return;
  void setFilter(column.filter + character);
}

export function trimFilter() {
  const column = activeColumn();
  if (!column || !column.filter) return false;
  void setFilter(column.filter.slice(0, -1));
  return true;
}

export async function toggleHidden() {
  if (!store.settings) return;
  store.settings.showHidden = !store.settings.showHidden;
  await ipc.setSettings(store.settings).catch(() => undefined);
  const rootPath = store.columns[0]?.path;
  if (rootPath) await openPath(rootPath);
  flash(store.settings.showHidden ? "显示隐藏文件" : "隐藏隐藏文件");
}

export async function copyCurrent() {
  const entry = currentEntry();
  if (!entry) return;
  try {
    await ipc.copyPath(entry.path);
    flash(`已复制：${entry.path}`);
  } catch (error) {
    flash(String(error));
  }
}

export async function revealCurrent() {
  const entry = currentEntry();
  if (!entry) return;
  try {
    await ipc.revealPath(entry.path);
    flash("已在资源管理器中定位");
  } catch (error) {
    flash(String(error));
  }
}

export async function openCurrent() {
  const entry = currentEntry();
  if (!entry) return;
  await openSelected(entry);
}

async function openSelected(entry: Entry) {
  try {
    await ipc.openEntry(entry.path);
    flash(`已打开：${entry.name}`);
  } catch (error) {
    flash(String(error));
  }
}

export async function runWorkspace() {
  const entry = currentEntry();
  if (!entry) return;
  try {
    await ipc.runWorkspaceCommand(entry.path);
    flash("已启动工作区命令");
  } catch (error) {
    flash(String(error));
  }
}

export async function openTerminalHere(
  kind: "cmd" | "powershell" | "git-bash" = "cmd",
  targetPath?: string,
) {
  const entry = currentEntry();
  const path = targetPath ?? (entry?.isDir ? entry.path : activeColumn()?.path);
  if (!path) return;
  try {
    await ipc.openTerminal(path, kind);
    flash(
      kind === "cmd"
        ? "已打开命令提示符"
        : kind === "git-bash"
          ? "已打开 Git Bash"
          : "已打开 PowerShell",
    );
  } catch (error) {
    flash(String(error));
  }
}

export async function gotoCrumb(path: string) {
  await openPath(path);
}

export function breadcrumbs(): { label: string; path: string }[] {
  const column = activeColumn();
  if (!column) return [];

  const normalized = column.path.replace(/\//g, "\\");
  const crumbs: { label: string; path: string }[] = [];

  if (normalized.startsWith("\\\\")) {
    const parts = normalized.slice(2).split("\\").filter(Boolean);
    if (parts.length < 2) return [];
    const root = `\\\\${parts[0]}\\${parts[1]}`;
    crumbs.push({ label: root, path: root });
    let prefix = root;
    for (const segment of parts.slice(2)) {
      prefix = `${prefix}\\${segment}`;
      crumbs.push({ label: segment, path: prefix });
    }
    return crumbs;
  }

  const drive = normalized.match(/^([A-Za-z]:)/);

  if (drive) {
    crumbs.push({ label: drive[1], path: `${drive[1]}\\` });
    let prefix = `${drive[1]}\\`;
    const rest = normalized.slice(drive[1].length).replace(/^\\+/, "");
    for (const segment of rest.split("\\").filter(Boolean)) {
      prefix = prefix.endsWith("\\") ? `${prefix}${segment}` : `${prefix}\\${segment}`;
      crumbs.push({ label: segment, path: prefix });
    }
    return crumbs;
  }

  let prefix = "";
  for (const segment of normalized.split("\\").filter(Boolean)) {
    prefix = prefix ? `${prefix}\\${segment}` : `\\${segment}`;
    crumbs.push({ label: segment, path: prefix });
  }
  return crumbs;
}

export function remember(path: string) {
  if (!store.settings) return;
  store.settings.lastDir = path;
  window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(() => {
    if (store.settings) void ipc.setSettings(store.settings).catch(() => undefined);
  }, 800);
}

export async function saveSettings(next: Settings) {
  const rootPath = store.columns[0]?.path ?? null;
  const needsReload =
    store.settings?.includeFiles !== next.includeFiles ||
    store.settings?.showHidden !== next.showHidden;
  await ipc.setSettings(next);
  store.settings = next;
  if (needsReload && rootPath) {
    await openPath(rootPath);
  }
}

export async function init() {
  store.settings = await ipc.getSettings();
  store.drives = await ipc.getDrives();
  void loadShellStatus();

  const pending = await ipc.takePendingOpen().catch(() => null);
  if (pending?.path) {
    try {
      await openPathAndSelect(pending.path, pending.select);
      store.ready = true;
      return;
    } catch (error) {
      flash(String(error));
    }
  }

  const candidates: string[] = [];
  if (store.settings.lastDir) candidates.push(store.settings.lastDir);
  const home = await ipc.resolvePath("~").catch(() => null);
  if (home) candidates.push(home);
  for (const drive of store.drives) candidates.push(drive.path);
  candidates.push("C:\\");

  for (const candidate of candidates) {
    await openPath(candidate);
    if (!store.columns[0]?.error) {
      store.ready = true;
      return;
    }
  }

  store.ready = true;
}
