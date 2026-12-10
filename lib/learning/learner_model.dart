import 'dart:collection';
import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:math' as math;

import 'package:ffi/ffi.dart';
import 'package:flutter/foundation.dart';

import '../app_directories.dart' show writeFileAtomic;
import '../app_log.dart';
import '../native_core.dart';
import 'encoded_rows.dart';
import 'vocabulary.dart';

/// Knowing a word when reading it, or when hearing it.
enum Skill { read, listen }

/// Something the learner did that says how well they know a word, and
/// how far it moves the word's chance of being known (in log odds). The
/// review schedule (FSRS) never hears these: it only hears review grades.
enum LearnerSign {
  /// Opened the word's meaning.
  lookup(-0.15),

  /// Said they do not know it.
  unknown(-1.0),

  /// Said they know it.
  known(1.0),

  /// Knew it in a test.
  testYes(1.2),

  /// Did not know it in a test.
  testNo(-1.2);

  const LearnerSign(this.logit);

  /// Mirrors the core's table (`learner.rs`), which replays the signs; a
  /// test keeps the two equal.
  final double logit;
}

/// One sign, as `learner.json` keeps it: `{k, t, kind, skill}`, skill
/// `read`, `listen` or `both`.
@immutable
class LearnerEvent {
  const LearnerEvent(this.key, this.time, this.sign, this.skill);

  final String key;
  final DateTime time;
  final LearnerSign sign;

  /// Null: both skills.
  final Skill? skill;

  Map<String, Object?> toJson() => {
        'k': key,
        't': time.millisecondsSinceEpoch,
        'kind': sign.name,
        'skill': skill?.name ?? 'both',
      };

  static LearnerEvent? fromJson(Object? json) {
    if (json is! Map) return null;
    final k = json['k'], t = json['t'];
    final sign = LearnerSign.values.where((s) => s.name == json['kind']).firstOrNull;
    if (k is! String || k.isEmpty || k.length > 200 || t is! int || sign == null) return null;
    final skill = Skill.values.where((s) => s.name == json['skill']).firstOrNull;
    return LearnerEvent(k, DateTime.fromMillisecondsSinceEpoch(t), sign, skill);
  }
}

/// What the learner's own actions say about each word, kept apart from
/// the review schedule: lookups, 认识 / 不认识, test answers. Reading and
/// listening are counted apart. Kept in `learner.json` beside the book;
/// the events only grow, so two devices' merge by union.
class LearnerModel extends ChangeNotifier {
  LearnerModel(this.file);

  final File file;

  /// A word looked up again this soon counts once.
  static const lookupGap = Duration(seconds: 600);

  /// How far signs alone move a word, either way.
  static const maxShift = 4.0;

  /// Events kept at most; the oldest go first.
  static const keep = 200000;

  final List<LearnerEvent> _events = [];
  final Map<String, (double, double)> _shift = {};
  final Map<String, DateTime> _lastLookup = {};
  Future<void>? _loading;

  int get revision => _revision;
  int _revision = 0;

  @override
  void notifyListeners() {
    _revision++;
    super.notifyListeners();
  }

  List<LearnerEvent> get events => UnmodifiableListView(_events);

  /// [_events] as saved, so a sign encodes only its own event.
  final _eventsText = EncodedRows<LearnerEvent>((e) => e.toJson());

  Future<void> load() => _loading ??= _load();

  Future<void> _load() async {
    try {
      if (!await file.exists()) return;
      _read(jsonDecode(await file.readAsString()));
      notifyListeners();
    } catch (e) {
      logWarn('Could not read the learner model: $e');
    }
  }

  /// Replays [json]'s events: in the core, which sorts them, keeps the
  /// newest [keep] and sums the shifts; in Dart when the core is missing.
  void _read(Object? json) {
    final rows =
        json is Map && json['events'] is List ? json['events'] as List<Object?> : const <Object?>[];
    _eventsText.reset();
    if (_replayInCore(rows)) return;
    _events.clear();
    for (final row in rows) {
      if (LearnerEvent.fromJson(row) case final event?) _events.add(event);
    }
    _events.sort((a, b) => a.time.compareTo(b.time));
    if (_events.length > keep) _events.removeRange(0, _events.length - keep);
    _shift.clear();
    _lastLookup.clear();
    for (final e in _events) {
      _apply(e);
    }
  }

  bool _replayInCore(List<Object?> rows) {
    final answer = _core({'events': rows, 'keep': keep, 'maxShift': maxShift},
        'The learner model needs lumtub_core');
    if (answer is! Map || answer['events'] is! List) return false;
    final events = <LearnerEvent>[
      for (final row in answer['events'] as List)
        if (LearnerEvent.fromJson(row) case final event?) event,
    ];
    final shift = answer['shift'], lastLookup = answer['lastLookup'];
    if (shift is! Map || lastLookup is! Map) return false;
    _events
      ..clear()
      ..addAll(events);
    _shift.clear();
    for (final MapEntry(:key, :value) in shift.entries) {
      if (key is String && value is List && value.length == 2) {
        _shift[key] = ((value[0] as num).toDouble(), (value[1] as num).toDouble());
      }
    }
    _lastLookup.clear();
    for (final MapEntry(:key, :value) in lastLookup.entries) {
      if (key is String && value is int) {
        _lastLookup[key] = DateTime.fromMillisecondsSinceEpoch(value);
      }
    }
    return true;
  }

  /// The core's answer to [ask], or null when the core is missing or does
  /// not answer.
  static Object? _core(Map<String, Object?> ask, String missing) {
    final core = NativeCore.instance;
    if (core == null) return null;
    try {
      final function = _replayFunction;
      if (function == null) return null;
      final answer = core.take(core.withText(jsonEncode(ask), function));
      return answer == null ? null : jsonDecode(answer);
    } catch (e) {
      logWarn('$missing: $e');
      return null;
    }
  }

  static final _replayFunction = NativeCore.instance?.library.lookupFunction<
      Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_learner_shifts');

  /// The log odds each kind of sign moves a word by, as the core keeps
  /// them; null when the core is missing. [LearnerSign.logit] mirrors it.
  static Map<String, double>? coreLogits() {
    final answer = _core({'events': const []}, 'The learner model needs lumtub_core');
    final logits = answer is Map ? answer['logits'] : null;
    if (logits is! Map) return null;
    return {
      for (final MapEntry(:key, :value) in logits.entries)
        if (key is String && value is num) key: value.toDouble(),
    };
  }

  void _apply(LearnerEvent e) {
    final (read, listen) = _shift[e.key] ?? (0.0, 0.0);
    double move(double now, Skill skill) =>
        e.skill == null || e.skill == skill ? (now + e.sign.logit).clamp(-maxShift, maxShift) : now;
    _shift[e.key] = (move(read, Skill.read), move(listen, Skill.listen));
    if (e.sign == LearnerSign.lookup) _lastLookup[e.key] = e.time;
  }

  /// How far the learner's signs move [key]'s chance of being known for
  /// [skill], in log odds.
  double shift(String key, Skill skill) {
    final s = _shift[key];
    if (s == null) return 0;
    return skill == Skill.read ? s.$1 : s.$2;
  }

  /// Keeps [sign] for [key] ([skill] null: both). A lookup within
  /// [lookupGap] of the last one of the same word counts once.
  Future<void> note(String key, LearnerSign sign, {Skill? skill, DateTime? at}) async {
    await load();
    final time = at ?? DateTime.now();
    if (sign == LearnerSign.lookup) {
      final last = _lastLookup[key];
      if (last != null && time.difference(last).abs() < lookupGap) return;
    }
    final event = LearnerEvent(key, time, sign, skill);
    _events.add(event);
    _eventsText.appended(event);
    if (_events.length > keep) {
      final over = _events.length - keep;
      _events.removeRange(0, over);
      _eventsText.droppedFirst(over);
    }
    _apply(event);
    notifyListeners();
    await _save();
  }

  Map<String, Object?> snapshot() => {
        'version': 1,
        'events': [for (final e in _events) e.toJson()],
      };

  /// Takes [doc], the events merged with another device's.
  Future<void> absorb(Object? doc) async {
    await load();
    _read(doc);
    notifyListeners();
    await _save();
  }

  Future<void> _save() async {
    try {
      await writeFileAtomic(file, _eventsText.into('{"version":1}', 'events', _events));
    } catch (e) {
      logError('Could not save the learner model', e);
    }
  }
}

/// The chance a word is known, from its log odds.
double chanceOf(double logit) => 1 / (1 + math.exp(-logit));

/// The log odds of a chance [p] (kept off 0 and 1).
double logitOf(double p) {
  final q = p.clamp(0.02, 0.98);
  return math.log(q / (1 - q));
}

/// Where a word's chance starts before the learner's own signs: from what
/// they marked, the review schedule, or the word's level against theirs.
/// [recall] is the review schedule's chance of recall now; [mine] and
/// [word] are the learner's and the word's levels on one scale.
double priorLogit({required bool marked, double? recall, int? mine, int? word}) {
  if (marked) return 3.5;
  if (recall != null) return logitOf(recall);
  if (mine != null && word != null) return (1.6 * (mine - word) + 1.0).clamp(-4.0, 4.0);
  // A word no list has a level for: rare more often than not.
  return -1.0;
}

/// Hearing a word is harder than reading it: the same knowledge gives a
/// lower chance when it has to be caught by ear.
const listeningGap = 0.5;

/// A word counts as known when its chance is at least this.
const knownChance = 0.5;

final _models = <String, LearnerModel>{};

/// The learner model kept beside [book].
LearnerModel learnerModelOf(VocabularyBook book) => _models.putIfAbsent(book.file.path,
    () => LearnerModel(File('${book.file.parent.path}${Platform.pathSeparator}learner.json')));
