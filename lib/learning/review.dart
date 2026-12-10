import 'dart:collection';
import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:math' as math;

import 'package:ffi/ffi.dart';
import 'package:flutter/foundation.dart';

import '../app_directories.dart' show writeFileAtomic;
import '../app_log.dart';
import '../l10n/l10n.dart';
import '../models.dart' show VideoItem;
import '../native_core.dart';
import 'device_id.dart';
import 'encoded_rows.dart';
import 'vocabulary.dart';

/// How well a word came back in review.
enum ReviewGrade {
  again(1),
  hard(2),
  good(3),
  easy(4);

  const ReviewGrade(this.value);
  final int value;
}

/// Where a word stands in review (FSRS-7): how long it is likely to be
/// remembered ([stability] and the faster trace [stabilityFast], in
/// days), how hard it is ([difficulty], 1 to 10), and when it is next due.
@immutable
class ReviewState {
  const ReviewState({
    required this.stability,
    required this.stabilityFast,
    required this.difficulty,
    required this.due,
    required this.last,
    this.reps = 0,
    this.lapses = 0,
  });

  final double stability;
  final double stabilityFast;
  final double difficulty;
  final DateTime due;
  final DateTime last;
  final int reps;
  final int lapses;

  ReviewState copyWith({DateTime? due}) => ReviewState(
      stability: stability,
      stabilityFast: stabilityFast,
      difficulty: difficulty,
      due: due ?? this.due,
      last: last,
      reps: reps,
      lapses: lapses);

  /// Remembered for three weeks or more at a time: no longer a new word.
  bool get known => stability >= 21;

  Map<String, Object?> toJson() => {
        's': double.parse(stability.toStringAsFixed(4)),
        'sf': double.parse(stabilityFast.toStringAsFixed(4)),
        'd': double.parse(difficulty.toStringAsFixed(4)),
        'due': due.toUtc().toIso8601String(),
        'last': last.toUtc().toIso8601String(),
        'reps': reps,
        'lapses': lapses,
        'v': Fsrs.version,
      };

  /// The state as the core reads it, times in ms.
  Map<String, Object?> toCore() => {
        's': stability,
        'sf': stabilityFast,
        'd': difficulty,
        'reps': reps,
        'lapses': lapses,
        'last': last.millisecondsSinceEpoch,
        'due': due.millisecondsSinceEpoch,
      };

  /// A state read back; one kept before FSRS-7 (no fast trace) is none,
  /// and its word starts again.
  static ReviewState? fromJson(Object? json) {
    if (json is! Map) return null;
    final s = json['s'], sf = json['sf'], d = json['d'];
    final due = DateTime.tryParse('${json['due']}'), last = DateTime.tryParse('${json['last']}');
    if (s is! num ||
        sf is! num ||
        d is! num ||
        due == null ||
        last == null ||
        !s.isFinite ||
        s <= 0 ||
        !sf.isFinite ||
        sf <= 0 ||
        !d.isFinite) {
      return null;
    }
    return ReviewState(
        stability: s.toDouble(),
        stabilityFast: sf.toDouble(),
        difficulty: d.toDouble().clamp(1, 10),
        due: due,
        last: last,
        reps: json['reps'] is int ? json['reps'] as int : 0,
        lapses: json['lapses'] is int ? json['lapses'] as int : 0);
  }

  static ReviewState? _fromCore(Object? json) {
    if (json is! Map ||
        json['s'] is! num ||
        json['sf'] is! num ||
        json['d'] is! num ||
        json['due'] is! int ||
        json['last'] is! int) {
      return null;
    }
    return ReviewState(
        stability: (json['s'] as num).toDouble(),
        stabilityFast: (json['sf'] as num).toDouble(),
        difficulty: (json['d'] as num).toDouble(),
        due: DateTime.fromMillisecondsSinceEpoch(json['due'] as int),
        last: DateTime.fromMillisecondsSinceEpoch(json['last'] as int),
        reps: json['reps'] as int? ?? 1,
        lapses: json['lapses'] as int? ?? 0);
  }
}

/// The review scheduler: FSRS-7 (the fsrs crate, its default
/// parameters) in lumtub_core, aiming at a 90 % chance of still knowing a
/// word when it comes back. Only review grades reach it; lookups and
/// hearing a word go to the learner model.
abstract final class Fsrs {
  /// The algorithm each review log row names.
  static const version = 'fsrs7';

  static final _core = NativeCore.instance?.library.lookupFunction<
      Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_review_next');

  static Object? _ask(Map<String, Object?> input) {
    final core = NativeCore.instance, function = _core;
    if (core == null || function == null) {
      throw StateError('The review scheduler needs lumtub_core');
    }
    final answer = core.take(core.withText(jsonEncode(input), function));
    return answer == null ? null : jsonDecode(answer);
  }

  /// The state after reviewing [state] (null for a word never reviewed)
  /// with [grade] at [now].
  static ReviewState next(ReviewState? state, ReviewGrade grade, DateTime now) {
    final next = ReviewState._fromCore(_ask({
      if (state != null) 'state': state.toCore(),
      'grade': grade.value,
      'now': now.millisecondsSinceEpoch,
    }));
    if (next == null) throw StateError('The review scheduler gave no state');
    return next;
  }

  /// The chance the word of [state] is still known at [now].
  static double recall(ReviewState state, DateTime now) {
    final answer = _ask({
      'state': state.toCore(),
      'now': now.millisecondsSinceEpoch,
      'recall': true,
    });
    final recall = answer is Map ? answer['recall'] : null;
    return recall is num ? recall.toDouble() : 0;
  }

  /// The state [reviews] (time, grade) lead to, replayed from the first;
  /// null for none.
  static ReviewState? replay(Iterable<(DateTime, int)> reviews) => ReviewState._fromCore(_ask({
        'replay': [
          for (final (t, g) in reviews) [t.millisecondsSinceEpoch, g]
        ],
      }));
}

/// One review as the log keeps it: the word, when, the grade, the
/// algorithm, what kind of study it was and the days since the review
/// before (fractional; none for a word's first).
@immutable
class ReviewLogRow {
  const ReviewLogRow(
    this.key,
    this.time,
    this.grade, {
    this.version = Fsrs.version,
    this.type = 'review',
    this.elapsed,
  });

  final String key;
  final DateTime time;
  final int grade;
  final String version;
  final String type;
  final double? elapsed;

  Map<String, Object?> toJson() => {
        'k': key,
        't': time.millisecondsSinceEpoch,
        'g': grade,
        'v': version,
        'type': type,
        if (elapsed != null) 'elapsed': double.parse(elapsed!.toStringAsFixed(4)),
      };

  static ReviewLogRow? fromJson(Object? json) {
    if (json is! Map) return null;
    final k = json['k'], t = json['t'], g = json['g'];
    if (k is! String || t is! int || g is! int || g < 1 || g > 4) return null;
    final elapsed = json['elapsed'];
    return ReviewLogRow(k, DateTime.fromMillisecondsSinceEpoch(t), g,
        version: json['v'] is String ? json['v'] as String : Fsrs.version,
        type: json['type'] is String ? json['type'] as String : 'review',
        elapsed: elapsed is num && elapsed.isFinite ? elapsed.toDouble() : null);
  }
}

/// One day's reviews, for the streak.
@immutable
class ReviewDay {
  const ReviewDay(this.day, this.count);
  final String day;
  final int count;
}

/// Review states of the vocabulary book's words, kept in `review.json`
/// beside it, and the days on which words were reviewed.
class ReviewStore extends ChangeNotifier {
  ReviewStore(this.file);

  final File file;
  final Map<String, ReviewState> _states = {};

  /// Reviews per day, kept per device: each device only adds to its own
  /// counts, so two devices' counts merge without counting a review twice.
  final Map<String, Map<String, int>> _dayCounts = {};

  /// This device in [_dayCounts].
  String _device = 'here';

  /// Fields this version does not read, kept as they came.
  final Map<String, Object?> _extra = {};
  static const _fields = {
    'version',
    'words',
    'days',
    'dayCounts',
    'revlog',
    'pace',
    'focus',
    'autoplay',
  };

  /// Every review done, oldest first: what the schedule is replayed from
  /// when reviews come in from another device, and what personal
  /// parameters can later be fitted to.
  final List<ReviewLogRow> _revlog = [];
  List<ReviewLogRow> get revlog => UnmodifiableListView(_revlog);

  /// [_revlog] as saved, so a grade encodes only its own row.
  final _revlogText = EncodedRows<ReviewLogRow>((row) => row.toJson());

  Future<void>? _loading;

  /// Goes up with every change, so a sync can tell the store changed while
  /// it ran.
  int get revision => _revision;
  int _revision = 0;

  @override
  void notifyListeners() {
    _revision++;
    super.notifyListeners();
  }

  /// Seconds a word takes in review, learnt from the reviews done here, so
  /// the time a review will take can be told before it starts.
  double get secondsPerWord => _pace;
  double _pace = defaultPace;
  static const defaultPace = 12.0;

  /// 专注复习: the word's video scene, and no counts or intervals.
  bool get focus => _focus;
  bool _focus = false;

  /// New words to bring in a day, so the reviews do not pile up.
  static const newPerDay = 20;

  ReviewState? of(String key) => _states[key];

  /// The keys of the words reviewed until they stay.
  Iterable<String> get knownKeys => _states.entries.where((e) => e.value.known).map((e) => e.key);

  static String dayOf(DateTime time) => time.toLocal().toIso8601String().substring(0, 10);

  Future<void> load() => _loading ??= _load();

  Future<void> _load() async {
    try {
      _device = (await learningDeviceId(file.parent)).substring(0, 12);
    } catch (_) {
      // Without a device id the counts stay under 'here'.
    }
    try {
      if (!await file.exists()) return;
      _read(jsonDecode(await file.readAsString()), settings: true);
      notifyListeners();
    } catch (e) {
      logWarn('Could not read the review schedule: $e');
    }
  }

  /// Reads [json]; this device's own choices ([settings]) only from its
  /// own file, never from another device's.
  void _read(Object? json, {required bool settings}) {
    if (json is! Map) return;
    _states.clear();
    _dayCounts.clear();
    _extra.clear();
    _revlog.clear();
    _revlogText.reset();
    if (json['revlog'] case final List<Object?> rows) {
      for (final row in rows) {
        if (ReviewLogRow.fromJson(row) case final row?) _revlog.add(row);
      }
      _revlog.sort((a, b) => a.time.compareTo(b.time));
    }
    final words = json['words'];
    if (words is Map) {
      for (final MapEntry(:key, :value) in words.entries) {
        final state = ReviewState.fromJson(value);
        if (state != null) _states['$key'] = state;
      }
    }
    if (settings) {
      final pace = json['pace'];
      if (pace is num && pace.isFinite && pace > 0) _pace = pace.toDouble().clamp(3, 60);
      if (json['focus'] == true) _focus = true;
      if (json['autoplay'] == false) _autoplay = false;
    }
    if (json['dayCounts'] case final Map<Object?, Object?> devices) {
      for (final MapEntry(:key, :value) in devices.entries) {
        if (key is! String || value is! Map) continue;
        _dayCounts[key] = {
          for (final MapEntry(:key, :value) in value.entries)
            if (key is String && value is int) key: value,
        };
      }
    }
    // Before counts were kept per device, they were this device's.
    if (json['days'] case final Map<Object?, Object?> days) {
      final own = _dayCounts.putIfAbsent(_device, () => {});
      for (final MapEntry(:key, :value) in days.entries) {
        if (key is String && value is int) own[key] = math.max(own[key] ?? 0, value);
      }
    }
    for (final MapEntry(:key, :value) in json.entries) {
      if (key is String && !_fields.contains(key)) _extra[key] = value;
    }
  }

  bool _reviewedOn(String day) => _dayCounts.values.any((days) => (days[day] ?? 0) > 0);

  /// Words of [words] to review at [now]: those due, then words never
  /// reviewed, each oldest kept first, up to what is left of today's
  /// [newPerDay].
  List<VocabularyWord> due(List<VocabularyWord> words, DateTime now) {
    final today = dayOf(now);
    final newToday = _states.values.where((s) => s.reps == 1 && dayOf(s.last) == today).length;
    // One pass, oldest kept first; no sorting, so it stays linear however
    // big the book grows.
    final old = <VocabularyWord>[];
    final fresh = <VocabularyWord>[];
    var room = math.max(0, newPerDay - newToday);
    for (final w in words.reversed) {
      if (w.reviewOff) continue;
      final state = _states[w.key];
      if (state == null) {
        if (room > 0) {
          fresh.add(w);
          room--;
        }
      } else if (!state.due.isAfter(now)) {
        old.add(w);
      }
    }
    return [...old, ...fresh];
  }

  /// How many of [words] are due now, new words included.
  int dueCount(List<VocabularyWord> words, DateTime now) => due(words, now).length;

  /// Of [words] already reviewed: how many are due at [now], how many come
  /// due within the next day, and how many have waited since before today.
  /// One pass, so it stays linear however big the book grows.
  ({int due, int soon, int overdue}) outlook(List<VocabularyWord> words, DateTime now) {
    final today = DateTime(now.year, now.month, now.day);
    final tomorrow = now.add(const Duration(days: 1));
    var due = 0, soon = 0, overdue = 0;
    for (final w in words) {
      final at = w.reviewOff ? null : _states[w.key]?.due;
      if (at == null) continue;
      if (!at.isAfter(now)) {
        due++;
        if (at.isBefore(today)) overdue++;
      } else if (!at.isAfter(tomorrow)) {
        soon++;
      }
    }
    return (due: due, soon: soon, overdue: overdue);
  }

  /// When the first of [words] not due at [now] comes back.
  DateTime? nextDue(List<VocabularyWord> words, DateTime now) {
    DateTime? next;
    for (final w in words) {
      final due = w.reviewOff ? null : _states[w.key]?.due;
      if (due != null && due.isAfter(now) && (next == null || due.isBefore(next))) next = due;
    }
    return next;
  }

  /// Minutes [count] words will likely take, at least one.
  int minutesFor(int count) => count <= 0 ? 0 : math.max(1, (count * _pace / 60).round());

  /// Whether each card plays its line as it comes up.
  bool get autoplay => _autoplay;
  bool _autoplay = true;

  Future<void> setAutoplay(bool value) async {
    if (_autoplay == value) return;
    _autoplay = value;
    notifyListeners();
    await _save();
  }

  /// How likely the word is still known at [now], and how stable it is in
  /// days; null for a word not reviewed yet.
  ({double recall, double stability})? memoryOf(String key, DateTime now) {
    final state = _states[key];
    if (state == null) return null;
    return (recall: Fsrs.recall(state, now), stability: state.stability);
  }

  Future<void> setFocus(bool value) async {
    if (_focus == value) return;
    _focus = value;
    notifyListeners();
    await _save();
  }

  /// Words of [words] remembered well enough to count as learnt.
  int knownCount(List<VocabularyWord> words) =>
      words.where((w) => _states[w.key]?.known ?? false).length;

  /// The days in a row, up to [now], with at least one review; today
  /// counts once a review is done, and a streak still alive from
  /// yesterday counts until today ends.
  int streak(DateTime now) {
    var day = DateTime(now.year, now.month, now.day);
    if (!_reviewedOn(dayOf(day))) day = day.subtract(const Duration(days: 1));
    var count = 0;
    while (_reviewedOn(dayOf(day))) {
      count++;
      day = day.subtract(const Duration(days: 1));
    }
    return count;
  }

  /// Whether [key] has been reviewed at least once.
  bool hasReviewed(String key) => _states.containsKey(key);

  int reviewedOn(DateTime day) {
    final key = dayOf(day);
    return _dayCounts.values.fold(0, (sum, days) => sum + (days[key] ?? 0));
  }

  /// What [grade] would give [key] at [now], without keeping it: for the
  /// intervals shown on the grade buttons.
  ReviewState preview(String key, ReviewGrade grade, DateTime now) =>
      Fsrs.next(_states[key], grade, now);

  /// Keeps [key]'s new state; [seconds] is how long the word was on
  /// screen, which teaches [secondsPerWord] (a word left open while the
  /// learner was away counts as a minute at most).
  Future<void> grade(
    String key,
    ReviewGrade grade,
    DateTime now, {
    double? seconds,
  }) async {
    await load();
    final before = _states[key];
    _states[key] = Fsrs.next(before, grade, now);
    final row = ReviewLogRow(key, now, grade.value,
        elapsed:
            before == null ? null : math.max(0, now.difference(before.last).inSeconds) / 86400);
    _revlog.add(row);
    _revlogText.appended(row);
    if (seconds != null && seconds > 0) {
      _pace = (_pace * 0.9 + seconds.clamp(2, 60) * 0.1).clamp(3, 60);
    }
    _dayCounts.putIfAbsent(_device, () => {}).update(dayOf(now), (n) => n + 1, ifAbsent: () => 1);
    notifyListeners();
    await _save();
  }

  /// [key] was looked up again while watching: a word the schedule
  /// thought remembered was not, so it comes back in today's review. The
  /// grade stays the learner's to give there; nothing else changes.
  Future<bool> lookedUpAgain(String key, DateTime now) async {
    final state = _states[key];
    if (state == null || state.reps == 0 || !state.due.isAfter(now)) return false;
    // Opened again within the hour it was graded: still the same study.
    if (now.difference(state.last) < const Duration(hours: 1)) return false;
    _states[key] = state.copyWith(due: now);
    notifyListeners();
    await _save();
    return true;
  }

  /// Drops the schedule of words no longer in the book.
  Future<void> keepOnly(Iterable<String> keys) async {
    final kept = keys.toSet();
    final before = _states.length, rows = _revlog.length;
    _states.removeWhere((key, _) => !kept.contains(key));
    // Their log goes too, or a replay would bring them back.
    _revlog.removeWhere((row) => !kept.contains(row.key));
    if (_revlog.length != rows) _revlogText.reset();
    if (_states.length != before || _revlog.length != rows) await _save();
  }

  /// The schedule as it is kept on disk, for a backup or a sync.
  Map<String, Object?> snapshot() => {
        ..._withoutLog(),
        'revlog': [for (final row in _revlog) row.toJson()]
      };

  Map<String, Object?> _withoutLog() => {
        ..._extra,
        'version': 2,
        'words': {
          for (final MapEntry(:key, :value) in _states.entries) key: value.toJson(),
        },
        'dayCounts': _dayCounts,
        'pace': double.parse(_pace.toStringAsFixed(2)),
        if (_focus) 'focus': true,
        if (!_autoplay) 'autoplay': false,
      };

  /// Takes [doc], the schedule merged with another device's; this
  /// device's own choices (pace, focus, autoplay) stay.
  Future<void> absorb(Object? doc) async {
    await load();
    _read(doc, settings: false);
    _replay();
    notifyListeners();
    await _save();
  }

  /// Words whose newest logged review is newer than their state (reviews
  /// merged in from another device) get the state their whole log leads
  /// to. The due date stays when the replay agrees on the last review.
  void _replay() {
    final by = <String, List<ReviewLogRow>>{};
    for (final row in _revlog) {
      if (row.type == 'review' && row.version == Fsrs.version) (by[row.key] ??= []).add(row);
    }
    for (final MapEntry(:key, :value) in by.entries) {
      final state = _states[key];
      if (state != null && !value.last.time.isAfter(state.last)) continue;
      final replayed = Fsrs.replay([for (final r in value) (r.time, r.grade)]);
      if (replayed != null) _states[key] = replayed;
    }
  }

  Future<void> _save() async {
    try {
      // The log is most of the file and only grows: its rows are kept
      // encoded, so a save costs the schedule plus one copy of the log.
      await writeFileAtomic(file, _revlogText.into(jsonEncode(_withoutLog()), 'revlog', _revlog));
    } catch (e) {
      logError('Could not save the review schedule', e);
    }
  }
}

/// A grade's next interval as a learner reads it: minutes, days, months
/// or years.
String reviewIntervalLabel(Duration d) {
  if (d.inMinutes < 60) return tr('{0} min', [math.max(1, d.inMinutes)]);
  if (d.inHours < 24) return tr('{0} h', [d.inHours]);
  final days = (d.inHours / 24).round();
  if (days < 31) return tr('{0} d', [days]);
  if (days < 365) return tr('{0} mo', [(days / 30).round()]);
  return tr('{0} y', [(days / 365).toStringAsFixed(1)]);
}

final _stores = <String, ReviewStore>{};

/// The review schedule kept beside [book].
ReviewStore reviewStoreOf(VocabularyBook book) => _stores.putIfAbsent(book.file.path,
    () => ReviewStore(File('${book.file.parent.path}${Platform.pathSeparator}review.json')));

/// The words of a review heard in one video ([videoId] empty: words saved
/// without one).
@immutable
class ReviewScene {
  const ReviewScene(this.videoId, this.title, this.words);
  final String videoId;
  final String title;
  final List<VocabularyWord> words;

  VideoItem get video => VideoItem(
      id: videoId, title: title, channel: '', url: 'https://www.youtube.com/watch?v=$videoId');
}

/// [queue] by the video each word was heard in, the videos with most words
/// first, words without a video last.
List<ReviewScene> todaysScenes(List<VocabularyWord> queue) {
  final by = <String, List<VocabularyWord>>{};
  final titles = <String, String>{};
  for (final w in queue) {
    (by[w.videoId] ??= []).add(w);
    if (w.videoTitle.isNotEmpty) titles[w.videoId] = w.videoTitle;
  }
  final scenes = [
    for (final MapEntry(:key, :value) in by.entries) ReviewScene(key, titles[key] ?? '', value)
  ];
  scenes.sort((a, b) {
    if (a.videoId.isEmpty != b.videoId.isEmpty) return a.videoId.isEmpty ? 1 : -1;
    return b.words.length.compareTo(a.words.length);
  });
  return scenes;
}
