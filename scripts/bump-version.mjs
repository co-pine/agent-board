// Sets the app version everywhere it lives: package.json (UI + Tauri bundle) and the Cargo workspace.
// Usage: pnpm version:bump 0.3.0
import { execSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

const next = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(next ?? "")) {
  console.error("usage: pnpm version:bump <major.minor.patch>");
  process.exit(1);
}
const edit = (file, re, to) => {
  const text = readFileSync(file, "utf8");
  if (!re.test(text)) throw new Error(`no version found in ${file}`);
  writeFileSync(file, text.replace(re, to));
};
edit("package.json", /"version": "[^"]+"/, `"version": "${next}"`);
edit("Cargo.toml", /(\[workspace\.package\]\nversion = )"[^"]+"/, `$1"${next}"`);
execSync("cargo update --workspace --offline", { stdio: "inherit" });
console.log(`version → ${next}`);
