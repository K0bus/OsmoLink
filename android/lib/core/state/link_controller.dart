import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../native/native_bridge.dart';

/// Ordinateur découvert sur le réseau local (mDNS).
class FoundComputer {
  const FoundComputer({
    required this.fingerprint,
    required this.name,
    required this.addresses,
    required this.trusted,
  });

  final String fingerprint;
  final String name;
  final List<String> addresses;
  final bool trusted;
}

class PairedComputer {
  const PairedComputer({required this.fingerprint, required this.name});
  final String fingerprint;
  final String name;

  String get short => fingerprint.length >= 8
      ? '${fingerprint.substring(0, 4)}-${fingerprint.substring(4, 8)}'
            .toUpperCase()
      : fingerprint;
}

/// Appairage en cours : code à comparer avec celui du PC.
class PairingProgress {
  const PairingProgress({
    this.name = '',
    this.code,
    this.error,
    this.done = false,
  });
  final String name;
  final String? code;
  final String? error;
  final bool done;
}

class Transfer {
  const Transfer({
    required this.id,
    required this.name,
    required this.incoming,
    this.progress = 0,
    this.finished = false,
    this.error,
  });

  final int id;
  final String name;
  final bool incoming;
  final double progress;
  final bool finished;
  final String? error;

  Transfer copyWith({double? progress, bool? finished, String? error}) =>
      Transfer(
        id: id,
        name: name,
        incoming: incoming,
        progress: progress ?? this.progress,
        finished: finished ?? this.finished,
        error: error ?? this.error,
      );
}

class LinkState {
  const LinkState({
    this.started = false,
    this.fingerprint = '',
    this.pc,
    this.pcName = '',
    this.found = const [],
    this.paired = const [],
    this.pairing,
    this.transfers = const [],
    this.permissions = const {},
    this.notice,
  });

  final bool started;
  final String fingerprint;

  /// Empreinte du PC connecté, ou `null`.
  final String? pc;
  final String pcName;
  final List<FoundComputer> found;
  final List<PairedComputer> paired;
  final PairingProgress? pairing;
  final List<Transfer> transfers;
  final Map<String, bool> permissions;

  /// Message éphémère (clé de traduction + argument).
  final (String, String)? notice;

  bool get connected => pc != null;

  String get shortFingerprint => fingerprint.length >= 8
      ? '${fingerprint.substring(0, 4)}-${fingerprint.substring(4, 8)}'
            .toUpperCase()
      : '';

  LinkState copyWith({
    bool? started,
    String? fingerprint,
    String? Function()? pc,
    String? pcName,
    List<FoundComputer>? found,
    List<PairedComputer>? paired,
    PairingProgress? Function()? pairing,
    List<Transfer>? transfers,
    Map<String, bool>? permissions,
    (String, String)? Function()? notice,
  }) => LinkState(
    started: started ?? this.started,
    fingerprint: fingerprint ?? this.fingerprint,
    pc: pc != null ? pc() : this.pc,
    pcName: pcName ?? this.pcName,
    found: found ?? this.found,
    paired: paired ?? this.paired,
    pairing: pairing != null ? pairing() : this.pairing,
    transfers: transfers ?? this.transfers,
    permissions: permissions ?? this.permissions,
    notice: notice != null ? notice() : this.notice,
  );
}

final linkProvider = NotifierProvider<LinkController, LinkState>(
  LinkController.new,
);

/// État de la liaison, alimenté par les événements du service natif.
class LinkController extends Notifier<LinkState> {
  final _native = NativeBridge.instance;
  StreamSubscription<Map<String, dynamic>>? _sub;

  @override
  LinkState build() {
    ref.onDispose(() => _sub?.cancel());
    return const LinkState();
  }

  Future<void> start() async {
    if (state.started) return;
    _sub ??= _native.events.listen(_onEvent);
    final fp = await _native.start();
    final s = await _native.state();
    state = state.copyWith(
      started: true,
      fingerprint: fp,
      pc: () => s['pc'] as String?,
      pcName: s['pc_name'] as String? ?? '',
    );
    await refreshPaired();
    await refreshPermissions();
    final link = await _native.takePairLink();
    if (link != null) await pairWithLink(link);
  }

  Future<void> refreshPaired() async {
    try {
      final list = await _native.command('paired') as List<dynamic>;
      state = state.copyWith(
        paired: [
          for (final d in list.cast<Map<String, dynamic>>())
            if (d['kind'] == 'desktop' || d['kind'] == 'laptop')
              PairedComputer(
                fingerprint: d['fingerprint'] as String,
                name: d['name'] as String,
              ),
        ],
      );
    } catch (_) {}
  }

  Future<void> refreshPermissions() async {
    state = state.copyWith(permissions: await _native.permissions());
  }

  void _onEvent(Map<String, dynamic> e) {
    switch (e['event']) {
      case 'peer_connected':
        if (e['kind'] == 'desktop' || e['kind'] == 'laptop') {
          state = state.copyWith(
            pc: () => e['fingerprint'] as String,
            pcName: e['name'] as String,
          );
        }
      case 'peer_disconnected':
        if (e['fingerprint'] == state.pc) {
          state = state.copyWith(pc: () => null);
        }
      case 'discovered':
        final f = FoundComputer(
          fingerprint: e['fingerprint'] as String,
          name: e['name'] as String,
          addresses: (e['addresses'] as List).cast<String>(),
          trusted: e['trusted'] as bool,
        );
        state = state.copyWith(
          found: [
            for (final x in state.found)
              if (x.fingerprint != f.fingerprint) x,
            f,
          ],
        );
      case 'pairing_code':
        state = state.copyWith(
          pairing: () => PairingProgress(
            name: e['name'] as String,
            code: e['sas'] as String,
          ),
        );
      case 'paired':
        final d = e['device'] as Map<String, dynamic>;
        state = state.copyWith(
          pairing: () => PairingProgress(name: d['name'] as String, done: true),
        );
        refreshPaired();
      case 'pairing_failed':
        state = state.copyWith(
          pairing: () => PairingProgress(
            name: state.pairing?.name ?? '',
            error: e['reason'] as String,
          ),
        );
      case 'unpaired':
        refreshPaired();
      case 'transfer':
        _transfer(
          e,
          (t) => t.copyWith(
            progress: (e['total'] as num) > 0
                ? (e['done'] as num) / (e['total'] as num)
                : 0,
          ),
        );
      case 'transfer_finished':
        _transfer(
          e,
          (t) => t.copyWith(
            progress: 1,
            finished: true,
            error: e['error'] as String?,
          ),
        );
      case 'permissions' || 'resumed':
        refreshPermissions();
      case 'pair_link':
        pairWithLink(e['uri'] as String);
      case 'shared':
        state = state.copyWith(
          notice: () => ('shared_${e['kind']}', e['name'] as String? ?? ''),
        );
      case 'share_failed':
        state = state.copyWith(
          notice: () => ('share_failed', e['reason'] as String? ?? ''),
        );
    }
  }

  void _transfer(Map<String, dynamic> e, Transfer Function(Transfer) update) {
    final id = (e['id'] as num).toInt();
    final list = [...state.transfers];
    final i = list.indexWhere((t) => t.id == id);
    final base = i >= 0
        ? list[i]
        : Transfer(
            id: id,
            name: e['name'] as String,
            incoming: e['incoming'] as bool,
          );
    final next = update(base);
    if (i >= 0) {
      list[i] = next;
    } else {
      list.insert(0, next);
    }
    state = state.copyWith(transfers: list.take(30).toList());
  }

  void clearNotice() => state = state.copyWith(notice: () => null);

  void clearPairing() => state = state.copyWith(pairing: () => null);

  /// Appairage via un QR code (lien `osmolink://pair?...`).
  Future<void> pairWithLink(String uri) async {
    state = state.copyWith(pairing: () => const PairingProgress());
    try {
      final d = await _native.command('pair_uri', {
        'uri': uri.trim(),
      }) as Map<String, dynamic>;
      state = state.copyWith(
        pairing: () => PairingProgress(name: d['name'] as String, done: true),
      );
      await refreshPaired();
    } catch (e) {
      state = state.copyWith(
        pairing: () => PairingProgress(error: e.toString()),
      );
    }
  }

  /// Appairage par code : le PC doit confirmer que les codes correspondent.
  Future<void> pairWithComputer(FoundComputer c) async {
    state = state.copyWith(pairing: () => PairingProgress(name: c.name));
    final address = c.addresses.firstWhere(
      (a) => !a.startsWith('['),
      orElse: () => c.addresses.first,
    );
    try {
      await _native.command('pair_address', {'address': address});
    } catch (e) {
      state = state.copyWith(
        pairing: () => PairingProgress(name: c.name, error: e.toString()),
      );
    }
  }

  Future<void> pairWithAddress(String host) async {
    final address = host.contains(':') ? host : '$host:47120';
    state = state.copyWith(pairing: () => PairingProgress(name: host));
    try {
      await _native.command('pair_address', {'address': address});
    } catch (e) {
      state = state.copyWith(
        pairing: () => PairingProgress(name: host, error: e.toString()),
      );
    }
  }

  Future<void> forget(String fingerprint) async {
    await _native.command('unpair', {'fingerprint': fingerprint});
    await refreshPaired();
  }

  Future<void> reconnect() => _native.command('reconnect');

  Future<bool> sendClipboard() => _native.sendClipboard();

  Future<void> pickFiles() => _native.pickFiles();

  Future<void> request(String group) => _native.request(group);

  Future<bool> send(String type, [Map<String, dynamic>? content]) =>
      _native.send(type, content);
}
