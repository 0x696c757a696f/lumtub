import 'dart:async';
import 'dart:convert';
import 'dart:isolate';
import 'dart:math';

import 'package:flutter/foundation.dart';

import '../native_core.dart';
import 'known_words.dart';
import 'learning.dart';
import 'word_token.dart';

/// What a video's subtitles hold for this learner: the share of what is
/// said that they know, how many different words there are and how many
/// are new, the new words said most often, and the lines with exactly
/// one new word.
@immutable
class VideoWords {
  const VideoWords(
      {required this.known,
      required this.words,
      required this.newWords,
      required this.often,
      required this.oneNew,
      this.learningWords = 0,
      this.keyLines = const [],
      this.language = '',
      this.pace});

  /// From 0 to 1, each word counted every time it is said.
  final double known;
  final int words;
  final int newWords;

  /// The new words said most often, with how often, most first.
  final List<(WordToken, int)> often;

  /// The language most of its words are in.
  final String language;

  /// Indexes of the lines with exactly one new word.
  final List<int> oneNew;

  /// Different words of the video in the vocabulary book, not yet known.
  final int learningWords;

  /// 重点字幕: indexes of the few lines most worth studying, in order
  /// (key_lines.rs).
  final List<int> keyLines;

  /// How fast it speaks and where its new words crowd; null without
  /// line times.
  final VideoPace? pace;

  /// Different words neither known nor being learnt.
  int get freshWords => max(0, newWords - learningWords);

  /// About how hard the video is for this learner: from what is known,
  /// a little harder when it speaks fast or its new words come in heaps.
  VideoLevel get level => levelFor(known - (pace?.penalty(language) ?? 0));

  static VideoLevel levelFor(double known) => known >= 0.98
      ? VideoLevel.easy
      : known >= 0.95
          ? VideoLevel.right
          : known >= 0.90
              ? VideoLevel.challenging
              : known >= 0.80
                  ? VideoLevel.hard
                  : VideoLevel.tooHard;
}

/// How a video speaks, from its timed lines (review.rs `pace`).
@immutable
class VideoPace {
  const VideoPace(
      {required this.rate, required this.newPerMinute, required this.crowded, this.hardestAt});

  /// Words said per second of speech.
  final double rate;

  /// New words (counted by how likely each is new) per minute of speech.
  final double newPerMinute;

  /// The share of lines with three or more likely new words.
  final double crowded;

  /// Where the minute with the least understood starts.
  final Duration? hardestAt;

  static VideoPace? fromJson(Object? json) {
    if (json is! Map) return null;
    double of(String key) => (json[key] as num?)?.toDouble() ?? 0;
    final hardest = json['hardest'];
    final at = hardest is Map ? hardest['at'] : null;
    return VideoPace(
        rate: of('rate'),
        newPerMinute: of('newPerMinute'),
        crowded: of('crowded'),
        hardestAt: at is int ? Duration(milliseconds: at) : null);
  }

  /// Ordinary speech in words per second: written without spaces, a
  /// language's words are shorter and come faster. Starting points, to
  /// be tuned.
  static double usualRate(String language) => _unspaced.contains(language) ? 3.2 : 2.6;

  /// Whether it speaks well above the usual pace.
  bool fast(String language) => rate > usualRate(language) * 1.15;

  /// How much harder than its words alone it is to follow: up to three
  /// points of coverage for fast speech, two for heaps of new words.
  double penalty(String language) {
    final over = rate / usualRate(language) - 1.15;
    final speed = over <= 0 ? 0.0 : (over * 0.1).clamp(0.0, 0.03);
    final heaps = crowded <= 0.1 ? 0.0 : ((crowded - 0.1) * 0.1).clamp(0.0, 0.02);
    return speed + heaps;
  }
}

/// From studies of viewing (Webb & Rodgers 2009, Durbahn et al. 2024):
/// 98 % of words known watches with ease, about 95 % is where a learner
/// with subtitles follows well and still meets new words, 90 to 95 % asks
/// for careful listening and looking words up, 80 % still gets the gist
/// with help, and below that every line stops for a word. Starting
/// points for the product, to be tuned by what learners say.
enum VideoLevel { easy, right, challenging, hard, tooHard }

final _cache = <String, Future<VideoWords?>>{};

final _sentenceEnd = RegExp(r'[.!?…。！？]');
final _han = RegExp(r'\p{Script=Han}', unicode: true);
final _upper = RegExp(r'^\p{Lu}', unicode: true);

/// A capitalised word inside a sentence in a language that writes only
/// names that way: Lisboa, Pierre. German capitalises every noun.
bool looksLikeName(WordToken t) {
  final language = Learning.languageOf(t);
  if (language == 'de' || language == 'zh' || language == 'ja' || language == 'ko') return false;
  // I'm, I've, I'll: the English I, not a name.
  if (language == 'en' && RegExp("^I['’]").hasMatch(t.text)) return false;
  return _upper.hasMatch(t.text) && t.text != t.text.toUpperCase();
}

/// [VideoWords] of [lines] for the words [known] holds; words at or
/// below the learner's level count as known. Cut into words a few lines
/// at a time, so the interface never waits; counted by lumtub_core off
/// the interface thread. Null without the core or a dictionary.
///
/// With [spans] (each line's start and end in milliseconds), the lines'
/// lengths count in picking [VideoWords.keyLines].
Future<VideoWords?> videoWordsOf(Learning learning, KnownWords known, String id, List<String> lines,
    {int most = 12, List<(int, int)>? spans}) {
  final key =
      '$id|${lines.length}|${known.revision}|${known.book.words.length}|${learning.levelKey}';
  if (_cache.length > 8) unawaited(_cache.remove(_cache.keys.first));
  return _cache[key] ??= _videoWords(learning, known, lines, most, spans);
}

/// Languages written without spaces between words.
const _unspaced = {'zh', 'ja', 'th', 'lo', 'km', 'my'};

/// A sound described rather than said: [Music], (laughs), ♪.
final _noise = RegExp(r'^\s*[\[(（【]|♪');

/// How many key lines a video gets.
const keyLinesWanted = 6;

Future<VideoWords?> _videoWords(Learning learning, KnownWords known, List<String> lines, int most,
    List<(int, int)>? spans) async {
  if (NativeCore.instance == null) return null;
  final keys = <List<String>>[];
  final tokens = <String, WordToken>{};
  final knownKeys = <String>{};
  final learningKeys = <String>{};
  // The chance each word is known: the coverage studies counted words
  // known in writing, so reading it is; a marked word counts whole.
  final chance = <String, double>{};
  final now = DateTime.now();
  final languages = <String, int>{};
  // Copies: this video's known words are added below.
  final characters = {
    'zh': {...known.characters('zh')},
    'ja': {...known.characters('ja')}
  };
  final compounds = <String>{};
  for (final (i, line) in lines.indexed) {
    // A breath every few lines keeps frames coming while a long video is cut.
    if (i % 40 == 39) await Future<void>.delayed(Duration.zero);
    final words = learning.wordsOf(line);
    if (words == null) {
      keys.add(const []);
      continue;
    }
    final row = <String>[];
    var start = true;
    for (final t in words) {
      if (!t.isWord) {
        if (_sentenceEnd.hasMatch(t.text)) start = true;
        continue;
      }
      final first = start;
      start = false;
      if (!KnownWords.counts(t)) continue;
      // A name says nothing about the words one knows.
      if (!first && looksLikeName(t) && !known.knows(t)) continue;
      final key = KnownWords.tokenKey(t);
      row.add(key);
      languages.update(Learning.languageOf(t), (n) => n + 1, ifAbsent: () => 1);
      tokens.putIfAbsent(key, () => t);
    }
    keys.add(row);
  }
  if (tokens.isEmpty) return null;
  // Every different word's chance in one call, not one a word.
  final distinct = tokens.values.toList();
  final chances = learning.chancesKnown(distinct, known, now: now);
  final below = learning.belowLevelAll(distinct);
  for (final (i, t) in distinct.indexed) {
    final key = KnownWords.tokenKey(t);
    final p = known.markedKnown(t) ? 1.0 : chances[i];
    chance[key] = double.parse(p.toStringAsFixed(3));
    if (known.knows(t) || below[i]) {
      knownKeys.add(key);
      characters[Learning.languageOf(t)]?.addAll(t.text.runes);
    } else if (known.learning(t)) {
      learningKeys.add(key);
    }
  }
  // A new Chinese or Japanese word made only of characters known from
  // other words counts as half known: its meaning can often be guessed.
  for (final MapEntry(:key, value: t) in tokens.entries) {
    final chars = characters[Learning.languageOf(t)];
    if (chars == null || knownKeys.contains(key) || t.text.runes.length < 2) continue;
    if (t.text.runes.every((c) => _han.hasMatch(String.fromCharCode(c)) && chars.contains(c))) {
      compounds.add(key);
    }
  }
  final language = languages.entries
          .fold<MapEntry<String, int>?>(
              null, (best, e) => best == null || e.value > best.value ? e : best)
          ?.key ??
      '';
  final input = jsonEncode({
    'lines': keys,
    'known': knownKeys.toList(),
    'half': compounds.toList(),
    'chance': chance,
    'most': most,
    'learning': learningKeys.toList(),
    'keyLines': keyLinesWanted,
    'spaced': !_unspaced.contains(language),
    'noise': [
      for (final (i, line) in lines.indexed)
        if (_noise.hasMatch(line)) i
    ],
    if (spans != null && spans.length == lines.length)
      'spans': [
        for (final (a, b) in spans) [a, b]
      ],
  });
  final answer = await Isolate.run(() {
    final core = NativeCore.instance!;
    return core.take(core.withText(input, core.wordCoverage));
  });
  final json = answer == null ? null : jsonDecode(answer);
  if (json is! Map) return null;
  return VideoWords(
    known: (json['known'] as num?)?.toDouble() ?? 0,
    words: json['words'] as int? ?? 0,
    newWords: json['unknownWords'] as int? ?? 0,
    often: [
      for (final pair in (json['often'] as List? ?? const []))
        if (pair is List &&
            pair.length == 2 &&
            pair[0] is String &&
            tokens[pair[0] as String] != null)
          (tokens[pair[0] as String]!, pair[1] as int),
    ],
    oneNew: [
      for (final i in (json['oneNew'] as List? ?? const []))
        if (i is int) i
    ],
    learningWords: json['learningWords'] as int? ?? 0,
    keyLines: [
      for (final i in (json['keyLines'] as List? ?? const []))
        if (i is int && i >= 0 && i < lines.length) i
    ],
    language: language,
    pace: VideoPace.fromJson(json['pace']),
  );
}
