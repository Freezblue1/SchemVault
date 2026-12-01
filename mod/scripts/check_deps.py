"""Checks each version's Litematica + MaLiLib pair against the requirements declared in their jars:
Litematica's `depends.malilib` must accept the MaLiLib version, and MaLiLib's `breaks.litematica`
must not refuse the Litematica version. Run after a build has downloaded the jars.

Usage: python scripts/check_deps.py   (from mod/)
"""

import glob
import json
import os
import re
import sys
import zipfile

here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
cache = os.path.join(os.path.expanduser("~"), ".gradle", "caches", "modules-2", "files-2.1", "maven.modrinth")


def parse_toml(path):
    """Just enough TOML for stonecutter.properties.toml: [section] headers and key = "value"."""
    sections, current = {}, None
    for line in open(path, encoding="utf-8"):
        line = line.split("#", 1)[0].strip()
        m = re.match(r'^\["?([^"\]]+)"?\]$', line)
        if m:
            current = m.group(1)
            sections[current] = {}
        elif current and "=" in line:
            k, v = (s.strip() for s in line.split("=", 1))
            sections[current][k] = v.strip('"')
    return sections


def key(version):
    """Comparable key for versions like 0.29.6, 0.10.0-dev.21+arne.8, 0.28.9- (Fabric-style)."""
    core, _, pre = version.partition("-")
    nums = [int(p) if p.isdigit() else 0 for p in core.split("+")[0].split(".")]
    while len(nums) < 3:
        nums.append(0)
    # A bare "x-" means "the lowest pre-release of x", which sorts before every x-something.
    rank = 2 if not pre and "-" not in version else (0 if pre == "" else 1)
    return nums + [rank, pre]


def satisfies(version, spec):
    """Fabric version predicates used by these mods: '*', 'x.y.x', '>=a', '<b', '<=a', 'a', space-separated AND."""
    for part in spec.split():
        if part == "*":
            continue
        if part.endswith(".x"):
            if not version.startswith(part[:-1]):
                return False
            continue
        m = re.match(r"^(>=|<=|>|<|=)?(.+)$", part)
        op, target = m.group(1) or "=", m.group(2)
        a, b = key(version), key(target)
        ok = {"": a == b, "=": a[:3] == b[:3], ">=": a >= b, "<=": a <= b, ">": a > b, "<": a < b}[op]
        if not ok:
            return False
    return True


def meta(name, vid):
    jars = glob.glob(os.path.join(cache, name, vid, "*", f"{name}-{vid}.jar"))
    if not jars:
        return None
    with zipfile.ZipFile(jars[0]) as z:
        return json.loads(z.read("fabric.mod.json"))


props = parse_toml(os.path.join(here, "stonecutter.properties.toml"))
problems = []
for mc, p in props.items():
    if "deps.litematica" not in p:
        continue
    lit, mali = meta("litematica", p["deps.litematica"]), meta("malilib", p["deps.malilib"])
    if not lit or not mali:
        problems.append(f"{mc}: jars not downloaded yet (run a build first)")
        continue
    need = lit.get("depends", {}).get("malilib", "*")
    breaks = mali.get("breaks", {}).get("litematica")
    line = f"{mc}: litematica {lit['version']} needs malilib {need}; malilib {mali['version']} breaks litematica {breaks or '-'}"
    if not satisfies(mali["version"], need):
        problems.append(line + "  <- malilib not accepted")
    elif breaks and satisfies(lit["version"], breaks):
        problems.append(line + "  <- litematica refused")
    else:
        print("ok  " + line)
if problems:
    print("FAIL\n" + "\n".join(problems))
    sys.exit(1)
print("OK: every Litematica/MaLiLib pair is compatible")
