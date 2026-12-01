"""Checks that build/libs/all/ holds one jar per Minecraft version, each declaring that version.

Usage: python scripts/check_jars.py   (from mod/)
"""

import json
import os
import sys
import zipfile

# Class file major version per Minecraft version (Java 8 = 52, 16 = 60, 17 = 61, 21 = 65, 25 = 69).
CLASS_MAJOR = {"1.16.5": 52, "1.17.1": 60, "1.18.2": 61, "1.19.4": 61, "1.20.6": 65, "1.21.11": 65,
               "26.1.2": 69, "26.2": 69, "26.3": 69}

EXPECTED = {
    "1.16.5": "1.16.5",
    "1.17.1": "1.17.1",
    "1.18.2": "1.18.2",
    "1.19.4": "1.19.4",
    "1.20.6": "1.20.6",
    "1.21.11": "1.21.11",
    "26.1.2": "~26.1",
    "26.2": "~26.2",
    "26.3": "~26.3",
}

here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
libs = os.path.join(here, "build", "libs", "all")
problems = []
for mc, compat in EXPECTED.items():
    jars = [f for f in os.listdir(libs) if f.endswith(f"+{mc}.jar")] if os.path.isdir(libs) else []
    if len(jars) != 1:
        problems.append(f"{mc}: expected 1 jar, found {jars}")
        continue
    with zipfile.ZipFile(os.path.join(libs, jars[0])) as z:
        meta = json.loads(z.read("fabric.mod.json"))
        classes = [n for n in z.namelist() if n.endswith(".class")]
        majors = {int.from_bytes(z.read(c)[6:8], "big") for c in classes}
    if majors != {CLASS_MAJOR[mc]}:
        problems.append(f"{mc}: class file versions {sorted(majors)}, expected {CLASS_MAJOR[mc]}")
    if meta["depends"]["minecraft"] != compat:
        problems.append(f"{mc}: fabric.mod.json says minecraft {meta['depends']['minecraft']}")
    if meta["id"] != "schematicvault" or not classes:
        problems.append(f"{mc}: wrong id or no classes")
    print(f"{mc}: {jars[0]} ({len(classes)} classes)")
if problems:
    print("FAIL\n" + "\n".join(problems))
    sys.exit(1)
print("OK: nine jars")
