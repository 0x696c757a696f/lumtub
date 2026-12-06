import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'l10n/l10n.dart';

/// The app version, set by the release build with `--dart-define`.
const appVersion = String.fromEnvironment('LUMTUB_VERSION', defaultValue: '开发版');

/// How much goes into the log: each level keeps those above it too.
enum LogLevel {
  /// Nothing at all: no log file is written (and on Windows no crash dump).
  off('OFF  '),

  /// Failures the user notices, such as a video that will not play.
  error('ERROR'),

  /// Something went wrong and Lumtub worked around it.
  warn('WARN '),

  /// What Lumtub did: started, played, switched. The default.
  info('INFO '),

  /// Details for tracking a problem down, such as every lookup and timing.
  debug('DEBUG');

  const LogLevel(this.tag);

  /// The level as written in the log, padded to one width.
  final String tag;

  static LogLevel parse(Object? raw) => values.where((l) => l.name == raw).firstOrNull ?? info;
}

/// A small plain-text log in the app's `logs` folder, for diagnosing problems
/// on other people's computers. It stays on this computer and never contains
/// tokens or signed stream addresses.
class AppLog {
  AppLog(this.file, {int size = 0}) : _size = size;
  final File file;

  /// Bytes in [file], counted as lines are appended.
  int _size;

  /// The log of this run; null until [open] succeeds, and logging is then a
  /// no-op.
  static AppLog? current;

  static const maxBytes = 1024 * 1024;

  /// The least important level written; lines below it are dropped.
  /// Until the saved level is read at start, lines wait in memory, so
  /// with [LogLevel.off] not even the start is written.
  static LogLevel get level => _level;
  static LogLevel _level = LogLevel.info;
  static bool _levelKnown = false;
  static set level(LogLevel value) {
    _level = value;
    _levelKnown = true;
    final log = current;
    if (log == null) return;
    if (value == LogLevel.off) {
      log._pending.clear();
      log._timer?.cancel();
      log._timer = null;
    } else if (log._pending.isNotEmpty) {
      log._timer ??= Timer(flushDelay, () => unawaited(log.flush()));
    }
  }

  /// Starts the log, keeping the previous one as `lumtub.old.log` once it
  /// grows past [maxBytes].
  static Future<AppLog?> open(Directory directory) async {
    try {
      await directory.create(recursive: true);
      final file = File('${directory.path}${Platform.pathSeparator}lumtub.log');
      if (await file.exists() && await file.length() > maxBytes) {
        final previous = File('${directory.path}${Platform.pathSeparator}lumtub.old.log');
        if (await previous.exists()) await previous.delete();
        await file.rename(previous.path);
      }
      final log = current = AppLog(file, size: await file.exists() ? await file.length() : 0);
      _opened = true;
      for (final (at, level, message) in _early) {
        log.write(level, message, at: at);
      }
      _early.clear();
      // A start that never got as far as reading the saved level still
      // leaves its lines.
      Timer(const Duration(seconds: 10), () {
        if (!_levelKnown) level = _level;
      });
      return log;
    } on FileSystemException {
      return null;
    }
  }

  static const flushDelay = Duration(milliseconds: 200);

  /// Lines logged before [open], such as how long the first frame took or
  /// an error while the first page was built: written once the log is
  /// open, with the time they were logged.
  static final _early = <(DateTime, LogLevel, String)>[];
  static const _earlyKept = 100;
  static bool _opened = false;

  static void _log(LogLevel level, String message) {
    final log = current;
    if (log != null) return log.write(level, message);
    if (!_opened && _early.length < _earlyKept) _early.add((DateTime.now(), level, message));
  }

  final _pending = StringBuffer();
  Timer? _timer;

  /// Appends run one after another, so lines stay in order.
  Future<void> _writes = Future.value();

  /// Queues a line; lines are written together shortly after, or at once
  /// for errors, without blocking the caller.
  void write(LogLevel level, String message, {DateTime? at}) {
    if (level == LogLevel.off || level.index > AppLog.level.index || AppLog.level == LogLevel.off) {
      return;
    }
    _pending.write(
        '${(at ?? DateTime.now()).toIso8601String()} ${level.tag} ${redact(inEnglish(message))}\n');
    if (!_levelKnown) return;
    if (level == LogLevel.error) {
      unawaited(flush());
    } else {
      _timer ??= Timer(flushDelay, () => unawaited(flush()));
    }
  }

  /// Completes once every line written so far is on disk; call it before
  /// the app exits.
  Future<void> flush() {
    _timer?.cancel();
    _timer = null;
    if (_pending.isNotEmpty) {
      final text = _pending.toString();
      _pending.clear();
      _writes = _writes.then((_) async {
        try {
          await file.writeAsString(text, mode: FileMode.append, flush: true);
          _size += utf8.encode(text).length;
          // A long session rotates too, not only the next start.
          if (_size > maxBytes) {
            final previous = File('${file.parent.path}${Platform.pathSeparator}lumtub.old.log');
            if (await previous.exists()) await previous.delete();
            await file.rename(previous.path);
            _size = 0;
          }
        } on FileSystemException {
          // A full or locked disk must not break playback.
        }
      });
    }
    return _writes;
  }

  static final _secrets = [
    // OAuth values in queries, forms and JSON.
    RegExp(
        r'''((?:access_token|refresh_token|id_token|client_secret|code|token)["']?\s*[:=]\s*["']?)[^\s&"',}]+''',
        caseSensitive: false),
    RegExp(r'(Bearer\s+)\S+', caseSensitive: false),
  ];
  // Stream addresses are signed for one viewer and expire; the host is
  // enough to tell what failed.
  static final _streamUrl = RegExp(r'https?://([\w.-]*googlevideo\.com)/\S*');

  /// The native core's [redact], once the core has loaded; the patterns
  /// above cover the log until then, or without the core.
  static String Function(String message)? nativeRedact;

  static String redact(String message) {
    if (nativeRedact case final native?) return native(message);
    var text = message.replaceAllMapped(_streamUrl, (m) => 'https://${m[1]}/…');
    for (final pattern in _secrets) {
      text = text.replaceAllMapped(pattern, (m) => '${m[1]}***');
    }
    return text;
  }
}

void logInfo(String message) => AppLog._log(LogLevel.info, message);

void logWarn(String message) => AppLog._log(LogLevel.warn, message);

/// Detail only written with the debug level on; the message is not built
/// otherwise.
void logDebug(String Function() message) {
  if (AppLog.level == LogLevel.debug) AppLog._log(LogLevel.debug, message());
}

void logError(String message, [Object? error, StackTrace? stack]) => AppLog._log(
      LogLevel.error,
      [message, if (error != null) '$error', if (stack != null) '$stack'].join('\n'),
    );
