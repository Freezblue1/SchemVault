// @vitest-environment node
import { describe, expect, it } from "vitest";
import { mkdtempSync, mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { copyModJars, minecraftVersions } from "./copy-mod-jars.mjs";

const temp = () => mkdtempSync(join(tmpdir(), "sv-jars-"));
const script = fileURLToPath(new URL("./copy-mod-jars.mjs", import.meta.url));

describe("copy-mod-jars", () => {
  it("reads the Minecraft versions from the mod's properties", () => {
    const dir = temp();
    const props = join(dir, "p.toml");
    writeFileSync(props, 'mod.version = "1.0.0"\n\n["1.16.5"]\nx = 1\n\n["26.2"]\ny = 2\n');
    expect(minecraftVersions(props)).toEqual(["1.16.5", "26.2"]);
  });

  it("copies one jar per version and removes old ones", () => {
    const from = temp();
    const to = join(temp(), "mods");
    mkdirSync(to);
    writeFileSync(join(to, "schematicvault-0.5.0+26.2.jar"), "old");
    writeFileSync(join(to, ".gitkeep"), "");
    for (const v of ["1.21.11", "26.2"]) writeFileSync(join(from, `schematicvault-1.0.0+${v}.jar`), v);
    writeFileSync(join(from, "schematicvault-0.5.0+26.2.jar"), "stale build");

    const copied = copyModJars({ from, to, version: "1.0.0", versions: ["1.21.11", "26.2"] });
    expect(copied).toEqual(["schematicvault-1.0.0+1.21.11.jar", "schematicvault-1.0.0+26.2.jar"]);
    expect(readdirSync(to).sort()).toEqual([".gitkeep", "schematicvault-1.0.0+1.21.11.jar", "schematicvault-1.0.0+26.2.jar"]);
  });

  it("stops when a jar is missing", () => {
    const from = temp();
    writeFileSync(join(from, "schematicvault-1.0.0+26.2.jar"), "x");
    expect(() => copyModJars({ from, to: temp(), version: "1.0.0", versions: ["26.2", "26.3"] })).toThrow(
      /Build the mod first: cd mod; \.\\gradlew buildAll.*26\.3/s,
    );
  });

  it("exits with code 1 and the message on an empty folder", () => {
    const r = spawnSync(process.execPath, [script, "--from", temp(), "--to", temp()], { encoding: "utf8" });
    expect(r.status).toBe(1);
    expect(r.stderr).toContain("Build the mod first: cd mod; .\\gradlew buildAll");
  });
});
