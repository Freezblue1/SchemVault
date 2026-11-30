"""Builds the per-version block tables in data/blocks/ from Mojang's server jars.

Usage: python tools/block_tables.py JARS_DIR OUT_DIR

JARS_DIR holds one folder per version, each with Mojang's official `server.jar`. For each one this
runs the game's own data generator (`--reports`), or reuses `gen/reports/blocks.json` if a
previous run left it, and writes OUT_DIR/<version>.json.gz:

    {"version": "1.17", "dataVersion": 2724,
     "blocks": {"stone_brick_stairs": {"p": {"facing": ["north", ...], ...},
                                       "d": {"facing": "north", ...}}, ...}}

Only facts about blocks (ids, property names and values, defaults) are kept. The jars themselves
are never committed. Java 21 runs 1.17-1.21.x; 26.x needs Java 25 (set JAVA21 / JAVA25).
"""

import gzip
import json
import os
import subprocess
import sys
import zipfile


def java_for(version: str) -> str:
    major = int(version.split(".")[0])
    key = "JAVA25" if major >= 26 else "JAVA21"
    return os.environ.get(key, "java")


def reports(version_dir: str, version: str) -> dict:
    blocks = os.path.join(version_dir, "gen", "reports", "blocks.json")
    if not os.path.exists(blocks):
        jar = os.path.join(version_dir, "server.jar")
        out = os.path.join(version_dir, "gen")
        java = java_for(version)
        if version.startswith("1.17"):
            cmd = [java, "-cp", jar, "net.minecraft.data.Main", "--reports", "--output", out]
        else:
            cmd = [java, "-DbundlerMainClass=net.minecraft.data.Main", "-jar", jar, "--reports", "--output", out]
        subprocess.run(cmd, cwd=version_dir, check=True, capture_output=True, timeout=600)
    with open(blocks, encoding="utf-8") as f:
        return json.load(f)


def data_version(version_dir: str) -> int:
    with zipfile.ZipFile(os.path.join(version_dir, "server.jar")) as z:
        return int(json.loads(z.read("version.json"))["world_version"])


def table(version_dir: str, version: str) -> dict:
    out = {}
    for name, b in reports(version_dir, version).items():
        if not name.startswith("minecraft:"):
            continue
        default = next((s.get("properties", {}) for s in b["states"] if s.get("default")), {})
        out[name[len("minecraft:"):]] = {"p": b.get("properties", {}), "d": default}
    return {"version": version, "dataVersion": data_version(version_dir), "blocks": dict(sorted(out.items()))}


def main() -> None:
    jars, dest = sys.argv[1], sys.argv[2]
    os.makedirs(dest, exist_ok=True)
    for version in sorted(os.listdir(jars)):
        vd = os.path.join(jars, version)
        if not os.path.isfile(os.path.join(vd, "server.jar")):
            continue
        t = table(vd, version)
        raw = json.dumps(t, separators=(",", ":"), ensure_ascii=False).encode()
        # mtime=0 keeps the output byte-identical between runs.
        with open(os.path.join(dest, f"{version}.json.gz"), "wb") as f:
            f.write(gzip.compress(raw, compresslevel=9, mtime=0))
        print(version, t["dataVersion"], len(t["blocks"]), "blocks")


if __name__ == "__main__":
    main()
