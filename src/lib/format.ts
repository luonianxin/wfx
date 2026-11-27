import type { EntryStat } from "@/types";

export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value >= 100 ? value.toFixed(0) : value.toFixed(1)} ${units[unit]}`;
}

export function formatTime(milliseconds: number | null): string {
  if (!milliseconds) return "";
  const date = new Date(milliseconds);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(
    date.getHours(),
  )}:${pad(date.getMinutes())}`;
}

export function formatDetail(isDir: boolean, stat: EntryStat | null): string {
  if (!stat) return "";
  const parts: string[] = [];
  if (!isDir) parts.push(formatSize(stat.size));
  const time = formatTime(stat.modified);
  if (time) parts.push(time);
  return parts.join(" · ");
}
