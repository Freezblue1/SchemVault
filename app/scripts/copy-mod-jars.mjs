// Copies the companion mod's jars (one per Minecraft version, at the app's version) into the app's
// resources before packaging. Run by `tauri build` through beforeBuildCommand.
//
//   node scripts/copy-mod-jars.mjs [--from <dir>] [--to <dir>]
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const appDir = resolve(here, "..");
const repoDir = resolve(appDir, "..");

/** The Minecraft versions the mod is built for: the `["x.y.z"]` sections of its properties file. */
export function minecraftVersions(propertiesFile) {
  const text = readFileSync(propertiesFile, "utf8");
  return [...text.matchAll(/^\["([^"]+)"\]\s*$/gm)].map((m) => m[1]);
}

/** Copies `schematicvault-<version>+<mc>.jar` for every version from `from` to `to`, after removing
 *  the jars already in `to`. Throws, naming what's missing, if any jar hasn't been built. */
export function copyModJars({ from, to, version, versions }) {
  const names = versions.map((mc) => `schematicvault-${version}+${mc}.jar`);
  const missing = names.filter((n) => !existsSync(join(from, n)));
  if (missing.length) {
    throw new Error(
      `Build the mod first: cd mod; .\\gradlew buildAll\nMissing in ${from}:\n  ${missing.join("\n  ")}`,
    );
  }
  mkdirSync(to, { recursive: true });
  for (const old of readdirSync(to).filter((n) => n.endsWith(".jar"))) rmSync(join(to, old));
  for (const n of names) copyFileSync(join(from, n), join(to, n));
  return names;
}

function arg(name, fallback) {
  const i = process.argv.indexOf(name);
  return i > 0 && process.argv[i + 1] ? resolve(process.argv[i + 1]) : fallback;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const version = JSON.parse(readFileSync(join(appDir, "package.json"), "utf8")).version;
    const copied = copyModJars({
      from: arg("--from", join(repoDir, "mod", "build", "libs", "all")),
      to: arg("--to", join(appDir, "src-tauri", "resources", "mods")),
      version,
      versions: minecraftVersions(join(repoDir, "mod", "stonecutter.properties.toml")),
    });
    console.log(`Copied ${copied.length} mod jars.`);
  } catch (e) {
    console.error(e instanceof Error ? e.message : String(e));
    process.exit(1);
  }
}
