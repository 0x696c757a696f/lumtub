import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:math';
import 'dart:typed_data';

import 'package:ffi/ffi.dart';

import '../native_core.dart';

/// The languages the level test is made for, in the order offered.
const levelTestLanguages = ['en', 'zh', 'ja', 'ko', 'es', 'fr', 'de', 'it', 'pt', 'ru'];

/// The file of [language]'s items on the learning release.
String levelTestFile(String language) => '$language-leveltest.tsv.gz';

/// One word of the test: a real word of [level], or a made-up one shaped
/// like the real words of [level].
class LevelTestItem {
  const LevelTestItem(
      {required this.real, required this.level, required this.text, this.traditional});
  final bool real;
  final int level;
  final String text;

  /// The Chinese item in traditional characters.
  final String? traditional;

  String shown({bool traditionalChinese = false}) =>
      traditionalChinese && traditional != null ? traditional! : text;
}

/// Every item one language's test can draw from.
class LevelTestBank {
  LevelTestBank._(this.language, this.items);

  final String language;
  final List<LevelTestItem> items;

  /// The made-up words are still checked only by the generator, not yet by
  /// native speakers.
  bool get beta => language != 'zh';

  List<int> get levels => ({
        for (final i in items)
          if (i.real) i.level
      }.toList()
        ..sort());

  /// Reads a `<lang>-leveltest.tsv.gz` text: `w|n<TAB>level<TAB>text[<TAB>traditional]`
  /// lines. Lines it does not understand are skipped.
  static LevelTestBank parse(String language, String text) {
    final items = <LevelTestItem>[];
    for (final line in const LineSplitter().convert(text)) {
      if (line.startsWith('#')) continue;
      final parts = line.split('\t');
      if (parts.length < 3 || (parts[0] != 'w' && parts[0] != 'n')) continue;
      final level = int.tryParse(parts[1]);
      final word = parts[2].trim();
      if (level == null || level < 1 || level > 9 || word.isEmpty || word.length > 40) continue;
      final traditional = parts.length > 3 && parts[3].trim().isNotEmpty ? parts[3].trim() : null;
      items.add(
          LevelTestItem(real: parts[0] == 'w', level: level, text: word, traditional: traditional));
    }
    return LevelTestBank._(language, items);
  }

  static LevelTestBank fromBytes(String language, Uint8List gzipped) =>
      parse(language, utf8.decode(gzip.decode(gzipped), allowMalformed: true));

  /// Whether there is enough to draw a test from.
  bool get usable {
    final levels = this.levels;
    return levels.length >= 3 &&
        levels.every((l) => items.where((i) => i.real && i.level == l).length >= 4) &&
        items.any((i) => !i.real);
  }

  /// What a word looks like at a glance: its script in Japanese, its
  /// length elsewhere.
  String shapeOf(String word) {
    if (language == 'zh') return '';
    if (language == 'ja') {
      return word.runes.any((r) => r >= 0x4e00 && r <= 0x9fff) ? 'kanji' : 'kana';
    }
    if (language == 'ko') return '${word.length}';
    final n = word.length;
    return n <= 4 ? 's' : (n <= 6 ? 'm' : (n <= 8 ? 'l' : 'xl'));
  }
}

/// What the estimator (crates/lumtub-learning/src/level_cat.rs) says after the
/// answers so far.
class LevelCatStep {
  const LevelCatStep(
      {required this.done,
      required this.next,
      required this.made,
      required this.madeLevel,
      required this.level,
      required this.known,
      required this.score,
      required this.falseAlarms,
      required this.warn});

  /// A step that ends the test, for when lumtub_core is not there.
  const LevelCatStep.none()
      : done = true,
        next = null,
        made = false,
        madeLevel = 1,
        level = 0,
        known = const [],
        score = 0,
        falseAlarms = 0,
        warn = false;

  final bool done;

  /// The index in the pool given of the real word to ask next.
  final int? next;

  /// A made-up word comes next, of about [madeLevel].
  final bool made;
  final int madeLevel;

  /// The highest level probably known; 0 for none.
  final int level;

  /// The chance of knowing each level, from the first.
  final List<double> known;

  /// The LexTALE-style figure, 0 to 100.
  final double score;
  final double falseAlarms;

  /// Too many yeses to made-up words.
  final bool warn;
}

/// The adaptive test's maths, worked out by lumtub_core.
class LevelCat {
  static final _core = NativeCore.instance?.library.lookupFunction<
      Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_level_cat');

  /// The state after [answers] (level, real, yes), what to ask next from
  /// [pool] (the levels of the real words not asked), after [seconds].
  static LevelCatStep step(List<(int, bool, bool)> answers, List<int> pool,
      {required int top, required double seconds, bool madeLeft = true}) {
    final core = NativeCore.instance, function = _core;
    if (core == null || function == null) return const LevelCatStep.none();
    final input = jsonEncode({
      'answers': [
        for (final (level, real, yes) in answers) [level, real, yes]
      ],
      'pool': pool,
      'top': top,
      'seconds': seconds,
      'madeLeft': madeLeft,
    });
    final answer = core.take(core.withText(input, function));
    final json = answer == null ? null : jsonDecode(answer);
    if (json is! Map || json['done'] is! bool) return const LevelCatStep.none();
    return LevelCatStep(
      done: json['done'] as bool,
      next: json['next'] as int?,
      made: json['made'] as bool? ?? false,
      madeLevel: json['madeLevel'] as int? ?? 1,
      level: json['level'] as int? ?? 0,
      known: [for (final p in json['known'] as List? ?? const []) (p as num).toDouble()],
      score: (json['score'] as num? ?? 0).toDouble(),
      falseAlarms: (json['falseAlarms'] as num? ?? 0).toDouble(),
      warn: json['warn'] as bool? ?? false,
    );
  }
}

/// One adaptive test of [bank]: the next word is the one that tells most
/// about the learner, with a made-up word for every two real ones. Over
/// when the level is clear (after 12 real words at the soonest), at 30
/// words or after two minutes.
class LevelTestSession {
  LevelTestSession(this.bank, this.random, {double Function()? seconds})
      : _seconds = seconds ?? _stopwatchSeconds(),
        top = max(1, bank.levels.fold(1, max)) {
    _advance();
  }

  /// The most words a test asks.
  static const maxWords = 30;

  final LevelTestBank bank;
  final Random random;
  final double Function() _seconds;
  final int top;
  final answers = <(LevelTestItem, bool)>[];
  LevelTestItem? _current;
  LevelCatStep _step = const LevelCatStep.none();
  LevelTestItem? _lastReal;

  static double Function() _stopwatchSeconds() {
    final clock = Stopwatch()..start();
    return () => clock.elapsedMilliseconds / 1000;
  }

  /// The word to ask now; null when the test is over.
  LevelTestItem? get current => _current;
  bool get done => _current == null;

  /// How far along, 0 to 1, by the most words there can be.
  double get progress => min(1, answers.length / maxWords);

  bool get _han => bank.language == 'zh' || bank.language == 'ja';

  Set<int> _usedChars() => {
        if (_han)
          for (final (item, _) in answers) ...item.text.runes.where((r) => r >= 0x4e00),
      };

  bool _fresh(LevelTestItem item, Set<int> used) =>
      !_han || item.text.runes.every((r) => r < 0x4e00 || !used.contains(r));

  void _advance() {
    final used = _usedChars();
    final asked = {for (final (item, _) in answers) item};
    final reals = bank.items.where((i) => i.real && !asked.contains(i) && _fresh(i, used)).toList()
      ..shuffle(random);
    final made = bank.items.where((i) => !i.real && !asked.contains(i) && _fresh(i, used)).toList()
      ..shuffle(random);
    final step = _step = LevelCat.step(
        [for (final (i, yes) in answers) (i.level, i.real, yes)], [for (final i in reals) i.level],
        top: top, seconds: _seconds(), madeLeft: made.isNotEmpty);
    if (step.done) {
      _current = null;
      return;
    }
    if (step.made) {
      // The made-up word nearest the level, shaped like the last real one.
      final shape = _lastReal == null ? null : bank.shapeOf(_lastReal!.text);
      int cost(LevelTestItem i) =>
          (i.level - step.madeLevel).abs() * 2 +
          (shape != null && bank.shapeOf(i.text) != shape ? 1 : 0);
      _current = made.reduce((a, b) => cost(b) < cost(a) ? b : a);
      return;
    }
    final next = step.next;
    _current = next == null || next >= reals.length ? null : reals[next];
    _lastReal = _current ?? _lastReal;
  }

  void answer(bool yes) {
    final item = _current;
    if (item == null) return;
    answers.add((item, yes));
    _advance();
  }

  /// Takes the last answer back and asks that word again.
  void back() {
    if (answers.isEmpty) return;
    _current = answers.removeLast().$1;
  }

  /// The result; meant for when the test is [done].
  LevelTestResult get result => LevelTestResult.fromStep(bank, _step, answers);
}

/// How a test went: the highest level the learner probably knows, worked
/// out with the made-up words telling how much of the yeses was guessing.
class LevelTestResult {
  LevelTestResult._(
      {required this.language,
      required this.known,
      required this.level,
      required this.falseAlarms,
      required this.score,
      required this.realCount,
      required this.madeCount,
      required this.unreliable});

  final String language;

  /// The chance, per level, that the learner knows its words.
  final Map<int, double> known;

  /// The highest level probably known; 0 when not even the first is.
  final int level;

  /// The share of made-up words answered yes.
  final double falseAlarms;

  /// How consistent the answers were, 0 to 1 (the LexTALE figure: yeses to
  /// real words minus yeses to made-up ones). A quality figure, not the result.
  final double score;

  final int realCount;
  final int madeCount;

  /// Many yeses to made-up words: the learner guessed, and the level is
  /// likely too high.
  final bool unreliable;

  static LevelTestResult fromStep(
      LevelTestBank bank, LevelCatStep step, List<(LevelTestItem, bool)> answers) {
    final levels = bank.levels.toSet().toList()..sort();
    return LevelTestResult._(
      language: bank.language,
      known: {
        for (final l in levels)
          if (l >= 1 && l <= step.known.length) l: step.known[l - 1],
      },
      level: step.level,
      falseAlarms: step.falseAlarms,
      score: (step.score / 100).clamp(0.0, 1.0),
      realCount: answers.where((a) => a.$1.real).length,
      madeCount: answers.where((a) => !a.$1.real).length,
      unreliable: step.warn,
    );
  }
}
