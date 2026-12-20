import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/state/link_controller.dart';
import '../../../core/theme/app_theme.dart';
import '../../../core/theme/tokens.g.dart';
import '../../../core/widgets/glass.dart';
import '../../../l10n/app_localizations.dart';

/// Appairage : ordinateurs trouvés sur le Wi-Fi (code à comparer), lien du
/// QR code, ou adresse saisie à la main.
class PairingScreen extends ConsumerStatefulWidget {
  const PairingScreen({super.key});

  @override
  ConsumerState<PairingScreen> createState() => _PairingScreenState();
}

class _PairingScreenState extends ConsumerState<PairingScreen> {
  final _link = TextEditingController();
  final _address = TextEditingController();

  @override
  void dispose() {
    _link.dispose();
    _address.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final t = AppLocalizations.of(context);
    final p = context.glass;
    final link = ref.watch(linkProvider);
    final ctl = ref.read(linkProvider.notifier);
    final paired = {for (final d in link.paired) d.fingerprint};

    return Scaffold(
      backgroundColor: Colors.transparent,
      appBar: AppBar(
        backgroundColor: Colors.transparent,
        title: Text(t.pairingTitle),
      ),
      body: Stack(
        children: [
          ListView(
            padding: const EdgeInsets.fromLTRB(
              Space.xl,
              Space.sm,
              Space.xl,
              Space.xxl,
            ),
            children: [
              _Title(t.pairingNearby),
              GlassCard(
                padding: const EdgeInsets.all(Space.sm),
                child: link.found.isEmpty
                    ? Padding(
                        padding: const EdgeInsets.all(Space.lg),
                        child: Row(
                          children: [
                            const SizedBox(
                              width: 18,
                              height: 18,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            ),
                            const SizedBox(width: Space.lg),
                            Expanded(
                              child: Text(
                                t.pairingSearching,
                                style: TextStyle(color: p.textMuted),
                              ),
                            ),
                          ],
                        ),
                      )
                    : Column(
                        children: [
                          for (final c in link.found)
                            ListTile(
                              shape: RoundedRectangleBorder(
                                borderRadius: BorderRadius.circular(Radii.md),
                              ),
                              leading: const IconBadge(
                                icon: Icons.laptop_rounded,
                              ),
                              title: Text(
                                c.name,
                                style: const TextStyle(
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                              subtitle: Text(
                                paired.contains(c.fingerprint)
                                    ? t.alreadyPaired
                                    : c.addresses.first,
                                style: TextStyle(
                                  color: p.textMuted,
                                  fontSize: FontSizes.caption,
                                ),
                              ),
                              trailing: const Icon(Icons.chevron_right_rounded),
                              onTap: paired.contains(c.fingerprint)
                                  ? null
                                  : () => ctl.pairWithComputer(c),
                            ),
                        ],
                      ),
              ),
              const SizedBox(height: Space.xl),
              _Title(t.pairingQrTitle),
              GlassCard(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(t.pairingQrBody, style: TextStyle(color: p.textMuted)),
                    const SizedBox(height: Space.lg),
                    TextField(
                      controller: _link,
                      decoration: InputDecoration(
                        hintText: t.pairingLinkHint,
                        prefixIcon: const Icon(Icons.link_rounded),
                      ),
                      onSubmitted: (v) => ctl.pairWithLink(v),
                    ),
                    const SizedBox(height: Space.md),
                    Align(
                      alignment: Alignment.centerRight,
                      child: FilledButton(
                        onPressed: () => ctl.pairWithLink(_link.text),
                        child: Text(t.pairingCheck),
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: Space.xl),
              _Title(t.pairingManual),
              GlassCard(
                child: Row(
                  children: [
                    Expanded(
                      child: TextField(
                        controller: _address,
                        keyboardType: TextInputType.url,
                        decoration: InputDecoration(
                          hintText: t.pairingAddressHint,
                          prefixIcon: const Icon(Icons.lan_outlined),
                        ),
                        onSubmitted: (v) => ctl.pairWithAddress(v.trim()),
                      ),
                    ),
                    const SizedBox(width: Space.md),
                    FilledButton.tonal(
                      onPressed: () =>
                          ctl.pairWithAddress(_address.text.trim()),
                      child: Text(t.pairingConnect),
                    ),
                  ],
                ),
              ),
            ],
          ),
          if (link.pairing != null) _PairingSheet(progress: link.pairing!),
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

/// Feuille d'appairage : attente, code à comparer, succès ou échec.
class _PairingSheet extends ConsumerWidget {
  const _PairingSheet({required this.progress});

  final PairingProgress progress;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final t = AppLocalizations.of(context);
    final p = context.glass;
    final ctl = ref.read(linkProvider.notifier);
    final (Widget top, String title, String? body) = switch (progress) {
      PairingProgress(error: final String e) => (
        Icon(Icons.error_outline_rounded, size: 48, color: p.danger),
        t.pairingFailed(e),
        null,
      ),
      PairingProgress(done: true) => (
        Icon(Icons.check_circle_rounded, size: 48, color: p.success),
        t.pairingDone(progress.name),
        t.pairingDoneBody,
      ),
      PairingProgress(code: final String code) => (
        Text(
          code,
          style: TextStyle(
            fontSize: 40,
            fontWeight: FontWeight.w700,
            letterSpacing: 4,
            color: p.text,
          ),
        ),
        t.pairingCompare(progress.name),
        null,
      ),
      _ => (
        const SizedBox(
          width: 36,
          height: 36,
          child: CircularProgressIndicator(),
        ),
        t.pairingWaiting,
        null,
      ),
    };
    final finished = progress.done || progress.error != null;
    return Positioned.fill(
      child: ColoredBox(
        color: Colors.black.withValues(alpha: 0.35),
        child: SafeArea(
          child: Align(
            alignment: Alignment.bottomCenter,
            child: Padding(
              padding: const EdgeInsets.all(Space.lg),
              child: GlassCard(
                strong: true,
                blur: true,
                radius: Radii.xl,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    const SizedBox(height: Space.sm),
                    top,
                    const SizedBox(height: Space.lg),
                    Text(
                      title,
                      textAlign: TextAlign.center,
                      style: const TextStyle(
                        fontSize: FontSizes.bodyLarge,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    if (body != null) ...[
                      const SizedBox(height: Space.sm),
                      Text(
                        body,
                        textAlign: TextAlign.center,
                        style: TextStyle(color: p.textMuted),
                      ),
                    ],
                    const SizedBox(height: Space.xl),
                    SizedBox(
                      width: double.infinity,
                      child: finished
                          ? FilledButton(
                              onPressed: () {
                                ctl.clearPairing();
                                if (progress.done) {
                                  Navigator.of(context).maybePop();
                                }
                              },
                              child: Text(t.close),
                            )
                          : OutlinedButton(
                              onPressed: ctl.clearPairing,
                              child: Text(t.cancel),
                            ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
