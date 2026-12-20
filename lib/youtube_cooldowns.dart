import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'app_directories.dart';
import 'app_log.dart';

/// The pauses Lumtub takes after YouTube refused this network (a "not a
/// bot" check or 429), kept across starts: a restart, or a crash, used to
/// begin asking at once and was refused again within seconds, which keeps
/// the address flagged longer (REQUIREMENTS.md section 6: bot checks back
/// off and are never hammered).
///
/// Each pause has a name and an end, saved as UTC in a small JSON file and
/// written whole, atomically, on each change. The ends are wall-clock
/// times, so a clock moved forward ends a pause early and one moved back
/// could stretch it: on reading, a pause that ends more than [longest]
/// from now is dropped.
class YoutubeCooldowns {
  YoutubeCooldowns._(this._file, this._until);

  /// A store that keeps nothing on disk, for a run without a data folder.
  YoutubeCooldowns.inMemory()
      : _file = null,
        _until = {};

  final File? _file;
  final Map<String, DateTime> _until;

  /// No pause Lumtub takes lasts longer (the longest is 30 minutes).
  static const longest = Duration(hours: 1);

  /// The most names kept, against a file someone else filled.
  static const _most = 32;

  /// Reads the pauses saved in [file]; a missing or broken file is a start
  /// without pauses. The file is a few hundred bytes; at most 64 KiB is read.
  static Future<YoutubeCooldowns> open(File file, {DateTime? now}) async {
    final until = <String, DateTime>{};
    try {
      if (await file.exists() && await file.length() <= 64 << 10) {
        final at = now ?? DateTime.now();
        if (jsonDecode(await file.readAsString()) case final Map<String, Object?> saved) {
          for (final MapEntry(:key, :value) in saved.entries) {
            if (until.length >= _most) break;
            if (value is! String) continue;
            final end = DateTime.tryParse(value);
            if (end == null || !end.isAfter(at) || end.difference(at) > longest) continue;
            until[key] = end;
          }
        }
      }
    } catch (e) {
      logWarn('Could not read the saved pauses after YouTube refusals: $e');
    }
    if (until.isNotEmpty) {
      logInfo('Pauses after YouTube refusals still running: ${until.keys.join(', ')}');
    }
    return YoutubeCooldowns._(file, until);
  }

  /// When the pause [name] ends, if it runs now.
  DateTime? until(String name, {DateTime? now}) {
    final end = _until[name];
    if (end == null) return null;
    if (end.isAfter(now ?? DateTime.now())) return end;
    _until.remove(name);
    return null;
  }

  /// Starts, moves or (with null) ends the pause [name].
  void set(String name, DateTime? end) {
    final was = _until[name];
    if (end == null) {
      if (was == null) return;
      _until.remove(name);
    } else {
      if (was == end) return;
      _until[name] = end;
    }
    final file = _file;
    if (file == null) return;
    final text = jsonEncode({
      for (final MapEntry(:key, :value) in _until.entries) key: value.toUtc().toIso8601String(),
    });
    // One write at a time, in order: two at once could leave the older.
    _saved = _saved.then((_) => writeFileAtomic(file, text).then((_) {},
        onError: (Object e) => logWarn('Could not save the pauses after YouTube refusals: $e')));
  }

  Future<void> _saved = Future.value();

  /// Done once every pause set so far is on disk.
  Future<void> get saved => _saved;
}
