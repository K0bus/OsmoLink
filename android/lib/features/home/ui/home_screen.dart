import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/state/link_controller.dart';
import '../../../core/theme/app_theme.dart';
import '../../../core/theme/tokens.g.dart';
import '../../../core/widgets/glass.dart';
import '../../../l10n/app_localizations.dart';
import '../../pairing/ui/pairing_screen.dart';
import '../../settings/ui/settings_screen.dart';

class HomeScreen extends ConsumerWidget {
  const HomeScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final t = AppLocalizations.of(context);
    final p = context.glass;
    final link = ref.watch(linkProvider);
    final ctl = ref.read(linkProvider.notifier);
    final missing = link.permissions.entries
        .where(
          (e) => !e.value && e.key != 'accessibility' && e.key != 'bluetooth',
        )
        .length;

    void toast(String text) =>
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(text)));

    return SafeArea(
      bottom: false,
      child: ListView(
        padding: const EdgeInsets.fromLTRB(Space.xl, Space.xl, Space.xl, 120),
        children: [
          Text(
            t.appTitle,
            style: const TextStyle(
              fontSize: FontSizes.headline,
              fontWeight: FontWeight.w700,
            ),
          ),
          const SizedBox(height: Space.xs),
          Text(t.homeGreeting, style: TextStyle(color: p.textMuted)),
          const SizedBox(height: Space.xl),
          AnimatedSwitcher(
            duration: Motion.normal,
            child: _StatusCard(
              key: ValueKey('${link.connected}-${link.paired.isEmpty}'),
              link: link,
            ),
          ),
          if (missing > 0) ...[
            const SizedBox(height: Space.lg),
            GlassCard(
              padding: const EdgeInsets.all(Space.lg),
              child: Row(
                children: [
                  Icon(Icons.shield_outlined, color: p.warning),
                  const SizedBox(width: Space.lg),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          t.permissionsMissingTitle,
                          style: const TextStyle(fontWeight: FontWeight.w600),
                        ),
                        Text(
                          t.permissionsMissingBody,
                          style: TextStyle(
                            color: p.textMuted,
                            fontSize: FontSizes.caption,
                          ),
                        ),
                      ],
                    ),
                  ),
                  TextButton(
                    onPressed: () => Navigator.of(context).push(
                      MaterialPageRoute<void>(
                        builder: (_) => const PermissionsPage(),
                      ),
                    ),
                    child: Text(t.review),
                  ),
                ],
              ),
            ),
          ],
          const SizedBox(height: Space.xl),
          _SectionTitle(t.quickActions),
          Row(
            children: [
              Expanded(
                child: _Action(
                  icon: Icons.content_paste_rounded,
                  label: t.sendClipboard,
                  enabled: link.connected,
                  onTap: () async {
                    final ok = await ctl.sendClipboard();
                    toast(ok ? t.clipboardSent : t.clipboardEmpty);
                  },
                ),
              ),
              const SizedBox(width: Space.md),
              Expanded(
                child: _Action(
                  icon: Icons.upload_file_rounded,
                  label: t.sendFiles,
                  enabled: link.connected,
                  onTap: ctl.pickFiles,
                ),
              ),
            ],
          ),
          const SizedBox(height: Space.md),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: Space.xs),
            child: Text(
              t.shareHint,
              style: TextStyle(color: p.textMuted, fontSize: FontSizes.caption),
            ),
          ),
          if (link.transfers.isNotEmpty) ...[
            const SizedBox(height: Space.xl),
            _SectionTitle(t.transfers),
            GlassCard(
              padding: const EdgeInsets.symmetric(
                vertical: Space.sm,
                horizontal: Space.lg,
              ),
              child: Column(
                children: [
                  for (final tr in link.transfers.take(6))
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: Space.sm),
                      child: Row(
                        children: [
                          Icon(
                            tr.incoming
                                ? Icons.download_rounded
                                : Icons.upload_rounded,
                            color: tr.error != null ? p.danger : p.accent,
                            size: 20,
                          ),
                          const SizedBox(width: Space.md),
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  tr.name,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                ),
                                const SizedBox(height: 4),
                                if (!tr.finished)
                                  ClipRRect(
                                    borderRadius: BorderRadius.circular(4),
                                    child: LinearProgressIndicator(
                                      value: tr.progress,
                                      minHeight: 4,
                                    ),
                                  )
                                else
                                  Text(
                                    tr.error != null
                                        ? t.failed
                                        : (tr.incoming ? t.received : t.sent),
                                    style: TextStyle(
                                      color: tr.error != null
                                          ? p.danger
                                          : p.textMuted,
                                      fontSize: FontSizes.caption,
                                    ),
                                  ),
                              ],
                            ),
                          ),
                        ],
                      ),
                    ),
                ],
              ),
            ),
          ],
          const SizedBox(height: Space.xl),
          GlassCard(
            padding: const EdgeInsets.all(Space.lg),
            child: Row(
              children: [
                const IconBadge(icon: Icons.smartphone_rounded),
                const SizedBox(width: Space.lg),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        t.thisDevice,
                        style: const TextStyle(fontWeight: FontWeight.w600),
                      ),
                      const SizedBox(height: 2),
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
          ),
        ],
      ),
    );
  }
}

class _StatusCard extends ConsumerWidget {
  const _StatusCard({super.key, required this.link});

  final LinkState link;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final t = AppLocalizations.of(context);
    final p = context.glass;
    final (icon, title, body) = link.connected
        ? (
            Icons.laptop_chromebook_rounded,
            t.connectedTo(link.pcName),
            t.connectedBody,
          )
        : link.paired.isEmpty
        ? (Icons.laptop_rounded, t.noComputerTitle, t.noComputerBody)
        : (Icons.wifi_find_rounded, t.searchingTitle, t.searchingBody);
    return GlassCard(
      strong: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              IconBadge(icon: icon, size: 48),
              const Spacer(),
              if (link.connected)
                GlassPill(
                  label: t.connected,
                  icon: Icons.check_rounded,
                  color: p.success,
                ),
            ],
          ),
          const SizedBox(height: Space.lg),
          Text(
            title,
            style: const TextStyle(
              fontSize: FontSizes.title,
              fontWeight: FontWeight.w700,
            ),
          ),
          const SizedBox(height: Space.xs),
          Text(body, style: TextStyle(color: p.textMuted)),
          if (!link.connected) ...[
            const SizedBox(height: Space.xl),
            Row(
              children: [
                Expanded(
                  child: FilledButton.icon(
                    onPressed: () => Navigator.of(context).push(
                      MaterialPageRoute<void>(
                        builder: (_) => const PairingScreen(),
                      ),
                    ),
                    icon: const Icon(Icons.add_link_rounded),
                    label: Text(t.pairComputer),
                  ),
                ),
                if (link.paired.isNotEmpty) ...[
                  const SizedBox(width: Space.sm),
                  OutlinedButton(
                    onPressed: () =>
                        ref.read(linkProvider.notifier).reconnect(),
                    child: Text(t.reconnect),
                  ),
                ],
              ],
            ),
          ],
        ],
      ),
    );
  }
}

class _SectionTitle extends StatelessWidget {
  const _SectionTitle(this.text);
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

class _Action extends StatelessWidget {
  const _Action({
    required this.icon,
    required this.label,
    required this.enabled,
    required this.onTap,
  });

  final IconData icon;
  final String label;
  final bool enabled;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final p = context.glass;
    return AnimatedOpacity(
      duration: Motion.normal,
      opacity: enabled ? 1 : 0.45,
      child: Pressable(
        onTap: enabled ? onTap : null,
        semanticLabel: label,
        child: GlassCard(
          radius: Radii.md,
          padding: const EdgeInsets.all(Space.lg),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Icon(icon, color: p.accent),
              const SizedBox(height: Space.md),
              Text(label, style: const TextStyle(fontWeight: FontWeight.w600)),
            ],
          ),
        ),
      ),
    );
  }
}
