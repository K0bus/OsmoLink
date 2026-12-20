import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/state/link_controller.dart';
import '../../../core/theme/app_theme.dart';
import '../../../core/theme/tokens.g.dart';
import '../../../core/widgets/glass.dart';
import '../../../l10n/app_localizations.dart';

/// Liste des autorisations, chacune expliquée par la fonction qu'elle active.
class PermissionsList extends ConsumerWidget {
  const PermissionsList({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final t = AppLocalizations.of(context);
    final perms = ref.watch(linkProvider.select((s) => s.permissions));
    final items = <(String, IconData, String, String)>[
      (
        'notifications',
        Icons.notifications_none_rounded,
        t.permNotifications,
        t.permNotificationsDesc,
      ),
      ('sms', Icons.sms_outlined, t.permSms, t.permSmsDesc),
      ('calls', Icons.call_outlined, t.permCalls, t.permCallsDesc),
      (
        'contacts',
        Icons.person_outline_rounded,
        t.permContacts,
        t.permContactsDesc,
      ),
      ('files', Icons.folder_outlined, t.permFiles, t.permFilesDesc),
      (
        'post_notifications',
        Icons.campaign_outlined,
        t.permPostNotifications,
        t.permPostNotificationsDesc,
      ),
      (
        'battery',
        Icons.battery_charging_full_rounded,
        t.permBattery,
        t.permBatteryDesc,
      ),
      (
        'bluetooth',
        Icons.bluetooth_rounded,
        t.permBluetooth,
        t.permBluetoothDesc,
      ),
      (
        'accessibility',
        Icons.touch_app_outlined,
        t.permAccessibility,
        t.permAccessibilityDesc,
      ),
    ];
    return Column(
      children: [
        for (final (key, icon, title, desc) in items)
          if (perms.containsKey(key))
            Padding(
              padding: const EdgeInsets.only(bottom: Space.md),
              child: _PermissionTile(
                icon: icon,
                title: title,
                description: desc,
                granted: perms[key] ?? false,
                onTap: () => ref.read(linkProvider.notifier).request(key),
              ),
            ),
      ],
    );
  }
}

class _PermissionTile extends StatelessWidget {
  const _PermissionTile({
    required this.icon,
    required this.title,
    required this.description,
    required this.granted,
    required this.onTap,
  });

  final IconData icon;
  final String title;
  final String description;
  final bool granted;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final t = AppLocalizations.of(context);
    final p = context.glass;
    return GlassCard(
      padding: const EdgeInsets.all(Space.lg),
      radius: Radii.md,
      child: Row(
        children: [
          IconBadge(icon: icon),
          const SizedBox(width: Space.lg),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  title,
                  style: const TextStyle(fontWeight: FontWeight.w600),
                ),
                const SizedBox(height: 2),
                Text(
                  description,
                  style: TextStyle(
                    color: p.textMuted,
                    fontSize: FontSizes.caption,
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(width: Space.md),
          AnimatedSwitcher(
            duration: Motion.normal,
            child: granted
                ? GlassPill(
                    key: const ValueKey(true),
                    label: t.granted,
                    icon: Icons.check_rounded,
                    color: p.success,
                  )
                : FilledButton.tonal(
                    key: const ValueKey(false),
                    onPressed: onTap,
                    child: Text(t.grant),
                  ),
          ),
        ],
      ),
    );
  }
}
