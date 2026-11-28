import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const pkg = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")) as { version: string };

/**
 * Browser preview only: serve installed apps' real icons at /__dev/icon/<bundle-id>,
 * mirroring what the Tauri backend does, so mock data shows real icons too.
 */
function devAppIcons(): Plugin {
  const cache = join(tmpdir(), "agent-board-dev-icons");
  const sh = (cmd: string, args: string[]) => execFileSync(cmd, args, { encoding: "utf8" }).trim();
  return {
    name: "dev-app-icons",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use("/__dev/icon/", (req, res) => {
        const bundle = decodeURIComponent((req.url ?? "").replace(/^\//, "").split("?")[0]);
        const out = join(cache, `${bundle}.png`);
        try {
          if (!/^[\w.-]+$/.test(bundle)) throw new Error("bad bundle id");
          if (!existsSync(out)) {
            const app = sh("/usr/bin/mdfind", [`kMDItemCFBundleIdentifier == '${bundle}'`])
              .split("\n")
              .filter((p) => p.endsWith(".app"))
              .sort((a, b) => Number(a.includes("/Library/")) - Number(b.includes("/Library/")) || a.length - b.length)[0];
            if (!app) throw new Error("not installed");
            let name = sh("/usr/libexec/PlistBuddy", ["-c", "Print CFBundleIconFile", `${app}/Contents/Info.plist`]);
            if (!name.endsWith(".icns")) name += ".icns";
            mkdirSync(cache, { recursive: true });
            sh("/usr/bin/sips", ["-s", "format", "png", "-Z", "64", `${app}/Contents/Resources/${name}`, "--out", out]);
          }
          res.setHeader("Content-Type", "image/png");
          res.end(readFileSync(out));
        } catch {
          res.statusCode = 404;
          res.end();
        }
      });
    },
  };
}

export default defineConfig({
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  plugins: [react(), devAppIcons()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // Rust sources and build output (target/ is GBs and churns on every cargo build):
    // watching them made the dev server run out of memory.
    watch: { ignored: ["**/target/**", "**/src-tauri/**", "**/crates/**", "**/dist/**"] },
  },
  build: { target: "safari15", outDir: "dist" },
});
