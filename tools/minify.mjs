#!/usr/bin/env node
/* Régénère dist/ : copie de src/ avec JS/CSS minifiés par esbuild (transform par
   fichier, sans bundling — les globaux entre fichiers restent intacts).
   Si esbuild est indisponible, les fichiers sont copiés bruts : le build ne casse jamais.
   Lancé par beforeBuildCommand/beforeDevCommand (tauri.conf.json) et packaging/build.sh. */
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const src = path.join(root, "src");
const dist = path.join(root, "dist");

fs.rmSync(dist, { recursive: true, force: true });
fs.cpSync(src, dist, { recursive: true });

const TEXT_FILES = ["app.js", "icons.js", "logic.js", "sound.js", "styles.css"];
const isWindows = process.platform === "win32";

for (const name of TEXT_FILES) {
  const file = path.join(dist, name);
  if (!fs.existsSync(file)) continue;
  const before = fs.statSync(file).size;
  try {
    execFileSync("npx", ["--yes", "esbuild@0.25.12", file, "--minify", "--allow-overwrite", `--outfile=${file}`], {
      stdio: "pipe",
      shell: isWindows,
      timeout: 120000,
    });
    const after = fs.statSync(file).size;
    console.log(`minifié  ${name}: ${before} → ${after} octets`);
  } catch {
    console.log(`copié tel quel (esbuild indisponible) : ${name}`);
  }
}
console.log("dist/ régénéré depuis src/.");
