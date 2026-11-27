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
