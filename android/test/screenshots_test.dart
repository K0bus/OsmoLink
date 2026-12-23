// Captures d'écran de l'interface, rendues avec les vraies polices.
//
//   flutter test --update-goldens --dart-define=SCREENSHOTS=true test/screenshots_test.dart
//
// Les images vont dans test/screenshots/ (français) et test/screenshots/en/
// (anglais) : documentation et fiche F-Droid (fastlane/).
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:osmolink/core/state/link_controller.dart';
import 'package:osmolink/core/theme/app_theme.dart';
import 'package:osmolink/core/widgets/glass.dart';
import 'package:osmolink/features/onboarding/ui/onboarding_screen.dart';
import 'package:osmolink/features/pairing/ui/pairing_screen.dart';
import 'package:osmolink/features/shell/ui/shell_screen.dart';
import 'package:osmolink/l10n/app_localizations.dart';
import 'package:shared_preferences/shared_preferences.dart';

const _enabled = bool.fromEnvironment('SCREENSHOTS');

class _FakeLink extends LinkController {
  _FakeLink(this.initial);
  final LinkState initial;

  @override
  LinkState build() => initial;

  @override
  Future<void> start() async {}
}

Future<void> _loadFonts() async {
  // `flutter test` définit toujours FLUTTER_ROOT.
  final root =
      '${Platform.environment['FLUTTER_ROOT']}/bin/cache/artifacts/material_fonts';
  final roboto = FontLoader('Roboto');
  for (final w in ['Regular', 'Medium', 'Bold']) {
    roboto.addFont(
      File('$root/Roboto-$w.ttf')
          .readAsBytes()
          .then((b) => ByteData.view(b.buffer)),
    );
  }
  await roboto.load();
  final icons = FontLoader('MaterialIcons')
    ..addFont(
      File('$root/MaterialIcons-Regular.otf')
          .readAsBytes()
          .then((b) => ByteData.view(b.buffer)),
    );
  await icons.load();
}

const _perms = {
  'notifications': true,
  'sms': true,
  'calls': true,
  'contacts': true,
  'files': false,
  'post_notifications': true,
  'battery': false,
  'bluetooth': true,
  'accessibility': false,
};

final _connected = LinkState(
  started: true,
  fingerprint: '7c1d04afbb',
  pc: '3f2a91c0',
  pcName: 'atelier',
  paired: const [PairedComputer(fingerprint: '3f2a91c0dd', name: 'atelier')],
  permissions: _perms,
  transfers: const [
    Transfer(
      id: 1,
      name: 'Facture-décembre.pdf',
      incoming: false,
      progress: 0.64,
    ),
    Transfer(
      id: 2,
      name: 'IMG_20261218_183012.jpg',
      incoming: true,
      progress: 1,
      finished: true,
    ),
  ],
);

final _pairing = LinkState(
  started: true,
  fingerprint: '7c1d04afbb',
  permissions: _perms,
  found: const [
    FoundComputer(
      fingerprint: 'aa',
      name: 'atelier',
      addresses: ['192.168.1.20:47120'],
      trusted: false,
    ),
    FoundComputer(
      fingerprint: 'bb',
      name: 'portable-salon',
      addresses: ['192.168.1.34:47120'],
      trusted: false,
    ),
  ],
  pairing: const PairingProgress(name: 'atelier', code: '482 913'),
);

Future<void> _shot(
  WidgetTester tester,
  String name,
  Widget home,
  LinkState state,
  ThemeMode mode,
  Locale locale,
) async {
  tester.view.physicalSize = const Size(1080, 2340);
  tester.view.devicePixelRatio = 3;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      key: UniqueKey(),
      overrides: [linkProvider.overrideWith(() => _FakeLink(state))],
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: locale,
        theme: AppTheme.light(),
        darkTheme: AppTheme.dark(),
        themeMode: mode,
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        builder: (context, c) => Aurora(child: c!),
        home: home,
      ),
    ),
  );
  // Les indicateurs de progression animés empêchent pumpAndSettle.
  for (var i = 0; i < 20; i++) {
    await tester.pump(const Duration(milliseconds: 50));
  }
  await expectLater(
    find.byType(MaterialApp),
    matchesGoldenFile(
      locale.languageCode == 'fr'
          ? 'screenshots/$name.png'
          : 'screenshots/${locale.languageCode}/$name.png',
    ),
  );
}

void main() {
  setUpAll(_loadFonts);
  setUp(() => SharedPreferences.setMockInitialValues({'onboarded': true}));

  testWidgets('captures', skip: !_enabled, (tester) async {
    for (final locale in const [Locale('fr'), Locale('en')]) {
      for (final (mode, suffix) in [
        (ThemeMode.dark, 'sombre'),
        (ThemeMode.light, 'clair'),
      ]) {
        await _shot(
          tester,
          'accueil-$suffix',
          const ShellScreen(),
          _connected,
          mode,
          locale,
        );
        await _shot(
          tester,
          'appairage-$suffix',
          const PairingScreen(),
          _pairing,
          mode,
          locale,
        );
        await _shot(
          tester,
          'bienvenue-$suffix',
          const OnboardingScreen(),
          _connected,
          mode,
          locale,
        );
      }
    }
  });
}
