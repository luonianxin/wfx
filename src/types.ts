export interface Entry {
  name: string;
  path: string;
  isDir: boolean;
  isHidden: boolean;
}

export interface DirListing {
  path: string;
  parent: string | null;
  entries: Entry[];
  truncated: boolean;
}

export interface EntryStat {
  size: number;
  modified: number | null;
}

export interface DriveInfo {
  name: string;
  path: string;
  kind: string;
}

export type ShellState = "disabled" | "enabled" | "needsRepair" | "conflict";

export interface ShellStatus {
  state: ShellState;
  enabled: boolean;
  registeredExe: string | null;
  conflicts: string[];
  message: string | null;
}

export interface OpenRequest {
  path: string | null;
  select: string | null;
  shellOpen: boolean;
}

export interface OpenTarget {
  path: string;
  select: string | null;
}

export interface ClipboardFiles {
  paths: string[];
  cut: boolean;
}

export interface Settings {
  hotkey: string;
  showHidden: boolean;
  includeFiles: boolean;
  hideOnBlur: boolean;
  lastDir: string | null;
  workspaceCommand: string;
}

export interface ColumnState {
  path: string;
  entries: Entry[];
  selected: number;
  filter: string;
  loading: boolean;
  error: string | null;
  truncated: boolean;
  loadId: number;
}

export type PromptMode = "folder" | "file" | "rename";

export interface PromptState {
  mode: PromptMode;
  title: string;
  label: string;
  value: string;
  parent?: string;
  target?: string;
}

export interface MenuState {
  x: number;
  y: number;
  path: string | null;
  isDir: boolean;
}

export interface PathInfo {
  name: string;
  path: string;
  isDir: boolean;
  size: number;
  created: number | null;
  modified: number | null;
  accessed: number | null;
  readonly: boolean;
  hidden: boolean;
  system: boolean;
  archive: boolean;
}
