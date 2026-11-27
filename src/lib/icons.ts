import type { Entry } from "@/types";

const IMAGES = new Set(["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico", "avif", "tif", "tiff"]);
const CODE = new Set([
  "ts", "tsx", "js", "jsx", "mjs", "cjs", "rs", "go", "py", "java", "kt", "kts", "c", "cc", "cpp",
  "h", "hpp", "cs", "php", "rb", "swift", "lua", "sh", "ps1", "bat", "cmd", "json", "yaml", "yml",
  "toml", "xml", "html", "htm", "css", "scss", "less", "vue", "svelte", "sql",
]);
const DOCUMENTS = new Set(["md", "txt", "log", "rst", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "csv"]);
const ARCHIVES = new Set(["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso", "vhd", "vhdx", "img"]);
const AUDIO = new Set(["mp3", "wav", "flac", "ogg", "m4a", "aac", "wma"]);
const VIDEO = new Set(["mp4", "mkv", "avi", "mov", "webm", "wmv", "flv"]);

export function iconFor(entry: Entry): string {
  if (entry.isDir) return "folder";
  const extension = entry.name.includes(".")
    ? entry.name.split(".").pop()?.toLowerCase() ?? ""
    : "";
  if (IMAGES.has(extension)) return "file-image";
  if (CODE.has(extension)) return "file-code";
  if (DOCUMENTS.has(extension)) return "file-text";
  if (ARCHIVES.has(extension)) return "file-archive";
  if (AUDIO.has(extension)) return "file-audio";
  if (VIDEO.has(extension)) return "file-video";
  return "file";
}
