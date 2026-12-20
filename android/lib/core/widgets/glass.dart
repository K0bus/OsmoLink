import 'dart:ui' show ImageFilter;

import 'package:material_ui/material_ui.dart';

import '../theme/app_theme.dart';
import '../theme/tokens.g.dart';

/// Fond « aurore » : trois halos en dégradé radial sous les cartes translucides.
class Aurora extends StatelessWidget {
  const Aurora({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    final p = context.glass;
    final dark = Theme.of(context).brightness == Brightness.dark;
    Widget halo(Color c, double opacity, Alignment at, double size) => Align(
      alignment: at,
      child: FractionallySizedBox(
        widthFactor: size,
        child: AspectRatio(
          aspectRatio: 1,
          child: DecoratedBox(
            decoration: BoxDecoration(
              gradient: RadialGradient(
                colors: [
                  c.withValues(alpha: opacity),
                  c.withValues(alpha: 0),
                ],
                stops: const [0, 0.68],
              ),
            ),
          ),
        ),
      ),
    );
    return AnimatedContainer(
      duration: Motion.slow,
      curve: Curves.easeOut,
      color: p.background,
      child: Stack(
        fit: StackFit.expand,
        children: [
          halo(p.aurora1, dark ? 0.45 : 0.65, const Alignment(-1.4, -1.1), 1.5),
          halo(p.aurora2, dark ? 0.32 : 0.55, const Alignment(1.5, -0.5), 1.2),
          halo(p.aurora3, dark ? 0.28 : 0.5, const Alignment(0.2, 1.4), 1.4),
          child,
        ],
      ),
    );
  }
}

/// Carte translucide. `blur` active un vrai flou d'arrière-plan : à réserver
/// aux éléments flottants (barre de navigation, feuilles) pour rester fluide.
class GlassCard extends StatelessWidget {
  const GlassCard({
    super.key,
    required this.child,
    this.padding = const EdgeInsets.all(Space.xl),
    this.radius = Radii.lg,
    this.strong = false,
    this.blur = false,
  });

  final Widget child;
  final EdgeInsetsGeometry padding;
  final double radius;
  final bool strong;
  final bool blur;

  @override
  Widget build(BuildContext context) {
    final p = context.glass;
    final shape = BorderRadius.circular(radius);
    Widget content = AnimatedContainer(
      duration: Motion.normal,
      curve: Curves.easeOut,
      padding: padding,
      decoration: BoxDecoration(
        color: strong ? p.glassStrong : p.glass,
        borderRadius: shape,
        border: Border.all(color: p.glassBorder),
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [
            p.glassHighlight.withValues(alpha: p.glassHighlight.a * 0.35),
            (strong ? p.glassStrong : p.glass),
          ],
        ),
      ),
      // Surface transparente : les ListTile et boutons y dessinent leurs effets.
      child: Material(type: MaterialType.transparency, child: child),
    );
    if (blur) {
      content = ClipRRect(
        borderRadius: shape,
        child: BackdropFilter(
          filter: ImageFilter.blur(
            sigmaX: Blur.glass / 2,
            sigmaY: Blur.glass / 2,
          ),
          child: content,
        ),
      );
    }
    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: shape,
        boxShadow: [
          BoxShadow(
            color: p.shadow,
            blurRadius: 32,
            offset: const Offset(0, 10),
          ),
        ],
      ),
      child: content,
    );
  }
}

/// Léger enfoncement au toucher, sans effet d'encre.
class Pressable extends StatefulWidget {
  const Pressable({
    super.key,
    required this.child,
    required this.onTap,
    this.semanticLabel,
  });

  final Widget child;
  final VoidCallback? onTap;
  final String? semanticLabel;

  @override
  State<Pressable> createState() => _PressableState();
}

class _PressableState extends State<Pressable> {
  bool _down = false;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      button: true,
      label: widget.semanticLabel,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTapDown: (_) => setState(() => _down = true),
        onTapUp: (_) => setState(() => _down = false),
        onTapCancel: () => setState(() => _down = false),
        onTap: widget.onTap,
        child: AnimatedScale(
          scale: _down ? 0.97 : 1,
          duration: Motion.fast,
          curve: Curves.easeOut,
          child: widget.child,
        ),
      ),
    );
  }
}

/// Pastille arrondie (état, « Bientôt »…).
class GlassPill extends StatelessWidget {
  const GlassPill({super.key, required this.label, this.icon, this.color});

  final String label;
  final IconData? icon;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    final tint = color ?? context.glass.accent;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
      decoration: BoxDecoration(
        color: tint.withValues(alpha: 0.14),
        borderRadius: BorderRadius.circular(Radii.pill),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (icon != null) ...[
            Icon(icon, size: 14, color: tint),
            const SizedBox(width: 6),
          ],
          Text(
            label,
            style: TextStyle(
              color: tint,
              fontSize: FontSizes.caption,
              fontWeight: FontWeight.w600,
            ),
          ),
        ],
      ),
    );
  }
}

/// Icône dans un carré arrondi teinté.
class IconBadge extends StatelessWidget {
  const IconBadge({super.key, required this.icon, this.size = 40});

  final IconData icon;
  final double size;

  @override
  Widget build(BuildContext context) {
    final p = context.glass;
    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        color: p.accentSoft,
        borderRadius: BorderRadius.circular(size * 0.32),
      ),
      child: Icon(icon, size: size * 0.5, color: p.accent),
    );
  }
}
