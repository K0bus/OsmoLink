#!/usr/bin/env python3
"""Met à jour lang/fr/LC_MESSAGES/osmolink-desktop.po à partir des @tr("…")
des fichiers .slint : ajoute les nouvelles chaînes (msgstr vide), garde les
traductions existantes et retire celles qui ne servent plus.

    python3 lang/update.py [fichier-de-traductions.json]
"""
import glob, json, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
PO = os.path.join(HERE, "fr", "LC_MESSAGES", "osmolink-desktop.po")
UI = os.path.join(HERE, "..", "ui")

def unescape(s): return s.replace('\\"', '"').replace("\\\\", "\\")
def escape(s): return s.replace("\\", "\\\\").replace('"', '\\"')

text = open(PO, encoding="utf-8").read()
header = text.split("\n\n", 1)[0]
known = {unescape(a): unescape(b) for a, b in re.findall(r'msgid "((?:[^"\\]|\\.)*)"\nmsgstr "((?:[^"\\]|\\.)*)"', text)}
known.pop("", None)
if len(sys.argv) > 1:
    known.update(json.load(open(sys.argv[1], encoding="utf-8")))

ids = []
for f in sorted(glob.glob(os.path.join(UI, "**", "*.slint"), recursive=True)):
    for m in re.finditer(r'@tr\("((?:[^"\\]|\\.)*)"', open(f, encoding="utf-8").read()):
        s = unescape(m.group(1))
        if s not in ids:
            ids.append(s)

out = [header, ""]
missing = 0
for s in ids:
    t = known.get(s, "")
    missing += not t
    out.append(f'msgid "{escape(s)}"\nmsgstr "{escape(t)}"\n')
open(PO, "w", encoding="utf-8").write("\n".join(out))
print(f"{len(ids)} chaînes, {missing} sans traduction")
