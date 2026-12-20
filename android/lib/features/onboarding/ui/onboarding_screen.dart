import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../../core/state/link_controller.dart';
import '../../../core/state/prefs.dart';
import '../../../core/theme/app_theme.dart';
import '../../../core/theme/tokens.g.dart';
import '../../../l10n/app_localizations.dart';
import 'permissions_list.dart';

/// Premier lancement : présentation et autorisations, une par une.
class OnboardingScreen extends ConsumerStatefulWidget {
  const OnboardingScreen({super.key});

  @override
  ConsumerState<OnboardingScreen> createState() => _OnboardingScreenState();
}

class _OnboardingScreenState extends ConsumerState<OnboardingScreen> {
  @override
  void initState() {
    super.initState();
    ref.read(linkProvider.notifier).start();
  }

  @override
  Widget build(BuildContext context) {
    final t = AppLocalizations.of(context);
    final p = context.glass;
    return Scaffold(
      backgroundColor: Colors.transparent,
      body: SafeArea(
        child: Column(
          children: [
            Expanded(
              child: ListView(
                padding: const EdgeInsets.fromLTRB(
                  Space.xl,
                  Space.xxl,
                  Space.xl,
                  Space.xl,
                ),
                children: [
                  Align(
                    alignment: Alignment.centerLeft,
                    child: Container(
                      width: 64,
                      height: 64,
                      alignment: Alignment.center,
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(20),
                        gradient: LinearGradient(colors: [p.accent, p.aurora2]),
                      ),
                      child: const Icon(
                        Icons.link_rounded,
                        color: Colors.white,
                        size: 32,
                      ),
                    ),
                  ),
                  const SizedBox(height: Space.xl),
                  Text(
                    t.onboardingTitle,
                    style: const TextStyle(
                      fontSize: FontSizes.headline,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  const SizedBox(height: Space.sm),
                  Text(
                    t.onboardingBody,
                    style: TextStyle(
                      color: p.textMuted,
                      fontSize: FontSizes.bodyLarge,
                    ),
                  ),
                  const SizedBox(height: Space.xl),
                  const PermissionsList(),
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(
                Space.xl,
                0,
                Space.xl,
                Space.xl,
              ),
              child: SizedBox(
                width: double.infinity,
                child: FilledButton(
                  onPressed: () =>
                      ref.read(prefsProvider.notifier).setOnboarded(),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(vertical: Space.sm),
                    child: Text(t.onboardingContinue),
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
