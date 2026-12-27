import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:isolate';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;

import '../app_directories.dart';
import '../app_log.dart';
import '../bounded_get.dart';
import '../caption_tracks.dart';
import '../explore_filters.dart';
import '../models.dart';
import '../native_core.dart';
import '../subtitle_files.dart' show WebVtt;
import '../video_languages.dart';
import '../youtube_player_probe.dart';
import 'english_dictionary.dart' show EnglishLevel;
import 'known_words.dart';
import 'learner_model.dart' show learnerModelOf;
import 'learning.dart';
import 'video_difficulty.dart';
import 'video_words.dart';
import 'word_token.dart';

/// 按水平找视频: videos for a learner of one language, of three kinds.
///
/// * **Graded listening**: videos made for learners, spoken in the
///   language itself, slowly, with pictures and gestures (comprehensible
///   input). They help from the first day, so a low share of known words
///   does not hide them.
/// * **Native videos**: what its own speakers watch (vlogs, podcasts,
///   news, documentaries).
/// * **Lessons**: videos that teach the language in one the learner reads
///   (the interface language unless they pick another).
///
/// The first two are kept only when the explore language check hears them
/// in the language ([VideoLanguages.only]), and measured by their own
/// subtitles in it ([LevelFeatures]). Subtitles translated into it never
/// count: YouTube's machine translations are not among a video's tracks,
/// and a video spoken in another language with the uploader's subtitles
/// in this one is left out by the language check first.
enum LevelVideoKind { graded, native, lessons }

/// The learning languages, as the explore language filter names them.
ExploreLanguage exploreLanguageOf(String language) => ExploreLanguage.parse(language);

/// Three steps: beginner, intermediate and advanced. Which one a level is.
int levelTierOf(String language, int? level) {
  if (level == null) return 0;
  return switch (language) {
    // EnglishLevel's index: middle school (A2) to beyond.
    'en' => level <= EnglishLevel.middleSchool.index
        ? 0
        : (level < EnglishLevel.toeflIelts.index ? 1 : 2),
    _ => switch (LevelScale.of(language)) {
        LevelScale.hsk => level <= 2 ? 0 : (level <= 4 ? 1 : 2),
        LevelScale.jlpt => level <= 2 ? 0 : (level == 3 ? 1 : 2),
        LevelScale.korean => (level - 1).clamp(0, 2),
        LevelScale.cefr => level <= 2 ? 0 : (level <= 4 ? 1 : 2),
        null => 0,
      },
  };
}

/// The level to set for a learner of [language] who says they are at
/// [tier] (0 just starting, 1 beginner, 2 intermediate, 3 advanced), on
/// the low side of each band; null for just starting: nothing counts as
/// known yet.
int? levelForTier(String language, int tier) {
  if (tier <= 0) return null;
  final t = tier.clamp(1, 3);
  return switch (language) {
    'en' => [
        EnglishLevel.middleSchool.index,
        EnglishLevel.cet4.index,
        EnglishLevel.toeflIelts.index
      ][t - 1],
    _ => switch (LevelScale.of(language)) {
        LevelScale.hsk => const [2, 4, 6][t - 1],
        LevelScale.jlpt => const [2, 3, 4][t - 1],
        LevelScale.korean => t,
        LevelScale.cefr => const [2, 3, 5][t - 1],
        null => null,
      },
  };
}

/// The English name of each learning language.
const _englishNames = {
  'en': 'English',
  'zh': 'Chinese',
  'ja': 'Japanese',
  'ko': 'Korean',
  'es': 'Spanish',
  'fr': 'French',
  'de': 'German',
  'it': 'Italian',
  'pt': 'Portuguese',
  'ru': 'Russian',
};

/// Searches for graded listening in [language] at [tier]: videos made for
/// learners, many titled in English ("Japanese comprehensible input
/// beginner") while spoken wholly in the language, the names of channels
/// known for them, and the language's own words for easy speech. The
/// channels are only searched for: what they bring still has to be heard
/// in the language and is measured like any other video.
List<String> gradedLevelQueries(String language, int tier) {
  final name = _englishNames[language] ?? language;
  final step = const ['beginner', 'intermediate', 'advanced'][tier.clamp(0, 2)];
  return ['$name comprehensible input $step', ...?_gradedQueries[language]];
}

const _gradedQueries = <String, List<String>>{
  'en': ['VOA Learning English', 'slow English', 'graded listening A2 B1', '6 minute English'],
  'zh': ['慢速中文', '可理解输入 中文', 'HSK 听力', '汉语 慢速故事'],
  'ja': ['やさしい日本語', 'ゆっくり日本語', '日本語 聴解 N3', '日本語多聴'],
  'ko': ['쉬운 한국어', '천천히 한국어', '한국어 듣기 연습', 'TOPIK 듣기'],
  'es': [
    'español comprensible',
    'español lento',
    'comprensión auditiva A2 B1',
    'historias en español'
  ],
  'fr': ['français facile', 'français lent', 'compréhension orale DELF', 'histoires en français'],
  'de': [
    'einfaches Deutsch',
    'langsam gesprochenes Deutsch',
    'Hörverstehen A2 B1',
    'Deutsch lernen Geschichten'
  ],
  'it': [
    'italiano lento',
    'italiano comprensibile',
    'comprensione orale italiano',
    'storie in italiano'
  ],
  'pt': [
    'português lento',
    'português compreensível',
    'português para estrangeiros',
    'histórias em português'
  ],
  'ru': ['медленный русский', 'понятный русский', 'аудирование РКИ', 'простые истории на русском'],
};

/// Searches for native videos in [language], written in the language
/// itself as its own speakers title them, so nothing is machine-
/// translated: everyday talk first, then news and talks; an advanced
/// learner the other way round. A search that runs out goes on with the
/// next.
List<List<String>> nativeLevelQueries(String language, int tier) {
  final [everyday, serious] = _nativeQueries[language] ?? _nativeQueries['en']!;
  return tier >= 2 ? [serious, everyday] : [everyday, serious];
}

const _nativeQueries = <String, List<List<String>>>{
  'en': [
    ['podcast conversation', 'daily life vlog', 'street interview'],
    ['documentary', 'news analysis', 'lecture'],
  ],
  'zh': [
    ['播客 聊天', '日常vlog', '街头采访'],
    ['纪录片', '深度解读', '讲座'],
  ],
  'ja': [
    ['雑談 ポッドキャスト', '日常 vlog', '街頭インタビュー'],
    ['ドキュメンタリー', 'ニュース 解説', '講演'],
  ],
  'ko': [
    ['팟캐스트 대화', '일상 브이로그', '길거리 인터뷰'],
    ['다큐멘터리', '뉴스 해설', '강연'],
  ],
  'es': [
    ['podcast conversación', 'vlog de mi día', 'entrevistas en la calle'],
    ['documental', 'análisis de noticias', 'conferencia'],
  ],
  'fr': [
    ['podcast conversation', 'vlog ma journée', 'micro-trottoir'],
    ['documentaire', "analyse de l'actualité", 'conférence'],
  ],
  'de': [
    ['Podcast Gespräch', 'Vlog mein Alltag', 'Straßenumfrage'],
    ['Dokumentation', 'Nachrichten Analyse', 'Vortrag'],
  ],
  'it': [
    ['podcast conversazione', 'vlog la mia giornata', 'interviste per strada'],
    ['documentario', 'analisi delle notizie', 'conferenza'],
  ],
  'pt': [
    ['podcast conversa', 'vlog do meu dia', 'entrevista na rua'],
    ['documentário', 'análise de notícias', 'palestra'],
  ],
  'ru': [
    ['подкаст разговор', 'влог мой день', 'опрос на улице'],
    ['документальный фильм', 'разбор новостей', 'лекция'],
  ],
};

/// The Chinese name of each, for lessons explained in Chinese, which are
/// titled "日语入门" rather than as a translation of English words.
const _chineseNames = {
  'en': '英语',
  'zh': '中文',
  'ja': '日语',
  'ko': '韩语',
  'es': '西班牙语',
  'fr': '法语',
  'de': '德语',
  'it': '意大利语',
  'pt': '葡萄牙语',
  'ru': '俄语',
};

/// What lessons of [language] at [level] call their level: the exam's
/// own name where the language has one (N5, HSK 3, TOPIK I), else CEFR.
String? levelTag(String language, int? level) {
  if (level == null) return null;
  if (language == 'en') {
    return EnglishLevel.values[level.clamp(0, EnglishLevel.gre.index)].cefr.replaceAll('+', '');
  }
  return switch (LevelScale.of(language)) {
    LevelScale.hsk => 'HSK ${level.clamp(1, 7)}',
    LevelScale.jlpt => 'N${6 - level.clamp(1, 5)}',
    LevelScale.korean => level <= 1 ? 'TOPIK I' : 'TOPIK II',
    LevelScale.cefr => const ['A1', 'A2', 'B1', 'B2', 'C1', 'C2'][level.clamp(1, 6) - 1],
    null => null,
  };
}

/// Lesson searches for [language] at [tier] explained in [explainedIn]:
/// English words (Chinese ones for Chinese) that explore's search
/// translation puts into the explanation language, with the level's name
/// ([tag]) added untranslated.
List<LessonQuery> lessonQueries(String language, int tier, ExploreLanguage explainedIn,
    {String? tag}) {
  if (explainedIn == ExploreLanguage.zh) {
    final name = _chineseNames[language] ?? language;
    final step = const ['入门', '中级', '高级'][tier.clamp(0, 2)];
    return [
      LessonQuery('$name$step 教程', tag: tag, translated: false),
      LessonQuery('$name 语法 讲解', tag: tag, translated: false),
      LessonQuery('$name 发音', translated: false),
    ];
  }
  final name = _englishNames[language] ?? language;
  final step = const ['for beginners', 'intermediate', 'advanced'][tier.clamp(0, 2)];
  return [
    LessonQuery('learn $name $step', tag: tag),
    LessonQuery('$name grammar lesson', tag: tag),
    LessonQuery('$name pronunciation'),
  ];
}

/// One lesson search: [words] to put into the explanation language, and
/// the level's name ([tag]) added untranslated.
@immutable
class LessonQuery {
  const LessonQuery(this.words, {this.tag, this.translated = true});
  final String words;
  final String? tag;

  /// Whether [words] still go into the explanation language.
  final bool translated;

  String withTag(String translatedWords) => tag == null ? translatedWords : '$translatedWords $tag';
}

/// How well a lesson's title matches [tag] (the learner's level): 2 when
/// it names it, 1 when it names no level, 0 when it names only others.
/// Each title goes to the native core once (crates/lumtub-learning/src/level.rs);
/// without it every title fits as one naming no level.
int lessonFit(String title, String? tag) => lessonFits([title], tag).single;

/// [lessonFit] of each of [titles], those not asked before in one call.
List<int> lessonFits(List<String> titles, String? tag) {
  if (tag == null) return [for (final _ in titles) 1];
  final key = '$tag\n';
  final missing = {
    for (final t in titles)
      if (!_fits.containsKey(key + t)) t
  }.toList();
  if (missing.isNotEmpty) {
    if (_fits.length + missing.length > 20000) _fits.clear();
    final answer = _level({'ask': 'fits', 'titles': missing, 'tag': tag});
    final fits = answer?['fits'];
    for (final (i, t) in missing.indexed) {
      _fits[key + t] = fits is List && i < fits.length && fits[i] is int ? fits[i] as int : 1;
    }
  }
  return [for (final t in titles) _fits[key + t]!];
}

/// [lessonFit] answers by tag and title, so a list sorted again asks
/// nothing.
final _fits = <String, int>{};

Map<String, dynamic>? _level(Map<String, Object?> request) {
  final answer = NativeCore.instance?.level(request);
  return answer == null || answer.isEmpty ? null : answer;
}

enum SpeechPace { slow, moderate, fast }

/// One video's subtitles, cut into words once and kept, so how much of it
/// the learner knows is worked out again on this device whenever they
/// learn words or change their level, without asking YouTube again.
@immutable
class LevelFeatures {
  const LevelFeatures({
    required this.language,
    required this.automatic,
    required this.words,
    required this.lines,
    required this.starts,
    required this.speech,
    required this.units,
    this.repeated = 0,
    this.rushed = 0,
  });

  final String language;

  /// From YouTube's automatic captions rather than the uploader's: the
  /// share known is an estimate, as recognition misses and mishears.
  final bool automatic;

  /// Each different word once.
  final List<WordToken> words;

  /// Each line's words, as indexes into [words]; a word that may be a
  /// name (capitalised inside a sentence) is written as `-(index + 1)`
  /// and counts only when the learner knows it.
  final List<List<int>> lines;

  /// When each line starts, in milliseconds.
  final List<int> starts;

  /// How long lines are on screen, overlaps counted once, in
  /// milliseconds: about how long people speak. A travel vlog of long
  /// silent views is not slow speech for them.
  final int speech;

  /// What is said, in [speechUnits].
  final int units;

  /// The share of lines that repeat the line before (three times or more
  /// in a row) and of ten-second stretches faster than two and a half
  /// times the everyday pace: signs of captions gone wrong.
  final double repeated;
  final double rushed;

  /// How far the subtitles can be trusted, from 0 to 100: automatic
  /// captions less, and less again when they repeat themselves or race.
  /// Below 60 a video is left out of the order by difficulty.
  int get confidence {
    var c = 100;
    if (automatic) c -= 10;
    if (repeated > 0.25) {
      c -= 35;
    } else if (repeated > 0.10) {
      c -= 15;
    }
    if (rushed > 0.30) {
      c -= 30;
    } else if (rushed > 0.15) {
      c -= 15;
    }
    return c.clamp(0, 100);
  }

  static const version = 2;

  Map<String, Object?> toJson() => {
        'v': version,
        'l': language,
        'a': automatic,
        'w': [
          for (final t in words) [t.text, t.lookup, t.language]
        ],
        'x': lines,
        's': starts,
        'd': speech,
        'u': units,
        'r': repeated,
        'f': rushed,
      };

  static LevelFeatures? fromJson(Object? raw) {
    if (raw is! Map || raw['v'] != version) return null;
    final language = raw['l'],
        automatic = raw['a'],
        words = raw['w'],
        lines = raw['x'],
        starts = raw['s'],
        speech = raw['d'],
        units = raw['u'];
    if (language is! String ||
        automatic is! bool ||
        words is! List ||
        lines is! List ||
        starts is! List ||
        speech is! int ||
        units is! int) {
      return null;
    }
    if (lines.length != starts.length ||
        words.length > 100000 ||
        lines.length > 100000 ||
        speech < 0 ||
        units < 0) {
      return null;
    }
    double share(Object? v) => v is num && v.isFinite ? v.toDouble().clamp(0, 1) : 0;
    final tokens = <WordToken>[];
    for (final w in words) {
      if (w is! List ||
          w.length != 3 ||
          w[0] is! String ||
          (w[1] != null && w[1] is! String) ||
          (w[2] != null && w[2] is! String)) {
        return null;
      }
      tokens.add(WordToken(w[0] as String, null,
          isWord: true, lookup: w[1] as String?, language: w[2] as String?));
    }
    final rows = <List<int>>[];
    for (final line in lines) {
      if (line is! List) return null;
      final row = <int>[];
      for (final i in line) {
        if (i is! int || (i >= 0 ? i : -i - 1) >= tokens.length) return null;
        row.add(i);
      }
      rows.add(row);
    }
    return LevelFeatures(
      language: language,
      automatic: automatic,
      words: tokens,
      lines: rows,
      starts: [for (final s in starts) s is int ? s : 0],
      speech: speech,
      units: units,
      repeated: share(raw['r']),
      rushed: share(raw['f']),
    );
  }
}

/// [cues] (start and end in milliseconds, text) cut into words with
/// [learning]'s dictionaries, a few lines at a time so the interface
/// never waits. Null when nothing in them is a word of a dictionary.
Future<LevelFeatures?> levelFeaturesOf(
    Learning learning, String language, List<(int, int, String)> cues,
    {required bool automatic}) async {
  final words = <WordToken>[];
  final index = <String, int>{};
  final lines = <List<int>>[];
  final starts = <int>[];
  // Each line's words as the native core counts what they say.
  final said = <List<List<String?>>>[];
  for (final (i, (start, _, text)) in cues.indexed) {
    if (i % 40 == 39) await Future<void>.delayed(Duration.zero);
    final tokens = learning.wordsOf(text);
    final row = <int>[];
    final spoken = <List<String?>>[];
    var first = true;
    for (final t in tokens ?? const <WordToken>[]) {
      if (!t.isWord) {
        if (_sentenceEnd.hasMatch(t.text)) first = true;
        continue;
      }
      final sentenceStart = first;
      first = false;
      if (!KnownWords.counts(t)) continue;
      spoken.add([t.text, t.reading]);
      final key = KnownWords.tokenKey(t);
      final at = index.putIfAbsent(key, () {
        words.add(WordToken(t.text, null, isWord: true, lookup: t.lookup, language: t.language));
        return words.length - 1;
      });
      row.add(!sentenceStart && looksLikeName(t) ? -at - 1 : at);
    }
    said.add(spoken);
    lines.add(row);
    starts.add(start);
  }
  if (words.isEmpty) return null;
  // How much is said and how fast, and whether the captions look broken:
  // one call for the whole video (crates/lumtub-learning/src/level.rs).
  final speech = _level({
    'ask': 'speech',
    'language': language,
    'cues': [
      for (final (start, end, text) in cues) [start, end, text]
    ],
    'said': said,
  });
  if (speech == null) return null;
  final units = speech['units'];
  return LevelFeatures(
    language: language,
    automatic: automatic,
    words: words,
    lines: lines,
    starts: starts,
    speech: speech['speech'] as int? ?? 0,
    units: units is List ? units.fold<int>(0, (sum, u) => sum + (u is int ? u : 0)) : 0,
    repeated: (speech['repeated'] as num? ?? 0).toDouble(),
    rushed: (speech['rushed'] as num? ?? 0).toDouble(),
  );
}

final _sentenceEnd = RegExp(r'[.!?…。！？]');

/// What a video's [LevelFeatures] say for one learner.
@immutable
class LevelMeasure {
  const LevelMeasure(
      {required this.known,
      required this.said,
      required this.newWords,
      required this.perMinute,
      required this.newPerMinute,
      required this.hardestMinute,
      this.learning = 0});

  /// Different words of the vocabulary book being learnt that it says:
  /// a video that brings them back helps them stay (narrow listening).
  final int learning;

  /// The share of what is said known, each word counted every time.
  final double known;
  final int said;

  /// Different words not known.
  final int newWords;

  /// [speechUnits] said a minute of speech, and words not known.
  final double perMinute;
  final double newPerMinute;

  /// The share known in the hardest minutes: the tenth percentile of
  /// minute-long stretches, a half minute apart; null when too few say
  /// enough to tell.
  final double? hardestMinute;
}

/// How much of [features] a learner knows: [knows] says whether they know
/// a word (marked, reviewed until it stays, or at or below their level);
/// [characters] are the Chinese and Japanese characters of words they
/// know elsewhere. As `coverage` in the core counts: a new Chinese or
/// Japanese word made only of known characters counts as half known.
///
/// With [chance], a word not known still counts by its chance of being
/// known (the learner model): what is understood is the expected share.
/// [learning] says which words are being learnt. The callbacks are asked
/// once a word here; the counting is the native core's, in one call
/// (crates/lumtub-learning/src/level.rs).
LevelMeasure measureLevel(
    LevelFeatures features, bool Function(WordToken word) knows, Set<int> characters,
    {double Function(WordToken word)? chance, bool Function(WordToken word)? learning}) {
  final known = [for (final w in features.words) knows(w)];
  final answer = _level({
    'ask': 'measure',
    'features': {
      'language': features.language,
      'words': [for (final w in features.words) w.text],
      'lines': features.lines,
      'starts': features.starts,
      'speech': features.speech,
      'units': features.units,
    },
    'learner': {
      'known': known,
      if (chance != null)
        'chance': [for (final (i, w) in features.words.indexed) known[i] ? 1.0 : chance(w)],
      if (learning != null)
        'learning': [for (final (i, w) in features.words.indexed) !known[i] && learning(w)],
      'characters': characters.toList(),
    },
  });
  double share(Object? v) => v is num ? v.toDouble() : 0;
  return LevelMeasure(
    known: share(answer?['known']),
    said: answer?['said'] as int? ?? 0,
    newWords: answer?['newWords'] as int? ?? 0,
    perMinute: share(answer?['perMinute']),
    newPerMinute: share(answer?['newPerMinute']),
    hardestMinute: (answer?['hardestMinute'] as num?)?.toDouble(),
    learning: answer?['learning'] as int? ?? 0,
  );
}

/// What a video was found to be for the learner, kept so a list shown
/// again needs nothing worked out or fetched.
@immutable
class LevelReading {
  const LevelReading({
    required this.language,
    required this.known,
    required this.automatic,
    required this.newWords,
    required this.perMinute,
    required this.newPerMinute,
    required this.hardestMinute,
    required this.at,
    required this.stamp,
    this.confidence = 100,
    this.learning = 0,
  });

  /// [LevelMeasure.learning].
  final int learning;

  final String language;

  /// The share of what is said the learner knows; null when the video
  /// had no subtitles in [language] that could be read.
  final double? known;
  final bool automatic;
  final int newWords;
  final double perMinute;
  final double newPerMinute;
  final double? hardestMinute;

  /// [LevelFeatures.confidence].
  final int confidence;

  /// When the subtitles were fetched, in seconds since 1970.
  final int at;

  /// What the learner knew when it was worked out ([LevelVideos.stampOf]):
  /// with another, it is worked out again from the kept features.
  final String stamp;

  /// The share known as a listener feels it: [known], less for speech
  /// faster than the language's everyday pace (more for slower, a
  /// little) and for hard stretches well below the whole. Worked out by
  /// the native core (`derive` in crates/lumtub-learning/src/level.rs), for
  /// all readings kept in one call ([settle]).
  double? get heard => _derived.heard;

  /// The band, from [heard]; slow speech orders a video sooner but never
  /// puts it in an easier band than the words alone do.
  VideoLevel? get level => _derived.level;

  /// How far the subtitles can be trusted to order by, from 0 to 1:
  /// written ones fully, automatic ones less, ones that look broken
  /// least. Orders only; [known] stays as measured.
  double get trust => _derived.trust;

  /// Whether the subtitles look too broken to order the video by.
  bool get unreliable => _derived.unreliable;

  /// Whether they look doubtful enough to say so.
  bool get doubtful => _derived.doubtful;

  SpeechPace get pace => _derived.pace;

  _Derived get _derived {
    if (_derivedOf[this] case final kept?) return kept;
    settle([this]);
    return _derivedOf[this]!;
  }

  Map<String, Object?> _coreJson() => {
        'language': language,
        'known': known,
        'automatic': automatic,
        'perMinute': perMinute,
        'hardestMinute': hardestMinute,
        'confidence': confidence,
        'learning': learning,
      };

  /// Works out what follows from each of [readings] not worked out yet,
  /// in one call to the native core.
  static void settle(Iterable<LevelReading> readings) {
    final missing = [
      for (final r in readings)
        if (_derivedOf[r] == null) r
    ];
    if (missing.isEmpty) return;
    final answer = _level({
      'ask': 'readings',
      'readings': [for (final r in missing) r._coreJson()],
    })?['readings'];
    for (final (i, r) in missing.indexed) {
      final row = answer is List && i < answer.length ? answer[i] : null;
      _derivedOf[r] = switch (row) {
        [
          final num? heard,
          final int? level,
          final int pace,
          final num trust,
          final bool unreliable,
          final bool doubtful
        ] =>
          (
            heard: heard?.toDouble(),
            level: level == null || level >= VideoLevel.values.length
                ? null
                : VideoLevel.values[level],
            pace: SpeechPace.values[pace.clamp(0, SpeechPace.values.length - 1)],
            trust: trust.toDouble(),
            unreliable: unreliable,
            doubtful: doubtful,
          ),
        _ => (
            heard: null,
            level: null,
            pace: SpeechPace.moderate,
            trust: 0.3,
            unreliable: true,
            doubtful: true,
          ),
      };
    }
  }

  static LevelReading none(String language, int at) => LevelReading(
      language: language,
      known: null,
      automatic: false,
      newWords: 0,
      perMinute: 0,
      newPerMinute: 0,
      hardestMinute: null,
      at: at,
      stamp: '');

  static LevelReading of(LevelFeatures features, LevelMeasure measure,
          {required int at, required String stamp}) =>
      LevelReading(
        language: features.language,
        known: measure.known,
        automatic: features.automatic,
        newWords: measure.newWords,
        perMinute: measure.perMinute,
        newPerMinute: measure.newPerMinute,
        hardestMinute: measure.hardestMinute,
        confidence: features.confidence,
        at: at,
        stamp: stamp,
        learning: measure.learning,
      );

  double _round(double v) => (v * 1000).roundToDouble() / 1000;

  Map<String, Object?> toJson() => {
        'l': language,
        if (known != null) 'k': _round(known!),
        if (automatic) 'a': true,
        'n': newWords,
        'p': _round(perMinute),
        'q': _round(newPerMinute),
        if (hardestMinute != null) 'h': _round(hardestMinute!),
        'c': confidence,
        if (learning > 0) 'g': learning,
        't': at,
        'v': stamp,
      };

  static LevelReading? fromJson(Object? raw) {
    if (raw is! Map) return null;
    final language = raw['l'],
        known = raw['k'],
        newWords = raw['n'],
        per = raw['p'],
        newPer = raw['q'],
        hardest = raw['h'],
        at = raw['t'],
        stamp = raw['v'],
        confidence = raw['c'] ?? 100;
    if (language is! String ||
        language.length > 8 ||
        at is! int ||
        newWords is! int ||
        stamp is! String ||
        stamp.length > 400) {
      return null;
    }
    bool share(Object? v) => v == null || (v is num && v.isFinite && v >= 0 && v <= 1);
    bool rate(Object? v) => v is num && v.isFinite && v >= 0 && v < 100000;
    if (!share(known) ||
        !share(hardest) ||
        !rate(per) ||
        !rate(newPer) ||
        confidence is! int ||
        confidence < 0 ||
        confidence > 100) {
      return null;
    }
    return LevelReading(
      language: language,
      known: (known as num?)?.toDouble(),
      automatic: raw['a'] == true,
      newWords: newWords,
      perMinute: (per as num).toDouble(),
      newPerMinute: (newPer as num).toDouble(),
      hardestMinute: (hardest as num?)?.toDouble(),
      confidence: confidence,
      at: at,
      stamp: stamp,
      learning: raw['g'] is int ? (raw['g'] as int).clamp(0, 100000) : 0,
    );
  }
}

/// What a measuring pass went over, for the page and the log: videos
/// asked about, measured, without subtitles, not answered, skipped for
/// their channel; and whether it stopped at its budget of new videos
/// ([LevelVideos.budget]) or because YouTube stopped answering.
typedef LevelCheck = ({
  int asked,
  int measured,
  int noSubtitles,
  int failed,
  int skipped,
  bool budgetSpent,
  bool refused
});

/// Reads videos' subtitles in the language learnt, keeps their
/// [LevelFeatures] (one small file each) and what they told
/// ([LevelReading]), so a video is fetched once: a list shown again, a
/// level changed or words learnt cost YouTube nothing more.
class LevelVideos extends ChangeNotifier {
  LevelVideos(this._client);

  final http.Client _client;
  late final _probe = YoutubePlayerProbe(_client);

  /// Videos whose features are kept; the oldest go first.
  static const limit = 1500;

  /// How long features hold: YouTube may correct subtitles meanwhile.
  static const keptFor = Duration(days: 30);

  /// How long "no subtitles" holds: YouTube may make some by then.
  static const noSubtitlesFor = Duration(days: 7);

  /// Subtitle files are a few hundred kilobytes for an hour.
  static const subtitleLimit = 4 << 20;

  /// Videos read at once. Each may cost a `/player` request, spaced and
  /// held back while a video starts as every lookup for a list is
  /// ([YoutubePlayerProbe.post]), and a subtitle file; phones read fewer.
  static final parallel = Platform.isIOS || Platform.isAndroid ? 2 : 4;

  /// New videos one pass fetches subtitles of at most, before it waits
  /// for the learner to ask for more: a budget of requests, not a limit
  /// YouTube is known to keep.
  static const budget = 40;

  /// Answers missed in a row before a pass stops: YouTube is refusing
  /// (it asks this network to prove it is no bot) and asking on would only
  /// keep it refusing, playback included.
  static const refusalsBeforeStop = 5;

  /// A channel with this many of its videos read, none of them easy
  /// enough to follow, is left out for the language without reading more.
  static const channelGiveUp = 6;

  /// For learners without the pack: native videos measured for them the
  /// first time, then new ones each day. Videos once shown stay shown.
  static const freeFirst = 8;
  static const freeDaily = 3;

  static const _fields = 'playabilityStatus.status,$captionTrackFields';

  File? _file;
  Directory? _folder;
  Future<void>? _opening;
  final _readings = <String, LevelReading>{};
  final _reading = <String, Future<LevelReading?>>{};
  final _waiting = <Completer<void>>[];
  int _running = 0;

  /// How long one video's subtitles may take, all apps asked included.
  static const readTimeout = Duration(seconds: 40);

  /// How long one subtitle file may take to arrive.
  static const fetchTimeout = Duration(seconds: 15);
  Timer? _saving;

  /// Per `language|channel id`: videos read and how many of them a
  /// learner could follow (known 90 % or more) when read.
  final _channels = <String, (int, int)>{};
  static const _channelsKept = 3000;

  /// Native videos shown to a learner without the pack, and the day (as
  /// yyyy-mm-dd) and count of the newest ones.
  final _granted = <String>{};
  String _grantDay = '';
  int _grantedOnDay = 0;
  static const _grantedKept = 500;

  /// Videos the learner said were too hard (1) or too easy (-1), per
  /// `language|video id`, newest last.
  final _felt = <String, int>{};
  static const _feltKept = 500;

  /// How far the learner's answers move what counts as right for them:
  /// the share of words known that is aimed at, up when videos felt too
  /// hard, down when too easy. Per language, from [feltLeast] to
  /// [feltMost], so the aim for the right band stays within 93.5–99 %.
  final _feltShift = <String, double>{};
  final _feltCount = <String, int>{};

  /// Languages whose learners were asked their level on first coming to
  /// the picks, whatever they answered (skipping included).
  final _levelAsked = <String>{};
  static const feltMost = 0.025, feltLeast = -0.03;

  /// The step for the learner's [count]th answer in a language: full at
  /// first, then half after five and a quarter after fifteen, so the aim
  /// settles instead of swinging.
  static double feltStep(bool tooHard, int count) =>
      (_level({'ask': 'feltStep', 'tooHard': tooHard, 'count': count})?['step'] as num?)
          ?.toDouble() ??
      0;

  /// The app that last gave subtitles that could be read: asked first.
  PlayerClient _first = PlayerClient.quick;

  /// The language last looked for, and the lessons' language; null until
  /// picked.
  String? language;
  ExploreLanguage? explainedIn;

  /// Reads what was kept in [file]; features go in [folder].
  Future<void> open(File file, Directory folder) => _opening ??= _open(file, folder);

  Future<void> _open(File file, Directory folder) async {
    _file = file;
    _folder = folder;
    try {
      if (!await file.exists()) return;
      final text = await file.readAsString();
      final json = await (text.length < 64 << 10
          ? Future.value(jsonDecode(text))
          : Isolate.run(() => jsonDecode(text)));
      if (json is! Map) return;
      if (json['language'] case final String picked when picked.length <= 8) language = picked;
      if (json['explainedIn'] case final String picked) {
        explainedIn = ExploreLanguage.values
            .where((l) => l.name == picked && l != ExploreLanguage.any)
            .firstOrNull;
      }
      if (json['videos'] case final Map<dynamic, dynamic> videos) {
        for (final MapEntry(:key, :value) in videos.entries) {
          if (!_id.hasMatch('$key')) continue;
          if (LevelReading.fromJson(value) case final reading?) _readings['$key'] = reading;
        }
        // What follows from every reading, in one call rather than one a card.
        LevelReading.settle(_readings.values);
      }
      if (json['channels'] case final Map<dynamic, dynamic> channels) {
        for (final MapEntry(:key, :value) in channels.entries.take(_channelsKept)) {
          if ('$key'.length > 80 || value is! List || value.length != 2) continue;
          if (value case [final int read, final int fit]
              when read >= 0 && fit >= 0 && fit <= read) {
            _channels['$key'] = (read, fit);
          }
        }
      }
      if (json['felt'] case final Map<dynamic, dynamic> felt) {
        for (final MapEntry(:key, :value) in felt.entries.take(_feltKept)) {
          if ('$key'.length <= 40 && (value == 1 || value == -1)) _felt['$key'] = value as int;
        }
      }
      if (json['feltShift'] case final Map<dynamic, dynamic> shifts) {
        for (final MapEntry(:key, :value) in shifts.entries) {
          if (value is num && '$key'.length <= 12) {
            _feltShift['$key'] = value.toDouble().clamp(feltLeast, feltMost);
          }
        }
      }
      if (json['levelAsked'] case final List<dynamic> asked) {
        _levelAsked.addAll(asked.whereType<String>().where((l) => l.length <= 12));
      }
      if (json['feltCount'] case final Map<dynamic, dynamic> counts) {
        for (final MapEntry(:key, :value) in counts.entries) {
          if (value is int && value >= 0 && '$key'.length <= 12) _feltCount['$key'] = value;
        }
      }
      if (json['granted'] case final List<dynamic> granted) {
        _granted.addAll(granted.whereType<String>().where(_id.hasMatch).take(_grantedKept));
      }
      if (json['grantDay'] case final String day when day.length == 10) _grantDay = day;
      if (json['grantedOnDay'] case final int count when count >= 0) _grantedOnDay = count;
      notifyListeners();
    } catch (e) {
      logWarn('Could not read the level videos: $e');
    }
  }

  static final _id = RegExp(r'^[A-Za-z0-9_-]{11}$');

  LevelReading? readingOf(String id) => _readings[id];

  /// Whether a learner of [language] was asked their level already.
  bool levelAsked(String language) => _levelAsked.contains(language);

  void markLevelAsked(String language) {
    if (language.length <= 12 && _levelAsked.add(language)) _changed();
  }

  /// Whether the learner said video [id] was too hard (1) or too easy
  /// (-1) in [language]; null when not asked.
  int? feltOf(String language, String id) => _felt['$language|$id'];

  /// How much more of the words a recommended video should hold known in
  /// [language] than measured alone says, from what the learner answered.
  double feltShift(String language) => _feltShift[language] ?? 0;

  /// The learner found [item] too hard ([tooHard]) or too easy: it is not
  /// recommended again, later picks in [language] lean the other way, and
  /// a channel found too hard counts as one a learner could not follow.
  void feel(String language, VideoItem item, {required bool tooHard}) {
    final key = '$language|${item.id}';
    final before = _felt.remove(key);
    final now = tooHard ? 1 : -1;
    _felt[key] = now;
    while (_felt.length > _feltKept) {
      _felt.remove(_felt.keys.first);
    }
    // A changed answer on the same video takes its first one back.
    final count = _feltCount[language] ?? 0;
    var shift = _feltShift[language] ?? 0;
    if (before != null) shift -= before * feltStep(before == 1, count);
    shift += now * feltStep(tooHard, count);
    if (before == null) _feltCount[language] = count + 1;
    _feltShift[language] = shift.clamp(feltLeast, feltMost);
    if (tooHard && before != 1) _countChannel(language, item.channelId, 0);
    _changed();
  }

  /// Remembers the language picked and the lessons' language.
  void choose({String? language, ExploreLanguage? explainedIn}) {
    if (language != null) this.language = language;
    if (explainedIn != null) this.explainedIn = explainedIn;
    _changed();
  }

  /// What the learner knows of [language] now, in a few characters: the
  /// levels, how many words were marked, how many reviewed until known.
  static String stampOf(Learning learning, KnownWords known) =>
      '${learning.levelKey}|${known.marked}|${known.reviewedKnown}|'
      '${learnerModelOf(known.book).events.length ~/ 50}';

  File? _featuresFile(String id) =>
      _folder == null ? null : File('${_folder!.path}${Platform.pathSeparator}$id.json.gz');

  /// The share of a channel's videos read in [language] that a learner
  /// could follow, from 0 to 1; null before any was read.
  double? channelFit(String language, String? channel) {
    if (channel == null) return null;
    final (read, fit) = _channels['$language|$channel'] ?? (0, 0);
    return read == 0 ? null : fit / read;
  }

  bool _channelGivenUp(String language, String? channel) {
    if (channel == null) return false;
    final (read, fit) = _channels['$language|$channel'] ?? (0, 0);
    return read >= channelGiveUp && fit == 0;
  }

  void _countChannel(String language, String? channel, double known) {
    if (channel == null || channel.length > 64) return;
    final key = '$language|$channel';
    final (read, fit) = _channels.remove(key) ?? (0, 0);
    _channels[key] = (read + 1, fit + (known >= 0.90 ? 1 : 0));
    while (_channels.length > _channelsKept) {
      _channels.remove(_channels.keys.first);
    }
  }

  static String get _today => DateTime.now().toIso8601String().substring(0, 10);

  /// New native videos a learner without the pack may still be shown
  /// today.
  int get freeLeft {
    if (_granted.length < freeFirst) return freeFirst - _granted.length;
    return _grantDay == _today ? (freeDaily - _grantedOnDay).clamp(0, freeDaily) : freeDaily;
  }

  /// Whether native video [id] may be shown measured to a learner
  /// without the pack: one shown before always, a new one while
  /// [freeLeft] allows, which it then takes. A video only counts once it
  /// is shown, so a search that finds none takes nothing.
  bool showFree(String id) {
    if (_granted.contains(id)) return true;
    if (freeLeft <= 0) return false;
    final first = _granted.length < freeFirst;
    _granted.add(id);
    while (_granted.length > _grantedKept) {
      _granted.remove(_granted.first);
    }
    if (!first) {
      if (_grantDay != _today) {
        _grantDay = _today;
        _grantedOnDay = 0;
      }
      _grantedOnDay++;
    }
    _changed();
    return true;
  }

  bool wasShownFree(String id) => _granted.contains(id);

  /// Passes on the lines of [lines] whose videos could be measured in
  /// [language], each read once at most ([parallel] at a time), as they are
  /// measured. Videos read before are worked out again on this device
  /// when what the learner knows changed. At most [budget] times [rounds]
  /// new videos are fetched; a pass also stops when YouTube stops
  /// answering. [languages] may hold the subtitle tracks of the language
  /// check's answer, so `/player` is not asked twice. No new video is
  /// fetched once [enough] says so. [done] hears what was gone over.
  Stream<String> measured(
    Stream<String> lines, {
    required String language,
    required Learning learning,
    required KnownWords known,
    VideoLanguages? languages,
    int rounds = 1,
    bool Function()? enough,
    Duration? keepAfter,
    void Function(LevelCheck check)? done,
  }) async* {
    await _opening;
    final pending = <_Pending>[];
    var stopped = false;
    var asked = 0, measured = 0, none = 0, failed = 0, skipped = 0, fetched = 0, missedInRow = 0;
    var spent = false, refused = false;
    final clock = Stopwatch()..start();
    Iterable<String> ready() sync* {
      final now = clock.elapsed;
      for (final p in pending
          .where((p) => p.done || (keepAfter != null && now - p.since >= keepAfter))
          .toList()) {
        pending.remove(p);
        if (keepAfter != null) {
          yield p.original;
        } else if (p.line case final line?) {
          yield line;
        }
      }
    }

    // The first pending answer, or with [keepAfter] the time the oldest
    // one is let through unmeasured.
    Future<void> next() => Future.any([
          for (final p in pending) p.future,
          if (keepAfter != null)
            Future<void>.delayed(pending
                .map((p) => keepAfter - (clock.elapsed - p.since))
                .reduce((a, b) => a < b ? a : b)),
        ]);

    if (languages != null) languages.keepCaptionTracks++;
    try {
      await for (final line in lines) {
        final item = parseListingEntry(line);
        if (item is! VideoItem) continue;
        if (item.isLive || item.isUpcoming || item.membersOnly) continue;
        asked++;
        final now = DateTime.now().millisecondsSinceEpoch ~/ 1000;
        final reading = _readings[item.id];
        if (reading != null &&
            reading.language == language &&
            reading.known == null &&
            now - reading.at < noSubtitlesFor.inSeconds) {
          none++;
          if (keepAfter != null) yield line;
          continue;
        }
        final cached = reading != null &&
            reading.language == language &&
            reading.known != null &&
            now - reading.at < keptFor.inSeconds;
        if (!cached) {
          if (enough?.call() ?? false) break;
          if (_channelGivenUp(language, item.channelId)) {
            skipped++;
            if (keepAfter != null) yield line;
            continue;
          }
          // Past the budget, or YouTube stopped answering: a list that keeps
          // every video goes on unmeasured, another stops.
          final full = fetched >= budget * rounds;
          final refusing = missedInRow >= refusalsBeforeStop;
          if (full || refusing) {
            spent = spent || full;
            refused = refused || refusing;
            if (keepAfter == null) break;
            yield line;
            continue;
          }
          fetched++;
        }
        pending.add(_Pending(
            line,
            clock.elapsed,
            _read(item.id, item.channelId, language, learning, known, languages, () => !stopped)
                .then((reading) {
              if (reading == null) {
                failed++;
                missedInRow++;
                return null;
              }
              missedInRow = 0;
              if (reading.known == null) {
                none++;
                return null;
              }
              measured++;
              return line;
            })));
        yield* Stream.fromIterable(ready());
        while (pending.length >= parallel * 2) {
          await next();
          yield* Stream.fromIterable(ready());
        }
      }
      while (pending.isNotEmpty) {
        await next();
        yield* Stream.fromIterable(ready());
      }
    } finally {
      stopped = true;
      if (languages != null) languages.keepCaptionTracks--;
      done?.call((
        asked: asked,
        measured: measured,
        noSubtitles: none,
        failed: failed,
        skipped: skipped,
        budgetSpent: spent,
        refused: refused
      ));
      if (asked > 0) {
        logInfo(
            'Level videos $language: measured $measured of $asked in ${(clock.elapsedMilliseconds / 1000).toStringAsFixed(1)} s, '
            '$fetched fetched, $none without subtitles in $language, $failed not answered, $skipped skipped for their channel'
            '${spent ? '; stopped at the budget' : ''}${refused ? '; stopped as YouTube stopped answering' : ''}');
      }
    }
  }

  Future<LevelReading?> _read(String id, String? channel, String language, Learning learning,
          KnownWords known, VideoLanguages? languages, bool Function() wanted) =>
      _reading[id] ??= _readOnce(id, channel, language, learning, known, languages, wanted)
          .whenComplete(() => _reading.remove(id));

  Future<LevelReading?> _readOnce(String id, String? channel, String language, Learning learning,
      KnownWords known, VideoLanguages? languages, bool Function() wanted) async {
    final stamp = stampOf(learning, known);
    final now = DateTime.now().millisecondsSinceEpoch ~/ 1000;
    final reading = _readings[id];
    final fresh = reading != null &&
        reading.language == language &&
        reading.known != null &&
        now - reading.at < keptFor.inSeconds;
    if (fresh && reading.stamp == stamp) return reading;
    if (fresh) {
      // What the learner knows changed: worked out again from the kept
      // words, without asking YouTube.
      final features = await _loadFeatures(id);
      if (features != null && features.language == language) {
        final again = LevelReading.of(features, _measure(features, learning, known),
            at: reading.at, stamp: stamp);
        _keep(id, again);
        return again;
      }
    }
    while (_running >= parallel) {
      final turn = Completer<void>();
      _waiting.add(turn);
      await turn.future;
    }
    // The list that asked was closed meanwhile: nothing is fetched for it.
    if (!wanted()) {
      if (_waiting.isNotEmpty) _waiting.removeAt(0).complete();
      return null;
    }
    _running++;
    try {
      // A request that never ends must not hold its place for good: every
      // later list would wait behind it.
      final subtitles = await _subtitles(id, language, languages?.captionTracks(id))
          .timeout(readTimeout, onTimeout: () {
        logInfo(
            'Level videos: the subtitles of $id took over ${readTimeout.inSeconds} s; left out');
        return null;
      });
      if (subtitles == null) return null;
      final (cues, automatic) = subtitles;
      final features = cues.isEmpty
          ? null
          : await levelFeaturesOf(learning, language, cues, automatic: automatic);
      final LevelReading result;
      if (features == null) {
        result = LevelReading.none(language, now);
      } else {
        final measure = _measure(features, learning, known);
        // Too few words to say: a music video, a few lines of speech.
        result = measure.said < 40
            ? LevelReading.none(language, now)
            : LevelReading.of(features, measure, at: now, stamp: stamp);
        if (result.known != null) {
          await _saveFeatures(id, features);
          _countChannel(language, channel, measure.known);
          // Every list's card then says how hard it is too.
          videoDifficulty.remember(id, measure.known);
        }
      }
      _keep(id, result);
      return result;
    } catch (e) {
      logDebug(() => 'Level videos: could not read $id: $e');
      return null;
    } finally {
      _running--;
      if (_waiting.isNotEmpty) _waiting.removeAt(0).complete();
    }
  }

  static LevelMeasure _measure(LevelFeatures features, Learning learning, KnownWords known) {
    // Every word's chance in one call, not one a word.
    final chances = learning.chancesKnown(features.words, known);
    final below = learning.belowLevelAll(features.words);
    final at = {for (final (i, w) in features.words.indexed) w: i};
    return measureLevel(
        features, (w) => known.knows(w) || below[at[w]!], known.characters(features.language),
        chance: (w) => chances[at[w]!], learning: known.learning);
  }

  Future<LevelFeatures?> _loadFeatures(String id) async {
    final file = _featuresFile(id);
    if (file == null) return null;
    try {
      final bytes = await file.readAsBytes();
      if (bytes.length > subtitleLimit) return null;
      return await Isolate.run(() {
        final text = utf8.decode(gzip.decode(bytes));
        // Written here, but read as outside data all the same.
        if (text.length > 4 * subtitleLimit) return null;
        return LevelFeatures.fromJson(jsonDecode(text));
      });
    } catch (_) {
      return null;
    }
  }

  Future<void> _saveFeatures(String id, LevelFeatures features) async {
    final file = _featuresFile(id);
    if (file == null) return;
    try {
      final json = features.toJson();
      final bytes = await Isolate.run(() => gzip.encode(utf8.encode(jsonEncode(json))));
      await file.parent.create(recursive: true);
      await file.writeAsBytes(bytes);
    } catch (e) {
      logDebug(() => 'Level videos: could not keep the words of $id: $e');
    }
  }

  void _keep(String id, LevelReading reading) {
    _readings.remove(id);
    _readings[id] = reading;
    while (_readings.length > limit) {
      final oldest = _readings.keys.first;
      _readings.remove(oldest);
      final file = _featuresFile(oldest);
      if (file != null) unawaited(file.delete().then((_) {}, onError: (_) {}));
    }
    _changed();
  }

  /// [id]'s own subtitles in [language] as (start ms, end ms, text) cues,
  /// and whether YouTube made them from the audio: the uploader's when
  /// there are some, else YouTube's automatic captions. No cues when it
  /// has neither in [language]; null when YouTube did not answer.
  /// [known] are tracks the language check's answer listed. Otherwise
  /// each of YouTube's apps is asked in turn, as one may give subtitles
  /// another holds back.
  Future<(List<(int, int, String)>, bool)?> _subtitles(
      String id, String language, List<CaptionTrack>? known) async {
    if (known != null) {
      final track = captionTrackIn(known, language);
      if (track == null && known.isNotEmpty) return (const <(int, int, String)>[], false);
      if (track != null) {
        if (await _fetchCues(id, track, 'the language check') case final cues?) {
          return (cues, track.automatic);
        }
      }
    }
    var answered = false;
    for (final client in [_first, ...PlayerClient.values.where((c) => c != _first)]) {
      final List<int> bytes;
      try {
        bytes = await _probe.fetchAs(client, id, _fields, expect: 'playabilityStatus');
      } on YoutubeRefused {
        break;
      } catch (e) {
        logDebug(() => 'Level videos: the ${client.name} app gave no answer for $id: $e');
        continue;
      }
      answered = true;
      final tracks = bytes.length < 32 << 10
          ? captionTracksOf(bytes)
          : await Isolate.run(() => captionTracksOf(bytes));
      final track = captionTrackIn(tracks, language);
      if (track == null) {
        // The same in every app's answer where it gives any.
        if (tracks.isNotEmpty) return (const <(int, int, String)>[], false);
        continue;
      }
      if (await _fetchCues(id, track, 'the ${client.name} app') case final cues?) {
        if (client != _first) {
          logInfo(
              'Level videos: the ${client.name} app gives subtitles that can be read; asking it first');
          _first = client;
        }
        return (cues, track.automatic);
      }
    }
    return answered ? (const <(int, int, String)>[], false) : null;
  }

  Future<List<(int, int, String)>?> _fetchCues(String id, CaptionTrack track, String from) async {
    final url = timedTextUrl(track);
    if (url == null) return null;
    try {
      final (status, body) =
          await getBounded(_client, url, limit: subtitleLimit).timeout(fetchTimeout);
      if (status != 200 || body.isEmpty) {
        logDebug(() =>
            'Level videos: subtitles of $id from $from answered HTTP $status with ${body.length} bytes');
        return null;
      }
      final vtt = utf8.decode(body, allowMalformed: true);
      final cues = await Isolate.run(() => [
            for (final c in WebVtt.cues(vtt))
              if (cueTimes(c.timing) case (final start, final end)) (start, end, c.text),
          ]);
      return cues.isEmpty ? null : cues;
    } catch (e) {
      logDebug(() => 'Level videos: could not fetch the subtitles of $id: $e');
      return null;
    }
  }

  void _changed() {
    notifyListeners();
    _saving?.cancel();
    _saving = Timer(const Duration(seconds: 2), () => unawaited(_save()));
  }

  Future<void> _save() async {
    final file = _file;
    if (file == null) return;
    try {
      await writeFileAtomic(
          file,
          jsonEncode({
            'version': 1,
            if (language != null) 'language': language,
            if (explainedIn != null) 'explainedIn': explainedIn!.name,
            'videos': {for (final MapEntry(:key, :value) in _readings.entries) key: value.toJson()},
            'channels': {
              for (final MapEntry(:key, value: (read, fit)) in _channels.entries) key: [read, fit]
            },
            'felt': _felt,
            'feltShift': _feltShift,
            'feltCount': _feltCount,
            'levelAsked': _levelAsked.toList(),
            'granted': _granted.toList(),
            'grantDay': _grantDay,
            'grantedOnDay': _grantedOnDay,
          }));
    } catch (e) {
      logError('Could not save the level videos', e);
    }
  }

  @visibleForTesting
  void keepForTest(String id, LevelReading reading) => _readings[id] = reading;
}

final _cueTime = RegExp(
    r'^\s*(?:(\d+):)?(\d{1,2}):(\d{2})[.,](\d{3})\s+-->\s+(?:(\d+):)?(\d{1,2}):(\d{2})[.,](\d{3})');

/// A cue's start and end in milliseconds from its WebVTT timing line.
(int, int)? cueTimes(String timing) {
  final m = _cueTime.firstMatch(timing);
  if (m == null) return null;
  int at(int from) =>
      ((int.tryParse(m[from] ?? '0') ?? 0) * 3600 +
              int.parse(m[from + 1]!) * 60 +
              int.parse(m[from + 2]!)) *
          1000 +
      int.parse(m[from + 3]!);
  return (at(1), at(5));
}

/// Whether a video read at [level] may stand in for [band]: the band
/// itself, or the one next to it, never one far too hard.
bool levelNear(VideoLevel band, VideoLevel? level) =>
    level != null &&
    (level.index - band.index).abs() <= 1 &&
    (level != VideoLevel.tooHard || band == VideoLevel.tooHard);

/// How well a video known to the share [reading] fits [band]: nearest its
/// middle first, less for subtitles that look broken; a little more for
/// a length the learner's [tier] suits, a channel whose videos fitted
/// before ([channelFit]) and words being learnt it brings back. Graded
/// listening ([band] null) is ordered by nearness to 96 % known whatever
/// its band.
double levelVideoScore(VideoLevel? band, LevelReading reading,
        {int? seconds, int tier = 1, double? channelFit, double shift = 0}) =>
    levelVideoScores(band, [(reading: reading, seconds: seconds, channelFit: channelFit)],
            tier: tier, shift: shift)
        .single;

/// [levelVideoScore] of each of [videos], in one call to the native core
/// (`score` in crates/lumtub-learning/src/level.rs). With [nearCost], a video
/// of another band than [band] comes after every one that fits exactly.
List<double> levelVideoScores(
    VideoLevel? band, List<({LevelReading reading, int? seconds, double? channelFit})> videos,
    {int tier = 1, double shift = 0, bool nearCost = false}) {
  final answer = _level({
    'ask': 'scores',
    'band': band?.index,
    'tier': tier,
    'shift': shift,
    'nearCost': nearCost,
    'candidates': [
      for (final v in videos)
        {'reading': v.reading._coreJson(), 'seconds': v.seconds, 'channelFit': v.channelFit}
    ],
  })?['scores'];
  return [
    for (var i = 0; i < videos.length; i++)
      answer is List && i < answer.length && answer[i] is num ? (answer[i] as num).toDouble() : -1,
  ];
}

typedef _Derived = ({
  double? heard,
  VideoLevel? level,
  SpeechPace pace,
  double trust,
  bool unreliable,
  bool doubtful,
});

/// What follows from each reading, worked out once by the native core.
final _derivedOf = Expando<_Derived>();

class _Pending {
  _Pending(this.original, this.since, Future<String?> answer) {
    future = answer.then((line) {
      this.line = line;
      done = true;
    }, onError: (Object _) {
      done = true;
    });
  }

  /// The line as listed, and when it was.
  final String original;
  final Duration since;
  late final Future<void> future;
  String? line;
  bool done = false;
}

/// Whether the language core is there to read subtitles and count words.
bool get levelVideosAvailable => NativeCore.instance != null;
