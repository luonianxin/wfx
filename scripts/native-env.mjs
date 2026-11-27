import { execFileSync } from "node:child_process";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const require = createRequire(import.meta.url);

export function nativeEnvironment() {
  const environment = { ...process.env };
  if (process.platform === "win32") {
    const output = execFileSync(
      "powershell.exe",
      ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(root, "scripts/windows-build-env.ps1")],
      { encoding: "utf8", maxBuffer: 8 * 1024 * 1024 },
    );
    const captured = JSON.parse(output.replace(/^\uFEFF/, "").trim());
    // Windows environment names are case insensitive, but Node objects are not.
    for (const [key, value] of Object.entries(captured)) {
      for (const previous of Object.keys(environment)) {
        if (previous.toLowerCase() === key.toLowerCase()) delete environment[previous];
      }
      environment[key] = value;
    }
    environment.RUSTFLAGS =
      `${process.env.RUSTFLAGS ?? ""} -C target-feature=+crt-static -C link-arg=/STACK:2097152`.trim();
  }
  environment.CARGO_BUILD_JOBS = process.env.CARGO_BUILD_JOBS ?? "2";
  return environment;
}

export function tauriProcess(args, env = nativeEnvironment()) {
  return spawnProcess(process.execPath, [require.resolve("@tauri-apps/cli/tauri.js"), ...args], env);
}

export function cargoProcess(args, env = nativeEnvironment()) {
  return spawnProcess("cargo", args, env);
}

function spawnProcess(command, args, env) {
  const { spawn } = require("node:child_process");
  return spawn(command, args, { cwd: root, env, stdio: "inherit", windowsHide: false });
}

export function waitForChild(child) {
  return new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("exit", (code, signal) => resolve(code ?? (signal ? 1 : 0)));
  });
}
