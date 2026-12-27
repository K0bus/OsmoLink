#!/usr/bin/env python3
"""Numéro de version unique d'OsmoLink, recopié partout où il apparaît.

    python3 scripts/version.py            affiche la version et vérifie la cohérence
    python3 scripts/version.py 0.2.0      change la version partout
    python3 scripts/version.py --check v0.2.0
                                          échoue si une étiquette ne correspond pas

Le versionCode Android est dérivé : MAJEUR*10000 + MINEUR*100 + CORRECTIF
(0.2.1 → 201). Une préversion (0.2.0-rc.1) garde le versionCode de la version.
"""
import datetime
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SEMVER = re.compile(r"^(\d+)\.(\d+)\.(\d+)(?:-[0-9A-Za-z.]+)?$")

# (fichier, motif à une capture qui encadre la version)
PLACES = [
    ("Cargo.toml", r'(\[workspace\.package\]\s*\nversion = ")([^"]+)(")'),
    ("android/rust/Cargo.toml", r'(\[package\][^\[]*?\nversion = ")([^"]+)(")'),
    ("android/rust/Cargo.toml", r'(osmolink-core = \{ version = ")([^"]+)(")'),
    ("desktop/Cargo.toml", r'(osmolink-core = \{ version = ")([^"]+)(")'),
    ("packaging/rpm/osmolink.spec", r"(%global upstream_version )([^\n]+)(\n)"),
    ("android/pubspec.yaml", r"(\nversion: )([^+\s]+)(\+)"),
    ("android/lib/features/settings/ui/settings_screen.dart", r"(t\.version\(')([^']+)('\))"),
    ("packaging/linux/dev.osmolink.OsmoLink.metainfo.xml", r'(<release version=")([^"]+)(")'),
]


def code(version: str) -> int:
    major, minor, patch = (int(x) for x in SEMVER.match(version).groups())
    return major * 10000 + minor * 100 + patch


def current() -> dict[str, str]:
    found = {}
    for path, pattern in PLACES:
        text = (ROOT / path).read_text(encoding="utf-8")
        m = re.search(pattern, text)
        if not m:
            sys.exit(f"version introuvable dans {path}")
        found[f"{path} ({pattern[:30]}…)"] = m.group(2)
    return found


def set_version(version: str) -> None:
    for path, pattern in PLACES:
        file = ROOT / path
        text = file.read_text(encoding="utf-8")
        text = re.sub(pattern, lambda m: m.group(1) + version + m.group(3), text, count=1)
        if path == "android/pubspec.yaml":
            text = re.sub(r"(\nversion: [^+\s]+\+)\d+", lambda m: m.group(1) + str(code(version)), text)
        if path.endswith("metainfo.xml"):
            today = datetime.date.today().isoformat()
            text = re.sub(r'(<release version="[^"]+" date=")[^"]+(")', rf"\g<1>{today}\2", text, count=1)
        file.write_text(text, encoding="utf-8")


def main() -> None:
    args = sys.argv[1:]
    if args and args[0] == "--check":
        found = set(current().values())
        if len(found) != 1:
            sys.exit(f"versions incohérentes : {current()}")
        if len(args) > 1:
            tag = args[1].removeprefix("refs/tags/").removeprefix("v")
            if tag not in found:
                sys.exit(f"l'étiquette v{tag} ne correspond pas à la version {found.pop()}")
        print(found.pop())
        return
    if args:
        version = args[0].removeprefix("v")
        if not SEMVER.match(version):
            sys.exit(f"version invalide : {version} (attendu X.Y.Z ou X.Y.Z-rc.N)")
        set_version(version)
        print(f"version {version} (versionCode {code(version)}) — pense à CHANGELOG.md")
        return
    for where, v in current().items():
        print(f"{v:12} {where}")


if __name__ == "__main__":
    main()
