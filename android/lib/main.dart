import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import 'core/state/prefs.dart';
import 'core/theme/app_theme.dart';
import 'core/widgets/glass.dart';
import 'features/onboarding/ui/onboarding_screen.dart';
import 'features/shell/ui/shell_screen.dart';
import 'l10n/app_localizations.dart';
import 'src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  runApp(const ProviderScope(child: OsmoLinkApp()));
}

class OsmoLinkApp extends ConsumerWidget {
  const OsmoLinkApp({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final prefs = ref.watch(prefsProvider);
    return MaterialApp(
      onGenerateTitle: (context) => AppLocalizations.of(context).appTitle,
      debugShowCheckedModeBanner: false,
      theme: AppTheme.light(),
      darkTheme: AppTheme.dark(),
      themeMode: prefs.themeMode,
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      builder: (context, child) =>
          Aurora(child: child ?? const SizedBox.shrink()),
      home: !prefs.loaded
          ? const SizedBox.shrink()
          : prefs.onboarded
          ? const ShellScreen()
          : const OnboardingScreen(),
    );
  }
}
