import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../../../core/state/link_controller.dart';
import '../../../core/theme/app_theme.dart';
import '../../../core/theme/tokens.g.dart';
import '../../../core/widgets/glass.dart';
import '../../../l10n/app_localizations.dart';

/// Pavé tactile, clavier et télécommande de présentation pour le PC.
class RemoteScreen extends ConsumerStatefulWidget {
  const RemoteScreen({super.key});

  @override
  ConsumerState<RemoteScreen> createState() => _RemoteScreenState();
}

class _RemoteScreenState extends ConsumerState<RemoteScreen> {
  final _text = TextEditingController();
  int _fingers = 0;
  Offset? _last;
  bool _moved = false;
  DateTime _down = DateTime.now();

  /// Accélération douce : petits gestes précis, grands gestes rapides.
  static const _speed = 1.6;

  LinkController get _ctl => ref.read(linkProvider.notifier);

  void _send(String type, [Map<String, dynamic>? c]) => _ctl.send(type, c);

  void _key(String key) {
    HapticFeedback.selectionClick();
    _send('key_press', {'key': key});
  }

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final t = AppLocalizations.of(context);
    final p = context.glass;
    final connected = ref.watch(linkProvider.select((s) => s.connected));

    return SafeArea(
      bottom: false,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(Space.xl, Space.xl, Space.xl, 112),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              t.remoteTitle,
              style: const TextStyle(
                fontSize: FontSizes.headline,
                fontWeight: FontWeight.w700,
              ),
            ),
            const SizedBox(height: Space.xs),
            Text(
              connected ? t.touchpadHint : t.notConnected,
              style: TextStyle(color: p.textMuted, fontSize: FontSizes.caption),
            ),
            const SizedBox(height: Space.lg),
            Expanded(
              child: AnimatedOpacity(
                duration: Motion.normal,
                opacity: connected ? 1 : 0.4,
                child: IgnorePointer(
                  ignoring: !connected,
                  child: Column(
                    children: [
                      Expanded(child: _touchpad(p)),
                      const SizedBox(height: Space.md),
                      Row(
                        children: [
                          Expanded(
                            child: _button(
                              t.leftClick,
                              () => _send('pointer_click', {
                                'button': 'left',
                                'double': false,
                              }),
                            ),
                          ),
                          const SizedBox(width: Space.md),
                          Expanded(
                            child: _button(
                              t.rightClick,
                              () => _send('pointer_click', {
                                'button': 'right',
                                'double': false,
                              }),
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: Space.md),
                      GlassCard(
                        padding: const EdgeInsets.symmetric(
                          horizontal: Space.md,
                          vertical: Space.xs,
                        ),
                        radius: Radii.md,
                        child: TextField(
                          controller: _text,
                          decoration: InputDecoration(
                            hintText: t.typeHere,
                            border: InputBorder.none,
                            enabledBorder: InputBorder.none,
                            focusedBorder: InputBorder.none,
                            filled: false,
                            prefixIcon: const Icon(Icons.keyboard_outlined),
                            suffixIcon: IconButton(
                              icon: const Icon(Icons.backspace_outlined),
                              onPressed: () => _key('backspace'),
                            ),
                          ),
                          onChanged: (v) {
                            if (v.isEmpty) return;
                            _send('key_text', {'text': v});
                            _text.clear();
                          },
                          onSubmitted: (_) => _key('enter'),
                        ),
                      ),
                      const SizedBox(height: Space.md),
                      Row(
                        children: [
                          for (final (icon, key) in [
                            (Icons.keyboard_arrow_left_rounded, 'left'),
                            (Icons.keyboard_arrow_up_rounded, 'up'),
                            (Icons.keyboard_arrow_down_rounded, 'down'),
                            (Icons.keyboard_arrow_right_rounded, 'right'),
                            (Icons.volume_down_rounded, 'volume_down'),
                            (Icons.volume_up_rounded, 'volume_up'),
                            (Icons.play_arrow_rounded, 'play_pause'),
                          ])
                            Expanded(
                              child: Padding(
                                padding: const EdgeInsets.symmetric(
                                  horizontal: 3,
                                ),
                                child: Pressable(
                                  onTap: () => _key(key),
                                  semanticLabel: key,
                                  child: GlassCard(
                                    radius: Radii.sm,
                                    padding: const EdgeInsets.symmetric(
                                      vertical: Space.md,
                                    ),
                                    child: Icon(icon, color: p.text),
                                  ),
                                ),
                              ),
                            ),
                        ],
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _button(String label, VoidCallback onTap) => Pressable(
    onTap: () {
      HapticFeedback.lightImpact();
      onTap();
    },
    semanticLabel: label,
    child: GlassCard(
      radius: Radii.md,
      padding: const EdgeInsets.symmetric(vertical: Space.lg),
      child: Center(
        child: Text(label, style: const TextStyle(fontWeight: FontWeight.w600)),
      ),
    ),
  );

  Widget _touchpad(PaletteOsmoLink p) => Listener(
    onPointerDown: (e) {
      _fingers++;
      _last = e.position;
      if (_fingers == 1) {
        _moved = false;
        _down = DateTime.now();
      }
    },
    onPointerUp: (e) {
      _fingers = (_fingers - 1).clamp(0, 10);
      if (_fingers == 0 && !_moved) {
        final long = DateTime.now().difference(_down).inMilliseconds > 450;
        HapticFeedback.lightImpact();
        _send('pointer_click', {
          'button': long ? 'right' : 'left',
          'double': false,
        });
      }
      _last = null;
    },
    onPointerCancel: (_) => _fingers = (_fingers - 1).clamp(0, 10),
    onPointerMove: (e) {
      final last = _last;
      _last = e.position;
      if (last == null) return;
      final d = e.position - last;
      if (d.distance > 0.5) _moved = true;
      if (_fingers >= 2) {
        // Défilement : quelques pixels de doigt pour un cran de molette.
        _send('pointer_scroll', {'dx': 0.0, 'dy': d.dy / 18});
      } else {
        final boost = 1 + (d.distance / 12).clamp(0, 2.5);
        _send('pointer_move', {
          'dx': d.dx * _speed * boost,
          'dy': d.dy * _speed * boost,
        });
      }
    },
    child: GlassCard(
      strong: true,
      radius: Radii.lg,
      padding: EdgeInsets.zero,
      child: SizedBox.expand(
        child: Center(
          child: Icon(
            Icons.touch_app_outlined,
            size: 40,
            color: p.textMuted.withValues(alpha: 0.4),
          ),
        ),
      ),
    ),
  );
}
