import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:isolate';

import 'package:flutter/services.dart';

import 'app_log.dart';
import 'native_core.dart';

/// A PO token and the visitor identity it was minted for; yt-dlp asks
/// YouTube as that visitor with it.
typedef PoToken = ({String visitor, String token});

/// PO tokens, the proof of a real browser YouTube asks for on networks it
/// distrusts. Made only after YouTube refused this network, never for
/// normal playback, and kept for hours (crates/lumtub-extractor/src/pot.rs) so a
/// video played in the background or after a restart needs no WebView.
///
/// Making one opens a hidden WebView in a blank page through the
/// platform's `lumtub/botguard` channel, runs Google's BotGuard script in
/// it (assets/botguard/botguard.js) and closes it again; lumtub_core does
/// every request. Where the platform has no WebView, or it fails, there is
/// no token and playback goes on as before.
class PoTokens {
  PoTokens({required this.folder, this.proxy, MethodChannel? channel})
      : _channel = channel ?? const MethodChannel('lumtub/botguard');

  /// Where the token is kept.
  final String folder;

  /// The proxy in use: a token is only used on the network it was made on.
  final String? Function()? proxy;

  final MethodChannel _channel;

  /// Whether this platform has the WebView channel.
  static bool get supported => Platform.isAndroid || Platform.isIOS || Platform.isMacOS;

  Future<PoToken?>? _making;
  int _failures = 0;

  /// After this many failed tries no more are made until the app restarts:
  /// the WebView or Google's flow is not working here.
  static const tries = 3;

  /// The token last handed out, for runs that cannot wait.
  PoToken? last;

  /// A token for this network: the kept one while it lasts, else a new one.
  /// Null when none can be made. At most one is made at a time.
  Future<PoToken?> get() => _making ??= _get().whenComplete(() => _making = null);

  Future<PoToken?> _get() async {
    final network = proxy?.call() ?? '';
    final folder = this.folder;
    final kept =
        await Isolate.run(() => NativeCore.pot('cached', {'folder': folder, 'proxy': network}));
    if (kept case {'visitor': final String visitor, 'token': final String token}) {
      return last = (visitor: visitor, token: token);
    }
    if (!supported || _failures >= tries) return null;
    final watch = Stopwatch()..start();
    try {
      final made = await _make(network).timeout(const Duration(seconds: 40));
      _failures = 0;
      logInfo(
          'Made a PO token in ${watch.elapsedMilliseconds} ms (${made.token.substring(0, 6)}…)');
      return last = made;
    } catch (e) {
      _failures++;
      logWarn('Could not make a PO token ($_failures of $tries tries): $e');
      return null;
    } finally {
      unawaited(_channel
          .invokeMethod<void>('close')
          .catchError((Object e) => logDebug(() => 'Could not close the BotGuard page: $e')));
    }
  }

  Future<PoToken> _make(String network) async {
    final script = await rootBundle.loadString('assets/botguard/botguard.js');
    final challenge = _checked(await Isolate.run(() => NativeCore.pot('challenge', const {})));
    final visitor = challenge['visitor'] as String;
    final answer = await _run(
        script,
        'return await lumtubPot.answer(${_js({
              'script': challenge['script'],
              'program': challenge['program'],
              'globalName': challenge['globalName'],
            })});');
    final integrity =
        _checked(await Isolate.run(() => NativeCore.pot('integrity', {'answer': answer})));
    final token = await _run(script,
        'return await lumtubPot.mint(${_js(integrity['integrityToken'])}, ${_js(visitor)});');
    final folder = this.folder;
    _checked(await Isolate.run(() => NativeCore.pot('keep', {
          'folder': folder,
          'proxy': network,
          'visitor': visitor,
          'token': token,
          'seconds': integrity['seconds'],
        })));
    return (visitor: visitor, token: token);
  }

  /// Runs the async function [body] in the BotGuard page, after
  /// [script] (which defines `lumtubPot` once), and answers its string.
  Future<String> _run(String script, String body) async {
    final answer = await _channel.invokeMethod<String>('run', {'script': '$script\n$body'});
    if (answer == null || answer.isEmpty) throw StateError('The BotGuard page answered nothing');
    return answer;
  }

  /// [value] as a JavaScript literal.
  static String _js(Object? value) => const JsonEncoder().convert(value);

  static Map<String, dynamic> _checked(Map<String, dynamic> answer) {
    if (answer['error'] case final String error) throw StateError(error);
    return answer;
  }

  /// Drops the kept token after YouTube refused it.
  Future<void> forget() async {
    last = null;
    final folder = this.folder;
    await Isolate.run(() => NativeCore.pot('forget', {'folder': folder}));
  }
}
