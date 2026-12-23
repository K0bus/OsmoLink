import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/state/link_controller.dart';
import '../../../core/state/prefs.dart';
import '../../../core/theme/app_theme.dart';
import '../../../core/theme/tokens.g.dart';
import '../../../core/widgets/glass.dart';
import '../../../l10n/app_localizations.dart';
import '../../onboarding/ui/permissions_list.dart';
import '../../pairing/ui/pairing_screen.dart';

class SettingsScreen extends ConsumerWidget {
  const SettingsScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final t = AppLocalizations.of(context);
    final p = context.glass;
    final link = ref.watch(linkProvider);
    final prefs = ref.watch(prefsProvider);

    Future<void> forget(PairedComputer d) async {
      final ok = await showDialog<bool>(
        context: context,
        builder: (c) => AlertDialog(
          content: Text(t.forgetConfirm(d.name)),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(c, false),
              child: Text(t.cancel),
            ),
            FilledButton(
              onPressed: () => Navigator.pop(c, true),
              child: Text(t.forget),
            ),
          ],
        ),
      );
      if (ok == true) {
        await ref.read(linkProvider.notifier).forget(d.fingerprint);
      }
    }

    return SafeArea(
      bottom: false,
      child: ListView(
        padding: const EdgeInsets.fromLTRB(Space.xl, Space.xl, Space.xl, 120),
        children: [
          Text(
            t.settingsTitle,
            style: const TextStyle(
              fontSize: FontSizes.headline,
              fontWeight: FontWeight.w700,
            ),
          ),
          const SizedBox(height: Space.xl),
          _Title(t.pairedComputers),
          GlassCard(
            padding: const EdgeInsets.all(Space.sm),
            child: Column(
              children: [
                if (link.paired.isEmpty)
                  Padding(
                    padding: const EdgeInsets.all(Space.lg),
                    child: Text(
                      t.noPaired,
                      style: TextStyle(color: p.textMuted),
                    ),
                  ),
                for (final d in link.paired)
                  ListTile(
                    leading: const IconBadge(icon: Icons.laptop_rounded),
                    title: Text(
                      d.name,
                      style: const TextStyle(fontWeight: FontWeight.w600),
                    ),
                    subtitle: Text(
                      '${d.fingerprint == link.pc ? t.connected : t.notConnectedShort} · ${t.deviceKey(d.short)}',
                      style: TextStyle(
                        color: p.textMuted,
                        fontSize: FontSizes.caption,
                      ),
                    ),
                    trailing: TextButton(
                      onPressed: () => forget(d),
                      style: TextButton.styleFrom(foregroundColor: p.danger),
                      child: Text(t.forget),
                    ),
                  ),
                ListTile(
                  leading: Icon(Icons.add_rounded, color: p.accent),
                  title: Text(
                    t.pairComputer,
                    style: TextStyle(
                      color: p.accent,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  onTap: () => Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => const PairingScreen(),
                    ),
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(height: Space.xl),
          _Title(t.permissionsTitle),
          GlassCard(
            padding: const EdgeInsets.all(Space.sm),
            child: ListTile(
              leading: const IconBadge(icon: Icons.shield_outlined),
              title: Text(
                t.permissionsTitle,
                style: const TextStyle(fontWeight: FontWeight.w600),
              ),
              subtitle: Text(
                t.permissionsIntro,
                style: TextStyle(
                  color: p.textMuted,
                  fontSize: FontSizes.caption,
                ),
              ),
              trailing: const Icon(Icons.chevron_right_rounded),
              onTap: () => Navigator.of(context).push(
                MaterialPageRoute<void>(
                  builder: (_) => const PermissionsPage(),
                ),
              ),
            ),
          ),
          const SizedBox(height: Space.xl),
          _Title(t.appearance),
          GlassCard(
            padding: const EdgeInsets.all(Space.lg),
            child: SegmentedButton<ThemeMode>(
              segments: [
                ButtonSegment(
                  value: ThemeMode.system,
                  label: Text(t.themeSystem),
                  icon: const Icon(Icons.brightness_auto_outlined),
                ),
                ButtonSegment(
                  value: ThemeMode.light,
                  label: Text(t.themeLight),
                  icon: const Icon(Icons.light_mode_outlined),
                ),
                ButtonSegment(
                  value: ThemeMode.dark,
                  label: Text(t.themeDark),
                  icon: const Icon(Icons.dark_mode_outlined),
                ),
              ],
              selected: {prefs.themeMode},
              showSelectedIcon: false,
              onSelectionChanged: (s) =>
                  ref.read(prefsProvider.notifier).setTheme(s.first),
            ),
          ),
          const SizedBox(height: Space.xl),
          _Title(t.about),
          GlassCard(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  t.version('0.2.0-rc.1'),
                  style: const TextStyle(fontWeight: FontWeight.w600),
                ),
                const SizedBox(height: Space.xs),
                Text(t.aboutBody, style: TextStyle(color: p.textMuted)),
                const SizedBox(height: Space.sm),
                Text(
                  t.deviceKey(link.shortFingerprint),
                  style: TextStyle(
                    color: p.textMuted,
                    fontSize: FontSizes.caption,
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _Title extends StatelessWidget {
  const _Title(this.text);
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(left: Space.xs, bottom: Space.md),
    child: Text(
      text.toUpperCase(),
      style: TextStyle(
        color: context.glass.textMuted,
        fontSize: FontSizes.caption,
        fontWeight: FontWeight.w600,
        letterSpacing: 0.6,
      ),
    ),
  );
}

/// Page des autorisations (accessible depuis l'accueil et les réglages).
class PermissionsPage extends ConsumerWidget {
  const PermissionsPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final t = AppLocalizations.of(context);
    return Scaffold(
      backgroundColor: Colors.transparent,
      appBar: AppBar(
        backgroundColor: Colors.transparent,
        title: Text(t.permissionsTitle),
      ),
      body: ListView(
        padding: const EdgeInsets.fromLTRB(
          Space.xl,
          Space.sm,
          Space.xl,
          Space.xxl,
        ),
        children: [
          Text(
            t.permissionsIntro,
            style: TextStyle(color: context.glass.textMuted),
          ),
          const SizedBox(height: Space.xl),
          const PermissionsList(),
        ],
      ),
    );
  }
}
