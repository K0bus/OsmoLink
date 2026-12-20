import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

class Prefs {
  const Prefs({
    this.themeMode = ThemeMode.system,
    this.onboarded = false,
    this.loaded = false,
  });

  final ThemeMode themeMode;

  /// L'écran d'accueil a été vu ; relu aussi par BootReceiver (Kotlin).
  final bool onboarded;
  final bool loaded;
}

final prefsProvider = NotifierProvider<PrefsController, Prefs>(
  PrefsController.new,
);

class PrefsController extends Notifier<Prefs> {
  SharedPreferences? _sp;

  @override
  Prefs build() {
    _load();
    return const Prefs();
  }

  Future<void> _load() async {
    final sp = _sp = await SharedPreferences.getInstance();
    state = Prefs(
      themeMode: ThemeMode.values[(sp.getInt('theme') ?? 0).clamp(0, 2)],
      onboarded: sp.getBool('onboarded') ?? false,
      loaded: true,
    );
  }

  Future<void> setTheme(ThemeMode m) async {
    state = Prefs(themeMode: m, onboarded: state.onboarded, loaded: true);
    await _sp?.setInt('theme', m.index);
  }

  Future<void> setOnboarded() async {
    state = Prefs(themeMode: state.themeMode, onboarded: true, loaded: true);
    await _sp?.setBool('onboarded', true);
  }
}
