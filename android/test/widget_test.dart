import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:osmolink/core/theme/app_theme.dart';
import 'package:osmolink/core/theme/tokens.g.dart';
import 'package:osmolink/core/widgets/glass.dart';
import 'package:osmolink/core/state/link_controller.dart';
import 'package:osmolink/features/remote/ui/remote_screen.dart';
import 'package:osmolink/features/settings/ui/settings_screen.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:osmolink/l10n/app_localizations.dart';

Widget _app(
  Widget child, {
  Locale locale = const Locale('fr'),
  ThemeMode mode = ThemeMode.light,
}) => ProviderScope(
  child: MaterialApp(
    locale: locale,
    theme: AppTheme.light(),
    darkTheme: AppTheme.dark(),
    themeMode: mode,
    localizationsDelegates: AppLocalizations.localizationsDelegates,
    supportedLocales: AppLocalizations.supportedLocales,
    builder: (context, c) => Aurora(child: c!),
    home: Scaffold(body: child),
  ),
);

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({}));

  testWidgets('réglages traduits en français', (tester) async {
    await tester.pumpWidget(_app(const SettingsScreen()));
    await tester.pumpAndSettle();
    expect(
      find.text('Aucun ordinateur appairé pour l\'instant.'),
      findsOneWidget,
    );
  });

  testWidgets('et en anglais', (tester) async {
    await tester.pumpWidget(
      _app(const SettingsScreen(), locale: const Locale('en')),
    );
    await tester.pumpAndSettle();
    expect(find.text('No paired computer yet.'), findsOneWidget);
  });

  testWidgets('le pavé tactile est désactivé sans PC', (tester) async {
    await tester.pumpWidget(_app(const RemoteScreen()));
    await tester.pumpAndSettle();
    expect(
      find.text('Connecte un ordinateur pour l\'utiliser.'),
      findsOneWidget,
    );
  });

  test('empreinte courte', () {
    const s = LinkState(fingerprint: '3f2a91c0aa');
    expect(s.shortFingerprint, '3F2A-91C0');
    expect(s.connected, isFalse);
  });

  testWidgets('la palette sombre est appliquée en thème sombre', (
    tester,
  ) async {
    late PaletteOsmoLink palette;
    await tester.pumpWidget(
      _app(
        Builder(
          builder: (context) {
            palette = context.glass;
            return const SizedBox();
          },
        ),
        mode: ThemeMode.dark,
      ),
    );
    await tester.pumpAndSettle();
    expect(palette.background, PaletteOsmoLink.dark.background);
  });

  test('interpolation de thème aux extrémités', () {
    const a = GlassTheme(PaletteOsmoLink.light),
        b = GlassTheme(PaletteOsmoLink.dark);
    expect(a.lerp(b, 1).palette.accent, PaletteOsmoLink.dark.accent);
    expect(a.lerp(b, 0).palette.accent, PaletteOsmoLink.light.accent);
  });
}
