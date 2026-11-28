// Builds agent-board-hook and places it where Tauri expects a sidecar binary.
import { execSync } from "node:child_process";
import { mkdirSync, copyFileSync } from "node:fs";

const release = process.argv.includes("--release");
const triple = execSync("rustc -vV").toString().match(/host: (\S+)/)[1];
const ext = process.platform === "win32" ? ".exe" : "";
execSync(`cargo build -p agent-board-hook ${release ? "--release" : ""}`, { stdio: "inherit" });
mkdirSync("src-tauri/binaries", { recursive: true });
copyFileSync(
  `target/${release ? "release" : "debug"}/agent-board-hook${ext}`,
  `src-tauri/binaries/agent-board-hook-${triple}${ext}`,
);
console.log(`hook ready for ${triple}`);
