import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { cargoProcess, tauriProcess, waitForChild } from "./native-env.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const manifest = join(root, "src-tauri/Cargo.toml");
const mode = process.argv[2] ?? "dev";

const target = "x86_64-pc-windows-msvc";

let child;
if (mode === "check") {
  child = cargoProcess(["check", "--target", target, "--manifest-path", manifest]);
} else if (mode === "dev") {
  child = tauriProcess(["dev", "--target", target]);
} else if (mode === "build") {
  child = tauriProcess(["build", "--target", target, "--no-bundle", "--features", "custom-protocol"]);
} else {
  throw new Error("usage: node scripts/native.mjs [check|dev|build]");
}

process.exitCode = await waitForChild(child);

if (mode === "build" && process.exitCode === 0) {
  const targetDir = resolve(process.env.CARGO_TARGET_DIR ?? join(root, "src-tauri", "target"));
  const binary = join(targetDir, target, "release", "wfx.exe");
  const outputDir = join(root, "release");
  mkdirSync(outputDir, { recursive: true });
  const destination = join(outputDir, "wfx.exe");
  copyFileSync(binary, destination);
  console.log(`exe 已复制到 ${destination}`);
}
