import 'dart:convert';

import 'package:flutter/services.dart';

/// Accès au service natif (Kotlin + moteur Rust).
///
/// L'interface ne parle jamais au réseau elle-même : elle envoie des
/// commandes au service et écoute ses événements.
class NativeBridge {
  NativeBridge._();
  static final instance = NativeBridge._();

  static const _methods = MethodChannel('osmolink/native');
  static const _events = EventChannel('osmolink/events');

  late final Stream<Map<String, dynamic>> events = _events
      .receiveBroadcastStream()
      .map((e) => jsonDecode(e as String) as Map<String, dynamic>);

  /// Démarre le service ; renvoie l'empreinte de cet appareil.
  Future<String> start() async =>
      await _methods.invokeMethod<String>('start') ?? '';

  /// Commande du moteur (voir `android/rust/src/jni_api.rs`).
  Future<dynamic> command(String cmd, [Map<String, dynamic>? args]) async {
    final raw = await _methods.invokeMethod<String>(
      'command',
      jsonEncode({...?args, 'cmd': cmd}),
    );
    final res = jsonDecode(raw ?? '{}') as Map<String, dynamic>;
    if (res.containsKey('error')) throw NativeError(res['error'] as String);
    return res['ok'];
  }

  /// Envoie un message du protocole au PC connecté.
  Future<bool> send(String type, [Map<String, dynamic>? content]) async =>
      await _methods.invokeMethod<bool>(
        'send',
        jsonEncode({'t': type, 'c': ?content}),
      ) ??
      false;

  Future<Map<String, dynamic>> state() async =>
      jsonDecode(await _methods.invokeMethod<String>('state') ?? '{}')
          as Map<String, dynamic>;

  Future<Map<String, bool>> permissions() async {
    final m = await _methods.invokeMapMethod<String, bool>('permissions');
    return m ?? {};
  }

  Future<void> request(String group) => _methods.invokeMethod('request', group);

  Future<bool> sendClipboard() async =>
      await _methods.invokeMethod<bool>('sendClipboard') ?? false;

  Future<void> pickFiles() => _methods.invokeMethod('pickFiles');

  Future<String?> takePairLink() =>
      _methods.invokeMethod<String>('takePairLink');
}

class NativeError implements Exception {
  NativeError(this.message);
  final String message;
  @override
  String toString() => message;
}
