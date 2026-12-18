const { execFileSync } = require("node:child_process");
const { copyFileSync, mkdirSync } = require("node:fs");
const path = require("node:path");

const tauriDir = path.join(__dirname, "..", "apps", "client", "src-tauri");
const release = process.env.TAURI_ENV_DEBUG === "false";
const extension = process.platform === "win32" ? ".exe" : "";
const triple = execFileSync("rustc", ["--print", "host-tuple"], { encoding: "utf8" }).trim();

execFileSync(
  "cargo",
  [
    "build",
    "--manifest-path",
    path.join(tauriDir, "Cargo.toml"),
    "--bin",
    "dragabyte-cli",
    ...(release ? ["--release"] : []),
  ],
  { stdio: "inherit" },
);

const binaries = path.join(tauriDir, "binaries");
mkdirSync(binaries, { recursive: true });
copyFileSync(
  path.join(tauriDir, "target", release ? "release" : "debug", `dragabyte-cli${extension}`),
  path.join(binaries, `dragabyte-cli-${triple}${extension}`),
);
