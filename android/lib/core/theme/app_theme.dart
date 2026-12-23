import 'package:material_ui/material_ui.dart';

import 'tokens.g.dart';

/// Palette glass accessible partout via `context.glass`.
class GlassTheme extends ThemeExtension<GlassTheme> {
  const GlassTheme(this.palette);

  final PaletteOsmoLink palette;

  @override
  GlassTheme copyWith({PaletteOsmoLink? palette}) =>
      GlassTheme(palette ?? this.palette);

  @override
  GlassTheme lerp(GlassTheme? other, double t) {
    if (other == null) return this;
    final a = palette, b = other.palette;
    Color l(Color x, Color y) => Color.lerp(x, y, t)!;
    return GlassTheme(
      PaletteOsmoLink(
        background: l(a.background, b.background),
        aurora1: l(a.aurora1, b.aurora1),
        aurora2: l(a.aurora2, b.aurora2),
        aurora3: l(a.aurora3, b.aurora3),
        glass: l(a.glass, b.glass),
        glassStrong: l(a.glassStrong, b.glassStrong),
        glassBorder: l(a.glassBorder, b.glassBorder),
        glassHighlight: l(a.glassHighlight, b.glassHighlight),
        shadow: l(a.shadow, b.shadow),
        text: l(a.text, b.text),
        textMuted: l(a.textMuted, b.textMuted),
        accent: l(a.accent, b.accent),
        accentSoft: l(a.accentSoft, b.accentSoft),
        onAccent: l(a.onAccent, b.onAccent),
        success: l(a.success, b.success),
        warning: l(a.warning, b.warning),
        danger: l(a.danger, b.danger),
      ),
    );
  }
}

extension GlassContext on BuildContext {
  PaletteOsmoLink get glass => Theme.of(this).extension<GlassTheme>()!.palette;
}

abstract final class AppTheme {
  static ThemeData light() => _build(PaletteOsmoLink.light, Brightness.light);
  static ThemeData dark() => _build(PaletteOsmoLink.dark, Brightness.dark);

  static ThemeData _build(PaletteOsmoLink p, Brightness brightness) {
    final scheme = ColorScheme(
      brightness: brightness,
      primary: p.accent,
      onPrimary: p.onAccent,
      secondary: p.aurora3,
      onSecondary: p.text,
      error: p.danger,
      onError: Colors.white,
      surface: p.background,
      onSurface: p.text,
      onSurfaceVariant: p.textMuted,
      outline: p.glassBorder,
    );
    final base = ThemeData(
      useMaterial3: true,
      colorScheme: scheme,
      brightness: brightness,
    );
    return base.copyWith(
      scaffoldBackgroundColor: Colors.transparent,
      extensions: [GlassTheme(p)],
      splashFactory: InkSparkle.splashFactory,
      textTheme: base.textTheme.apply(bodyColor: p.text, displayColor: p.text),
      appBarTheme: AppBarTheme(
        backgroundColor: Colors.transparent,
        surfaceTintColor: Colors.transparent,
        foregroundColor: p.text,
        elevation: 0,
        centerTitle: false,
      ),
      filledButtonTheme: FilledButtonThemeData(
        style: FilledButton.styleFrom(
          backgroundColor: p.accent,
          foregroundColor: p.onAccent,
          minimumSize: const Size(48, 52),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(Radii.md),
          ),
          // Part du style de bouton du thème : un TextStyle nu perdrait la
          // police (repli du système, carrés dans les captures de test).
          textStyle: base.textTheme.labelLarge?.copyWith(
            fontWeight: FontWeight.w600,
          ),
        ),
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: p.glass,
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(Radii.md),
          borderSide: BorderSide(color: p.glassBorder),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(Radii.md),
          borderSide: BorderSide(color: p.glassBorder),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(Radii.md),
          borderSide: BorderSide(color: p.accent, width: 1.5),
        ),
      ),
      snackBarTheme: SnackBarThemeData(
        behavior: SnackBarBehavior.floating,
        backgroundColor: p.text,
        contentTextStyle: TextStyle(color: p.background),
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(Radii.md),
        ),
      ),
      pageTransitionsTheme: const PageTransitionsTheme(
        builders: {
          TargetPlatform.android: FadeForwardsPageTransitionsBuilder(),
        },
      ),
    );
  }
}
