import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/state/link_controller.dart';
import '../../../core/theme/app_theme.dart';
import '../../../core/theme/tokens.g.dart';
import '../../../core/widgets/glass.dart';
import '../../../l10n/app_localizations.dart';
import '../../home/ui/home_screen.dart';
import '../../remote/ui/remote_screen.dart';
import '../../settings/ui/settings_screen.dart';

/// Écran principal : onglets et barre de navigation flottante en verre.
class ShellScreen extends ConsumerStatefulWidget {
  const ShellScreen({super.key});

  @override
  ConsumerState<ShellScreen> createState() => _ShellScreenState();
}

class _ShellScreenState extends ConsumerState<ShellScreen> {
  int _index = 0;

  @override
  void initState() {
    super.initState();
    ref.read(linkProvider.notifier).start();
  }

  String? _notice(AppLocalizations t, (String, String) n) => switch (n.$1) {
    'shared_file' => t.sharedFile(n.$2),
    'shared_url' => t.sharedUrl,
    'shared_text' => t.sharedText,
    'share_failed' => t.shareFailed(n.$2),
    _ => null,
  };

  @override
  Widget build(BuildContext context) {
    final t = AppLocalizations.of(context);
    ref.listen(linkProvider.select((s) => s.notice), (_, n) {
      if (n == null) return;
      final text = _notice(t, n);
      if (text != null) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(text)));
      }
      ref.read(linkProvider.notifier).clearNotice();
    });
    final tabs = <(IconData, IconData, String, Widget)>[
      (Icons.home_outlined, Icons.home_rounded, t.tabHome, const HomeScreen()),
      (
        Icons.mouse_outlined,
        Icons.mouse_rounded,
        t.tabRemote,
        const RemoteScreen(),
      ),
      (
        Icons.tune_rounded,
        Icons.tune_rounded,
        t.tabSettings,
        const SettingsScreen(),
      ),
    ];
    return Scaffold(
      backgroundColor: Colors.transparent,
      extendBody: true,
      body: AnimatedSwitcher(
        duration: Motion.normal,
        switchInCurve: Curves.easeOut,
        switchOutCurve: Curves.easeIn,
        transitionBuilder: (child, anim) => FadeTransition(
          opacity: anim,
          child: SlideTransition(
            position: Tween(
              begin: const Offset(0, 0.015),
              end: Offset.zero,
            ).animate(anim),
            child: child,
          ),
        ),
        child: KeyedSubtree(key: ValueKey(_index), child: tabs[_index].$4),
      ),
      bottomNavigationBar: SafeArea(
        minimum: const EdgeInsets.fromLTRB(Space.lg, 0, Space.lg, Space.lg),
        child: GlassCard(
          blur: true,
          strong: true,
          radius: Radii.xl,
          padding: const EdgeInsets.symmetric(
            horizontal: Space.sm,
            vertical: Space.sm,
          ),
          child: Row(
            children: [
              for (final (i, tab) in tabs.indexed)
                Expanded(
                  child: _NavButton(
                    icon: _index == i ? tab.$2 : tab.$1,
                    label: tab.$3,
                    selected: _index == i,
                    onTap: () => setState(() => _index = i),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _NavButton extends StatelessWidget {
  const _NavButton({
    required this.icon,
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final IconData icon;
  final String label;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final p = context.glass;
    return Pressable(
      onTap: onTap,
      semanticLabel: label,
      child: AnimatedContainer(
        duration: Motion.normal,
        curve: Curves.easeOut,
        padding: const EdgeInsets.symmetric(vertical: Space.sm),
        decoration: BoxDecoration(
          color: selected ? p.accentSoft : Colors.transparent,
          borderRadius: BorderRadius.circular(Radii.lg),
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(icon, size: 22, color: selected ? p.accent : p.textMuted),
            const SizedBox(height: 2),
            Text(
              label,
              maxLines: 1,
              overflow: TextOverflow.fade,
              softWrap: false,
              style: TextStyle(
                fontSize: 11,
                fontWeight: selected ? FontWeight.w600 : FontWeight.w500,
                color: selected ? p.text : p.textMuted,
              ),
            ),
          ],
        ),
      ),
    );
  }
}
