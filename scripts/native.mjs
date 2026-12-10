import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { cargoProcess, tauriProcess, waitForChild } from "./native-env.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const manifest = join(root, "src-tauri/Cargo.toml");
const mode = process.argv[2] ?? "dev";
const testArgs = process.argv.slice(3);
if (testArgs[0] === "--") testArgs.shift();

const target = "x86_64-pc-windows-msvc";

let child;
if (mode === "check") {
  child = cargoProcess(["check", "--target", target, "--manifest-path", manifest]);
} else if (mode === "dev") {
  child = tauriProcess(["dev", "--target", target]);
} else if (mode === "build") {
  child = tauriProcess(["build", "--target", target, "--no-bundle", "--features", "custom-protocol"]);
} else if (mode === "test") {
  child = cargoProcess([
    "test",
    "--target",
    target,
    "--manifest-path",
    manifest,
    "--lib",
    ...(testArgs.length ? ["--", ...testArgs] : []),
  ]);
} else {
  throw new Error("usage: node scripts/native.mjs [check|dev|build|test]");
}

process.exitCode = await waitForChild(child);

if (mode === "build" && process.exitCode === 0) {
  const targetDir = resolve(process.env.CARGO_TARGET_DIR ?? join(root, "src-tauri", "target"));
  const binary = join(targetDir, target, "release", "wfx.exe");
  const { productName, version } = JSON.parse(
    readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"),
  );
  const arch = target.startsWith("aarch64") ? "arm64" : "x64";
  const packageName = `${productName}-${version}-${arch}-portable`;
  const outputDir = join(root, "release", packageName);
  mkdirSync(outputDir, { recursive: true });
  const destination = join(outputDir, "wfx.exe");
  copyFileSync(binary, destination);
  console.log(`exe 已复制到 ${destination}`);

  const releaseDir = join(root, "release");
  const zipPath = join(releaseDir, `${packageName}.zip`);
  execFileSync("tar", ["-a", "-c", "-f", zipPath, "-C", releaseDir, packageName], {
    stdio: "inherit",
  });
  console.log(`压缩包已生成 ${zipPath}`);
}
