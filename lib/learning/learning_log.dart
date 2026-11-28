import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';

import '../app_log.dart';
import 'vocabulary.dart';

/// What a learner brought in or sent out: known words, exam lists, Anki
/// files, CSV, words sent to Anki.
enum LearningLogKind { knownWords, levelList, ankiFile, csv, ankiSend }

@immutable
class LearningLogEntry {
  const LearningLogEntry(this.kind, this.count, this.at, {this.detail = ''});

  final LearningLogKind kind;

  /// How many words it held.
  final int count;
  final DateTime at;

  /// A deck, a file's language: what tells two entries apart.
  final String detail;

  Map<String, Object?> toJson() => {
        'kind': kind.name,
        'count': count,
        'at': at.millisecondsSinceEpoch,
        if (detail.isNotEmpty) 'detail': detail,
      };

  static LearningLogEntry? fromJson(Object? json) {
    if (json is! Map) return null;
    final kind = LearningLogKind.values.where((k) => k.name == json['kind']).firstOrNull;
    final count = json['count'], at = json['at'], detail = json['detail'];
    if (kind == null || count is! int || at is! int) return null;
    final text = detail is String ? detail : '';
    return LearningLogEntry(kind, count.clamp(0, 10000000), DateTime.fromMillisecondsSinceEpoch(at),
        detail: text.length > 120 ? text.substring(0, 120) : text);
  }
}

/// The last [keep] imports and exports, newest first, for the learning
/// home's 最近导入 / 导出 card. A small file beside the vocabulary book.
class LearningLog extends ChangeNotifier {
  LearningLog(this.file);

  final File file;
  static const keep = 20;

  List<LearningLogEntry> get entries => List.unmodifiable(_entries);
  final _entries = <LearningLogEntry>[];
  Future<void>? _loading;
  Future<void> _saving = Future.value();

  Future<void> load() => _loading ??= _read();

  Future<void> _read() async {
    try {
      if (!await file.exists() || await file.length() > 64 * 1024) return;
      final json = jsonDecode(await file.readAsString());
      if (json is! List) return;
      _entries
        ..clear()
        ..addAll(json.map(LearningLogEntry.fromJson).whereType<LearningLogEntry>().take(keep));
      notifyListeners();
    } catch (e) {
      logWarn('Could not read the learning log: $e');
    }
  }

  /// Goes up with every change, so a sync can tell the log changed while
  /// it ran.
  int get revision => _revision;
  int _revision = 0;

  @override
  void notifyListeners() {
    _revision++;
    super.notifyListeners();
  }

  /// The log as it is kept on disk, for a backup or a sync.
  List<Object?> snapshot() => [for (final e in _entries) e.toJson()];

  /// Takes [doc], the log merged with another device's.
  Future<void> absorb(Object? doc) async {
    await load();
    if (doc is! List) return;
    _entries
      ..clear()
      ..addAll(doc.map(LearningLogEntry.fromJson).whereType<LearningLogEntry>().take(keep));
    notifyListeners();
    await _write();
  }

  Future<void> add(LearningLogKind kind, int count, {String detail = '', DateTime? at}) async {
    await load();
    _entries.insert(0, LearningLogEntry(kind, count, at ?? DateTime.now(), detail: detail));
    if (_entries.length > keep) _entries.removeRange(keep, _entries.length);
    notifyListeners();
    await _write();
  }

  Future<void> _write() async {
    final text = jsonEncode(snapshot());
    await (_saving = _saving.then((_) async {
      try {
        await file.parent.create(recursive: true);
        final temp = File('${file.path}.tmp');
        await temp.writeAsString(text, flush: true);
        await temp.rename(file.path);
      } catch (e) {
        logWarn('Could not save the learning log: $e');
      }
    }));
  }
}

final _logs = <String, LearningLog>{};

/// The log kept beside [book].
LearningLog learningLogOf(VocabularyBook book) => _logs.putIfAbsent(book.file.path,
    () => LearningLog(File('${book.file.parent.path}${Platform.pathSeparator}learning-log.json')));
