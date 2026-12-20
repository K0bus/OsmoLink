#!/usr/bin/env python3
"""Génère les tokens de design pour Flutter (Dart) et Slint depuis tokens.json.

Usage : python3 design/generate.py   (depuis la racine du dépôt ou ailleurs)
"""

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOKENS = json.loads((ROOT / "design" / "tokens.json").read_text())
DART_OUT = ROOT / "android" / "lib" / "core" / "theme" / "tokens.g.dart"
SLINT_OUT = ROOT / "desktop" / "ui" / "tokens.slint"
HEADER = "Généré par design/generate.py depuis design/tokens.json — ne pas modifier."


def kebab(name: str) -> str:
    return re.sub(r"(?<!^)(?=[A-Z0-9])", "-", name).lower()


def argb(hex_color: str) -> str:
    h = hex_color.lstrip("#")
    rgb, alpha = h[:6], (h[6:8] if len(h) == 8 else "FF")
    return f"0x{alpha}{rgb}".upper().replace("0X", "0x")


def dart() -> str:
    light, dark = TOKENS["color"]["light"], TOKENS["color"]["dark"]
    names = list(light)
    out = [f"// {HEADER}", "// ignore_for_file: public_member_api_docs", "",
           "import 'package:flutter/painting.dart';", "",
           "class PaletteOsmoLink {", "  const PaletteOsmoLink({"]
    out += [f"    required this.{n}," for n in names]
    out += ["  });", ""]
    out += [f"  final Color {n};" for n in names]
    for mode, values in (("light", light), ("dark", dark)):
        out += ["", f"  static const {mode} = PaletteOsmoLink("]
        out += [f"    {n}: Color({argb(values[n])})," for n in names]
        out += ["  );"]
    out += ["}", ""]
    for group, cls in (("radius", "Radii"), ("space", "Space"), ("blur", "Blur"), ("font", "FontSizes")):
        out.append(f"abstract final class {cls} {{")
        out += [f"  static const double {k} = {float(v)};" for k, v in TOKENS[group].items()]
        out += ["}", ""]
    out.append("abstract final class Motion {")
    out += [f"  static const {k} = Duration(milliseconds: {v});" for k, v in TOKENS["motion"].items()]
    out += ["}", ""]
    return "\n".join(out)


def slint() -> str:
    light, dark = TOKENS["color"]["light"], TOKENS["color"]["dark"]
    out = [f"// {HEADER}", "", 'import { Palette } from "std-widgets.slint";', "",
           "export global Tokens {",
           "    // 0 = suit le système, 1 = clair, 2 = sombre",
           "    in-out property <int> mode: 0;",
           "    out property <bool> dark: mode == 0 ? Palette.color-scheme == ColorScheme.dark : mode == 2;",
           "    in-out property <bool> reduce-motion: false;"]
    for n in light:
        out.append(f"    out property <color> {kebab(n)}: dark ? {dark[n]} : {light[n]};")
    for group, prefix in (("radius", "radius"), ("space", "space"), ("blur", "blur")):
        for k, v in TOKENS[group].items():
            out.append(f"    out property <length> {prefix}-{kebab(k)}: {v}px;")
    for k, v in TOKENS["font"].items():
        out.append(f"    out property <length> font-{kebab(k)}: {v}px;")
    for k, v in TOKENS["motion"].items():
        out.append(f"    out property <duration> motion-{kebab(k)}: reduce-motion ? 0ms : {v}ms;")
    out += ["}", ""]
    return "\n".join(out)


def main() -> None:
    for path, content in ((DART_OUT, dart()), (SLINT_OUT, slint())):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)
        print(f"écrit {path.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
