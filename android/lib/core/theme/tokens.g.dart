// Généré par design/generate.py depuis design/tokens.json — ne pas modifier.
// ignore_for_file: public_member_api_docs

import 'package:flutter/painting.dart';

class PaletteOsmoLink {
  const PaletteOsmoLink({
    required this.background,
    required this.aurora1,
    required this.aurora2,
    required this.aurora3,
    required this.glass,
    required this.glassStrong,
    required this.glassBorder,
    required this.glassHighlight,
    required this.shadow,
    required this.text,
    required this.textMuted,
    required this.accent,
    required this.accentSoft,
    required this.onAccent,
    required this.success,
    required this.warning,
    required this.danger,
  });

  final Color background;
  final Color aurora1;
  final Color aurora2;
  final Color aurora3;
  final Color glass;
  final Color glassStrong;
  final Color glassBorder;
  final Color glassHighlight;
  final Color shadow;
  final Color text;
  final Color textMuted;
  final Color accent;
  final Color accentSoft;
  final Color onAccent;
  final Color success;
  final Color warning;
  final Color danger;

  static const light = PaletteOsmoLink(
    background: Color(0xFFEEF1FB),
    aurora1: Color(0xFFA5B4FC),
    aurora2: Color(0xFFF5B4D8),
    aurora3: Color(0xFF99E6DA),
    glass: Color(0x8CFFFFFF),
    glassStrong: Color(0xCCFFFFFF),
    glassBorder: Color(0xB3FFFFFF),
    glassHighlight: Color(0xE6FFFFFF),
    shadow: Color(0x140F172A),
    text: Color(0xFF0F172A),
    textMuted: Color(0xFF55627A),
    accent: Color(0xFF5B5BF0),
    accentSoft: Color(0x1F5B5BF0),
    onAccent: Color(0xFFFFFFFF),
    success: Color(0xFF10B981),
    warning: Color(0xFFF59E0B),
    danger: Color(0xFFEF4444),
  );

  static const dark = PaletteOsmoLink(
    background: Color(0xFF0A0E1C),
    aurora1: Color(0xFF4338CA),
    aurora2: Color(0xFF9D174D),
    aurora3: Color(0xFF0F766E),
    glass: Color(0x0FFFFFFF),
    glassStrong: Color(0x1CFFFFFF),
    glassBorder: Color(0x1FFFFFFF),
    glassHighlight: Color(0x33FFFFFF),
    shadow: Color(0x59000000),
    text: Color(0xFFE6EAF5),
    textMuted: Color(0xFF98A2B8),
    accent: Color(0xFF8B8CFB),
    accentSoft: Color(0x268B8CFB),
    onAccent: Color(0xFF0A0E1C),
    success: Color(0xFF34D399),
    warning: Color(0xFFFBBF24),
    danger: Color(0xFFF87171),
  );
}

abstract final class Radii {
  static const double sm = 10.0;
  static const double md = 16.0;
  static const double lg = 24.0;
  static const double xl = 32.0;
  static const double pill = 999.0;
}

abstract final class Space {
  static const double xs = 4.0;
  static const double sm = 8.0;
  static const double md = 12.0;
  static const double lg = 16.0;
  static const double xl = 24.0;
  static const double xxl = 32.0;
}

abstract final class Blur {
  static const double glass = 24.0;
  static const double aurora = 120.0;
}

abstract final class FontSizes {
  static const double caption = 12.0;
  static const double body = 14.0;
  static const double bodyLarge = 16.0;
  static const double title = 20.0;
  static const double headline = 28.0;
  static const double display = 40.0;
}

abstract final class Motion {
  static const fast = Duration(milliseconds: 140);
  static const normal = Duration(milliseconds: 220);
  static const slow = Duration(milliseconds: 320);
}
