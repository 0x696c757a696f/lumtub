import 'dart:async';
import 'dart:io';

import 'package:http/http.dart' as http;

import 'app_log.dart';
import 'bounded_get.dart';
import 'native_core.dart';

/// The signed trust policy (native core trust_policy.rs): changes to what
/// the app trusts between releases, published on the `trust-policy`
/// release. It can add Google keys to the pins, keep them past the built-in
/// date, distrust keys and bring a newer Certificate Transparency log list;
/// it cannot trust anything new. lumtub_core checks the signature (the
/// app's own update keys) and takes a policy only when it is newer than the
/// one in force, so an old one served again changes nothing.
class TrustPolicyUpdates {
  TrustPolicyUpdates({required http.Client client, required Directory data})
      : _client = client,
        _data = data;

  final http.Client _client;
  final Directory _data;
  Timer? _timer;
  bool _checking = false;

  static const name = 'lumtub-trust-policy.json';
  static const _base = 'https://github.com/0x696c757a696f/lumtub/releases/download/trust-policy';

  /// The most a policy and its signature may be (as the core).
  static const _maxPolicy = 2 << 20;
  static const _maxSignature = 1 << 16;

  File get _policy => File('${_data.path}${Platform.pathSeparator}$name');
  File get _signature => File('${_policy.path}.sig3');
  File get _checked => File('${_data.path}${Platform.pathSeparator}trust-policy-checked');

  /// Takes the policy kept from before, if any: at start, before the first
  /// connection.
  void load() {
    try {
      // A policy kept by a version before the `.sig3` has only older
      // signatures: fetch the policy again at the first check.
      for (final older in [File('${_policy.path}.sig'), File('${_policy.path}.sig2')]) {
        if (older.existsSync()) {
          older.deleteSync();
          if (_checked.existsSync()) _checked.deleteSync();
        }
      }
      if (!_policy.existsSync() || !_signature.existsSync()) return;
      final answer =
          NativeCore.trustPolicy(_policy.readAsBytesSync(), _signature.readAsBytesSync());
      if (answer == null) return;
      if (answer['ok'] == true) {
        logInfo('Trust policy version ${answer['version']} in force');
      } else {
        logWarn('The kept trust policy was not taken: ${answer['error']}');
      }
    } catch (e) {
      logWarn('Could not read the kept trust policy: $e');
    }
  }

  /// Checks now if a day has passed since the last check, then every few
  /// hours while [wanted] says so; [taken] runs after a newer policy was
  /// taken, to hand it to the TLS outside the core.
  void start({required bool Function() wanted, required Future<void> Function() taken}) {
    _timer?.cancel();
    void tick() {
      if (wanted()) unawaited(check(taken: taken));
    }

    tick();
    _timer = Timer.periodic(const Duration(hours: 3), (_) => tick());
  }

  void stop() => _timer?.cancel();

  Future<void> check({required Future<void> Function() taken, bool force = false}) async {
    if (_checking) return;
    _checking = true;
    try {
      if (!force &&
          await _checked.exists() &&
          DateTime.now().difference(await _checked.lastModified()) < const Duration(days: 1)) {
        return;
      }
      final headers = {'User-Agent': 'Lumtub/$appVersion'};
      final (signatureStatus, signature) = await getBounded(_client, Uri.parse('$_base/$name.sig3'),
              limit: _maxSignature, headers: headers)
          .timeout(const Duration(seconds: 30));
      if (signatureStatus == 404) {
        // None published yet.
        await _stamp();
        return;
      }
      if (signatureStatus != 200) throw HttpException('HTTP $signatureStatus for $name.sig3');
      if (await _signature.exists() && _same(await _signature.readAsBytes(), signature)) {
        logDebug(() => 'Trust policy is up to date');
        await _stamp();
        return;
      }
      final (status, policy) =
          await getBounded(_client, Uri.parse('$_base/$name'), limit: _maxPolicy, headers: headers)
              .timeout(const Duration(minutes: 1));
      if (status != 200) throw HttpException('HTTP $status for $name');
      final answer = NativeCore.trustPolicy(policy, signature);
      if (answer == null) return;
      if (answer['ok'] != true) throw FormatException('${answer['error']}');
      if (answer['newer'] == true) {
        await _data.create(recursive: true);
        await _keep(_policy, policy);
        await _keep(_signature, signature);
        logInfo('Trust policy version ${answer['version']} taken');
        await taken();
      }
      await _stamp();
    } catch (e) {
      logWarn('Could not update the trust policy: $e');
    } finally {
      _checking = false;
    }
  }

  Future<void> _stamp() async {
    await _data.create(recursive: true);
    await _checked.writeAsString(DateTime.now().toUtc().toIso8601String());
  }

  /// Writes [bytes] beside [file], then moves them over it.
  static Future<void> _keep(File file, List<int> bytes) async {
    final next = File('${file.path}.new');
    await next.writeAsBytes(bytes, flush: true);
    await next.rename(file.path);
  }

  static bool _same(List<int> a, List<int> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }
}
