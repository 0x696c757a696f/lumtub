import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:isolate';

import 'package:crypto/crypto.dart';
import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;

import '../app_directories.dart';
import '../app_log.dart';
import '../app_updater.dart' show AppUpdater;
import '../l10n/l10n.dart' show currentLanguage;
import '../mapped_file.dart';
import '../native_core.dart';
import '../zip_archive.dart' show extractZip;
import 'chinese_dictionary.dart';
import 'device_id.dart';
import 'english_dictionary.dart';
import 'japanese_dictionary.dart';
import 'known_words.dart' show KnownWords, knownWordsOf;
import 'latin_language.dart';
import 'learner_model.dart';
import 'level_test.dart';
import 'lexicon.dart';
import 'license.dart';
import 'video_difficulty.dart';
import 'vocabulary.dart';
import 'wiktionary_dictionary.dart';
import 'word_levels.dart';
import 'word_voice.dart';

export 'word_levels.dart' show LevelScale;
export 'word_voice.dart' show VoiceService, VoiceException;

/// Where the dictionary packs are published: a release of the app's own
/// repository that holds data only, never an app version.
const learningPackRelease = 'https://github.com/0x696c757a696f/lumtub/releases/download/learning';

/// [downloaded]: on disk, read the first time subtitles in its language
/// show up, so dictionaries for languages not being watched take no memory.
enum PackState { missing, downloading, downloaded, loading, ready, failed }

/// The version of the statement a buyer agrees to before a bought code
/// is sent (the license server keeps it with the time): the pack is
/// supplied at once, which ends the 14-day right of withdrawal.
const learningConsentVersion = 'digital-content-v1';

/// How asking the license server for a bought code went.
enum ClaimResult { ok, notFound, busy, offline, revoked, devices }

/// How entering a code went. [offline]: it is a code, kept, and works
/// while the server is asked again at each start, for [Learning.grace].
enum LicenseResult { ok, invalid, revoked, devices, offline }

/// A device a code is active on, as the license server lists it.
/// What a referral code is worth: the code to share, and the orders it
/// brought, as the license server counts them.
class ReferralStatus {
  const ReferralStatus({
    required this.code,
    required this.share,
    required this.holdDays,
    required this.pending,
    required this.confirmed,
    required this.earned,
    required this.waiting,
  });

  factory ReferralStatus.fromJson(Map<Object?, Object?> json) {
    Map<String, double> money(Object? value) => {
          if (value is Map)
            for (final e in value.entries)
              if (e.value is num) '${e.key}': (e.value as num).toDouble(),
        };
    int count(Object? value, int otherwise) => value is int ? value : otherwise;
    final share = json['share'];
    return ReferralStatus(
      code: '${json['ref'] ?? ''}',
      share: share is num ? share.toDouble() : 0.3,
      holdDays: count(json['holdDays'], 14),
      pending: count(json['pending'], 0),
      confirmed: count(json['confirmed'], 0),
      earned: money(json['earned']),
      waiting: money(json['waiting']),
    );
  }

  /// Six letters and digits, the same for the code every time.
  final String code;

  /// The part of a referred order's price the referrer gets.
  final double share;

  /// Days an order waits before it counts, so a refund can come first.
  final int holdDays;

  /// Orders still waiting out [holdDays].
  final int pending;

  /// Orders that count.
  final int confirmed;

  /// Rewards by currency (ISO code) of the orders that count.
  final Map<String, double> earned;

  /// Rewards by currency of the orders still waiting.
  final Map<String, double> waiting;
}

/// How typing a friend's referral code went.
enum ReferralCheck { ok, unknown, offline }

class LicenseDevice {
  const LicenseDevice({required this.id, required this.label, required this.seen});
  final String id;
  final String label;
  final String seen;
}

/// What the license server said about a code on this device.
enum _Activation { ok, revoked, devices, offline }

/// A dictionary the learning pack downloads.
enum DictionaryPack {
  chinese('zh', 'zh-cedict.txt.gz'),
  english('en', 'en-ecdict.sqlite.gz'),
  japanese('ja', 'ja-jmdict.tsv.gz'),
  korean('ko', 'ko-wiktionary.sqlite.gz'),
  spanish('es', 'es-wiktionary.sqlite.gz'),
  french('fr', 'fr-wiktionary.sqlite.gz'),
  german('de', 'de-wiktionary.sqlite.gz'),
  italian('it', 'it-wiktionary.sqlite.gz'),
  russian('ru', 'ru-wiktionary.sqlite.gz'),
  portuguese('pt', 'pt-wiktionary.sqlite.gz');

  const DictionaryPack(this.language, this.file);
  final String language;
  final String file;

  /// Built from Wiktionary, read by [WiktionaryDictionary].
  bool get wiktionary => file.contains('-wiktionary.');

  /// A SQLite file the core looks words up in ([CoreLexicon]), kept
  /// unpacked on disk; the others are word lists read into memory.
  bool get sqlite => file.endsWith('.sqlite.gz');

  /// The name it is kept under.
  String get stored => sqlite ? file.substring(0, file.length - 3) : file;

  /// The Lindera dictionary the core cuts this language's lines into
  /// words with, downloaded beside the dictionary.
  String? get segmenter => switch (this) {
        japanese || korean || chinese => '$language-segmenter.zip',
        _ => null,
      };

  /// The word levels read beside the dictionary; English has its own in
  /// the dictionary.
  String? get levels => this == english ? null : '$language-levels.tsv.gz';
}

/// One pack's download and reading.
class _Pack {
  Object? dictionary;
  PackState state = PackState.missing;
  double? progress;
  String? error;
  Future<void>? loading;
}

/// The learning pack: the license, the Chinese dictionary and the
/// vocabulary book. Everything stays on this device; the only request is
/// the one download of the dictionary, from GitHub.
class Learning extends ChangeNotifier {
  Learning() {
    // A segmenter opened without a notification still changes the words.
    viewChanges.addListener(_words.clear);
  }

  AppDirectories? _directories;
  LearningLicense? _license;

  /// The server's signed word that [_license] is active here ([_receipt]),
  /// the day it last said so, when the code was entered without one (the
  /// server out of reach), and whether the server has since refused it
  /// here: revoked, or this device taken off a code on its most devices.
  String _receipt = '';
  DateTime? _receiptDay;
  DateTime? _entered;
  bool _blocked = false;
  String? _deviceId;

  /// How long a code works on a device the server could not be asked for.
  static const grace = Duration(days: 14);

  /// How often the server is asked again whether a code is still good.
  static const recheck = Duration(days: 30);

  /// A code entered while all its device slots were taken, kept until a
  /// device is removed; and the devices the server last listed.
  LearningLicense? pendingLicense;
  List<LicenseDevice> devices = const [];
  int maxDevices = 5;
  bool _showPinyin = true;

  /// Korean in letters above the words; off by default, as Hangul reads
  /// as it sounds.
  bool _showRomanization = false;

  /// The video pauses while the mouse is over a subtitle line, so a word
  /// can be read and tapped; it plays on when the mouse leaves.
  bool _hoverPause = true;
  bool get hoverPause => _hoverPause;

  /// Words in the subtitles drawn by what the learner knows of them:
  /// new words underlined, words being learnt in their own colour, known
  /// words plain. Off by default: before any word is known, every word
  /// would be underlined.
  bool _wordStates = false;
  bool get wordStates => _wordStates;

  /// 只显示难词: of each subtitle line only the words likely to be missed
  /// by ear are shown. Off by default.
  bool _hardWordsOnly = false;
  bool get hardWordsOnly => _hardWordsOnly;
  int? _englishLevel = EnglishLevel.cet4.index;

  /// The learner's level in each language but English, 1 the easiest
  /// ([LevelScale]); a language left out marks nothing.
  final _myLevels = <String, int>{};

  /// Each language's word levels, read beside its dictionary.
  final _wordLevels = <String, WordLevels>{};
  final _fetchingLevels = <DictionaryPack>{};
  bool _loaded = false;
  VocabularyBook? _book;

  final _packs = {for (final pack in DictionaryPack.values) pack: _Pack()};

  /// Changes what the video's subtitles show: the license, a dictionary
  /// being ready or gone, pinyin on or off. Download progress does not
  /// count.
  final viewChanges = ValueNotifier<int>(0);

  @override
  void notifyListeners() {
    _words.clear();
    _bases.clear();
    final key = Object.hashAll([
      _license,
      licensed,
      unlocked,
      _showPinyin,
      _showRomanization,
      _wordStates,
      _hardWordsOnly,
      _englishLevel,
      Object.hashAllUnordered([for (final e in _myLevels.entries) '${e.key}${e.value}']),
      for (final l in _wordLevels.values) l,
      for (final l in _ownLevels.values) l,
      for (final p in _packs.values) p.dictionary
    ]);
    if (key != _lastView) {
      _lastView = key;
      viewChanges.value++;
    }
    super.notifyListeners();
  }

  Object? _lastView;

  LearningLicense? get license => _license;

  /// Without the pack: the first [trialTotal] word cards free with
  /// everything on, then this many a day with the pack's features off.
  /// A count rather than days, so a trial never runs past an offer's end.
  static const trialPerDay = 3;
  static const trialTotal = 30;

  /// Free word cards with everything on for someone a friend referred.
  static const trialReferred = 100;

  /// The free word cards with everything on here.
  int get trialFree => _friendReferral.isEmpty ? trialTotal : trialReferred;

  /// The referral code of the friend who recommended the pack, once the
  /// server has said it is real; sent when a purchase is claimed.
  String get friendReferral => _friendReferral;
  String _friendReferral = '';
  String _trialDay = '';

  /// Word cards taken from [trialTotal] so far.
  int _trialTaken = 0;

  /// A word has been looked up here at least once: the getting-started
  /// steps tick it off.
  bool lookedUp = false;

  /// The getting-started strip was closed by hand.
  bool get guideClosed => _guideClosed;
  bool _guideClosed = false;
  Future<void> closeGuide() async {
    if (_guideClosed) return;
    _guideClosed = true;
    notifyListeners();
    await _save();
  }

  int _trialUsed = 0;

  /// Words already looked up today: opening one again costs nothing.
  final _trialWords = <String>{};
  static String get _today => DateTime.now().toIso8601String().substring(0, 10);

  /// The latest day the trial has seen, from this computer's clock or a
  /// server's: turning the clock back does not bring today's lookups back.
  String _trialSeen = '';
  String get _trialToday {
    final today = _today;
    return today.compareTo(_trialSeen) >= 0 ? today : _trialSeen;
  }

  /// Notes [day] (yyyy-mm-dd) as seen, when it is later than any before.
  bool _see(String day) {
    if (day.compareTo(_trialSeen) <= 0) return false;
    _trialSeen = day;
    return true;
  }

  /// Free word cards with everything on still left.
  int get trialTotalLeft => (trialFree - _trialTaken).clamp(0, trialFree);

  /// Without the pack, but still in the free trial.
  bool get inTrial => !licensed && trialTotalLeft > 0;

  /// The pack's features are on: bought, or in the free trial. Off, only
  /// [trialPerDay] word cards a day are left with the dictionaries already
  /// here, no new ones download, and saved words can still be seen and
  /// exported as CSV.
  bool get unlocked => licensed || trialTotalLeft > 0 || _lastTrialCard;

  /// The word card that took the last free trial lookup is open: it still
  /// has everything on, and the trial ends when it closes.
  bool _lastTrialCard = false;

  /// Called when a word card closes; true when it was the trial's last,
  /// so the learner can be told the trial is over.
  bool closeTrialCard() {
    if (!_lastTrialCard) return false;
    _lastTrialCard = false;
    notifyListeners();
    return true;
  }

  /// Word cards left today without the pack; unlimited with it.
  int get trialLeft => licensed
      ? trialPerDay
      : (_trialDay == _trialToday ? (trialPerDay - _trialUsed).clamp(0, trialPerDay) : trialPerDay);

  /// Counts one word card; false when the free ones are used up. A [word]
  /// already looked up today is free.
  Future<bool> takeLookup(String word) async {
    if (!lookedUp) {
      lookedUp = true;
      if (licensed) {
        await _save();
        notifyListeners();
      }
    }
    if (licensed) return true;
    _see(_today);
    final today = _trialToday;
    if (_trialDay != today) {
      _trialDay = today;
      _trialUsed = 0;
      _trialWords.clear();
    }
    if (_trialWords.contains(word)) return true;
    if (trialTotalLeft > 0) {
      _trialTaken++;
      _lastTrialCard = trialTotalLeft == 0;
    } else if (_trialUsed >= trialPerDay) {
      return false;
    } else {
      _trialUsed++;
    }
    _trialWords.add(word);
    await _save();
    notifyListeners();
    return true;
  }

  bool get licensed =>
      _license != null &&
      !_blocked &&
      (_receiptDay != null || (_entered != null && DateTime.now().difference(_entered!) < grace));

  /// A code is kept but does not unlock here: revoked, taken off this
  /// device, or never confirmed by the server within [grace].
  bool get licenseStopped => _license != null && !licensed;

  /// Why, for [licenseStopped]: 'revoked', 'refunded', 'devices' or
  /// 'offline'.
  String _stopReason = '';

  /// The last refusal was for a refunded order rather than a code shared
  /// publicly.
  bool lastRefunded = false;
  String get licenseStopReason => _blocked ? _stopReason : 'offline';
  bool get showPinyin => _showPinyin;
  bool get showRomanization => _showRomanization;

  /// Which meanings a word card shows where a dictionary has both.
  /// Until one is chosen: Chinese first with a Chinese interface,
  /// English otherwise.
  MeaningLanguage get meanings =>
      _meanings ??
      (currentLanguage.isChinese ? MeaningLanguage.chineseFirst : MeaningLanguage.english);
  MeaningLanguage? _meanings;

  /// Who reads words aloud on a word card.
  VoiceService get voiceService => _voiceService;
  VoiceService _voiceService = VoiceService.edge;

  /// The learner chose the voice; until then the default may change.
  bool _voicePicked = false;

  (Uri, String)? _speech;

  /// Lumtub's server and this device's id, for words read aloud there.
  Future<(Uri, String)?> speechServer() async {
    if (_speech != null || _directories == null) return _speech;
    final client = http.Client();
    try {
      final server = await _server(client);
      if (server == null) return null;
      return _speech = (server, await _device());
    } finally {
      client.close();
    }
  }

  /// Reads words aloud; null until the learning settings are read.
  WordVoice? get voice => _voice;
  WordVoice? _voice;

  /// The learner's English level as an index into [EnglishLevel.values];
  /// words above it stand out. Null marks nothing.
  int? get englishLevel => _englishLevel;

  /// The learner's level in [language]: for English an index into
  /// [EnglishLevel.values], otherwise 1 to [LevelScale.top]. Null when
  /// they have not said.
  int? levelIn(String language) => language == 'en' ? _englishLevel : _myLevels[language];

  Future<void> setLevel(String language, int? level) async {
    if (language == 'en') return setEnglishLevel(level);
    final scale = LevelScale.of(language);
    if (scale == null) return;
    if (level == null || level < 1 || level > scale.top) {
      _myLevels.remove(language);
    } else {
      _myLevels[language] = level;
    }
    notifyListeners();
    await _save();
  }

  /// Changes whenever a level or the levels read change.
  String get levelKey => '$_englishLevel|$_myLevels|${_wordLevels.keys.join(',')}|${[
        for (final e in _ownLevels.entries) '${e.key}${identityHashCode(e.value)}'
      ].join(',')}';

  /// Whether the word levels of [language] are there to mark words by.
  bool hasLevels(String language) => language == 'en'
      ? english != null
      : _wordLevels.containsKey(language) || _ownLevels.containsKey(language);

  /// Exam word lists the learner brought in ([importLevels]), by language:
  /// they come before the levels Lumtub estimates from word frequency.
  final _ownLevels = <String, WordLevels>{};

  /// How many words the learner's own list for [language] has; 0 without one.
  int ownLevels(String language) => _ownLevels[language]?.length ?? 0;

  File? _ownLevelsFileOf(String language) => _directories == null
      ? null
      : File(
          '${_directories!.data.path}${Platform.pathSeparator}learn${Platform.pathSeparator}$language${Platform.pathSeparator}levels-mine.tsv');

  /// Keeps [levels] (words and levels, 1 the easiest, on [LevelScale.of]
  /// [language]'s scale) as the learner's own list for [language],
  /// replacing one brought in before.
  Future<void> importLevels(String language, List<(String, int)> levels) async {
    final file = _ownLevelsFileOf(language);
    final scale = LevelScale.of(language);
    if (file == null || scale == null) return;
    final kept = {
      for (final (word, level) in levels)
        if (!word.contains(RegExp(r'[\t\r\n]')) && level >= 1 && level <= scale.top) word: level
    };
    if (kept.isEmpty) return;
    await file.parent.create(recursive: true);
    await writeFileAtomic(file, [for (final e in kept.entries) '${e.key}\t${e.value}'].join('\n'));
    _ownLevels[language] = WordLevels.fromMap(kept);
    notifyListeners();
  }

  /// Takes the learner's own list for [language] out; the estimate is back.
  Future<void> forgetOwnLevels(String language) async {
    if (_ownLevels.remove(language) == null) return;
    final file = _ownLevelsFileOf(language);
    if (file != null && await file.exists()) await file.delete();
    notifyListeners();
  }

  Future<void> _openOwnLevels() async {
    for (final pack in DictionaryPack.values) {
      final file = _ownLevelsFileOf(pack.language);
      if (file == null || LevelScale.of(pack.language) == null || !await file.exists()) continue;
      try {
        _ownLevels[pack.language] = await WordLevels.read(file, gzipped: false);
      } catch (e) {
        logWarn('Could not read the own word levels of ${pack.language}: $e');
      }
    }
    if (_ownLevels.isNotEmpty) notifyListeners();
  }

  /// [token]'s level on its language's scale (see [levelIn]): from the
  /// learner's own list first; null when no list has it.
  int? levelOfWord(WordToken token) {
    final language = languageOf(token);
    if (language == 'en') return english?.levelOf(token.key);
    if (_ownLevels[language] case final own?) {
      if (own.of(token.key) ?? own.of(token.text) case final level?) return level;
    }
    final levels = _wordLevels[language];
    if (levels == null) return null;
    final level = levels.of(token.key) ?? levels.of(token.text);
    if (level != null || language != 'zh') return level;
    return levels.ofParts(token.text);
  }

  /// Whether [token] is a word above the learner's level.
  bool isHard(WordToken token) {
    if (!unlocked) return false;
    final mine = levelIn(languageOf(token));
    if (mine == null) return false;
    final word = levelOfWord(token);
    return word != null && word > mine;
  }

  /// The chance the learner knows [token] when reading it, or hearing it
  /// ([skill]): from what they marked or imported, the review schedule's
  /// recall, or the word's level against theirs, moved by their own signs
  /// (lookups, 认识 / 不认识, test answers). Never shown as a number.
  double chanceKnown(WordToken token, KnownWords known,
          {Skill skill = Skill.read, DateTime? now}) =>
      chancesKnown([token], known, skill: skill, now: now).single;

  /// [chanceKnown] of each of [tokens], worked out by the native core in
  /// one call (crates/lumtub-learning/src/word_chance.rs): a line, a video or
  /// a list at once, never a call a word. Without the core a word counts
  /// as known only when marked.
  List<double> chancesKnown(List<WordToken> tokens, KnownWords known,
      {Skill skill = Skill.read, DateTime? now}) {
    final words = [
      for (final t in tokens)
        if (t.isWord) t
    ];
    final model = _book == null ? null : learnerModelOf(_book!);
    final facts = [
      for (final t in words)
        [
          known.markedKnown(t),
          known.reviewOf(t)?.toCore(),
          levelIn(languageOf(t)),
          levelOfWord(t),
          model?.shift(KnownWords.tokenKey(t), skill) ?? 0,
        ],
    ];
    final answer = words.isEmpty
        ? null
        : NativeCore.instance?.wordChances({
            'now': (now ?? DateTime.now()).millisecondsSinceEpoch,
            'listen': skill == Skill.listen,
            'words': facts,
          });
    final chances = answer?['chances'];
    var at = 0;
    return [
      for (final t in tokens)
        if (!t.isWord)
          1.0
        else if (chances is List && at < chances.length && chances[at] is num)
          (chances[at++] as num).toDouble()
        else
          facts[at++][0] == true ? 1.0 : 0.0,
    ];
  }

  /// Whether [token] is likely known when read, though the learner may
  /// never have marked it.
  bool belowLevel(WordToken token) => belowLevelAll([token]).single;

  /// [belowLevel] of each of [tokens], their chances asked in one call.
  List<bool> belowLevelAll(List<WordToken> tokens) {
    final book = _book;
    if (book == null) {
      return [
        for (final t in tokens)
          switch ((levelIn(languageOf(t)), levelOfWord(t))) {
            (final mine?, final word?) => word <= mine,
            _ => false,
          },
      ];
    }
    return [for (final p in chancesKnown(tokens, knownWordsOf(book))) p >= knownChance];
  }

  PackState stateOf(DictionaryPack pack) => _packs[pack]!.state;

  /// [dictionary] as [pack]'s, ready, without a file: for tests.
  @visibleForTesting
  void debugUseDictionary(DictionaryPack pack, Object dictionary) {
    _packs[pack]!
      ..dictionary = dictionary
      ..state = PackState.ready;
    _words.clear();
    notifyListeners();
  }

  double? progressOf(DictionaryPack pack) => _packs[pack]!.progress;
  String? errorOf(DictionaryPack pack) => _packs[pack]!.error;
  ChineseDictionary? get chinese =>
      _packs[DictionaryPack.chinese]!.dictionary as ChineseDictionary?;
  EnglishDictionary? get english =>
      _packs[DictionaryPack.english]!.dictionary as EnglishDictionary?;
  JapaneseDictionary? get japanese =>
      _packs[DictionaryPack.japanese]!.dictionary as JapaneseDictionary?;

  /// Whether a dictionary is on disk, read or not: lines in its language
  /// are looked at, which reads it the first time.
  bool get anyDictionary => _packs.values.any(
      (p) => const {PackState.downloaded, PackState.loading, PackState.ready}.contains(p.state));

  /// The Wiktionary dictionary for [language], when it is ready.
  WiktionaryDictionary? wiktionary(String language) {
    for (final pack in DictionaryPack.values) {
      if (pack.wiktionary && pack.language == language) {
        return _packs[pack]!.dictionary as WiktionaryDictionary?;
      }
    }
    return null;
  }

  final _latin = LatinLanguageGuess();

  /// The words [token] is a form of, in lower case and without the word
  /// itself: `ran` gives `run`, `hablo` gives `hablar`. Empty while its
  /// dictionary is not ready, and for languages whose words do not change
  /// form (Chinese) or whose cutter already gives the dictionary form
  /// (Japanese). Kept per word, so asking for every word of every line
  /// drawn costs one look-up each.
  List<String> basesOf(WordToken token) {
    if (!token.isWord) return const [];
    final language = languageOf(token);
    final word = token.key.toLowerCase();
    final key = '$language:$word';
    final kept = _bases[key];
    if (kept != null) return kept;
    final found = switch (language) {
      'en' => english?.lookup(word).map((e) => e.word),
      'zh' || 'ja' => const <String>[],
      _ => wiktionary(language)?.lookup(word).where((e) => e.form).map((e) => e.word),
    };
    // Not kept while the dictionary is not there: asked again once it is.
    if (found == null) return const [];
    final bases = {
      for (final base in found)
        if (base.toLowerCase() != word) base.toLowerCase()
    }.toList(growable: false);
    if (_bases.length >= _basesKept) _bases.remove(_bases.keys.first);
    _bases[key] = bases;
    return bases;
  }

  final _bases = <String, List<String>>{};
  static const _basesKept = 8192;

  /// [text] as words a tap looks up, when a dictionary for its language
  /// is ready; readings above them only while [unlocked].
  List<WordToken>? wordsOf(String text) {
    var cut = _words.remove(text);
    if (cut == null) {
      final words = _wordsOf(text);
      // A line not cut yet (its dictionary still loading) is asked again.
      if (words == null) return null;
      if (_words.length >= _wordsKept) _words.remove(_words.keys.first);
      cut = (words: words, plain: null);
    }
    if (unlocked) {
      _words[text] = cut;
      return cut.words;
    }
    // Without readings, made once per line too.
    final plain = cut.plain ??
        [
          for (final w in cut.words)
            w.reading == null
                ? w
                : WordToken(w.text, null, isWord: w.isWord, lookup: w.lookup, language: w.language)
        ];
    _words[text] = (words: cut.words, plain: plain);
    return plain;
  }

  /// Lines already cut, newest last. The video's line and every row of the
  /// subtitle list are built again whenever the playing line changes, and
  /// cutting a line (the core's segmenter, then a dictionary look-up per
  /// word) is too slow to repeat on the window's thread for each of them.
  /// Emptied whenever anything that changes the words does.
  final _words = <String, ({List<WordToken> words, List<WordToken>? plain})>{};
  static const _wordsKept = 512;

  List<WordToken>? _wordsOf(String text) {
    if (JapaneseDictionary.looksJapanese(text) && _onDisk('ja')) {
      final ja = japanese;
      return ja == null ? null : _cut('ja', text) ?? ja.segment(text);
    }
    if (ChineseDictionary.looksChinese(text) && _onDisk('zh')) {
      final zh = chinese;
      return zh == null ? null : _cut('zh', text) ?? zh.segment(text);
    }
    if (WiktionaryDictionary.looksKorean(text)) {
      final words = _onDisk('ko') ? _wiktionaryWords('ko', text) : null;
      if (words == null || _showRomanization) return words;
      return [
        for (final w in words)
          w.reading == null
              ? w
              : WordToken(w.text, null, isWord: w.isWord, lookup: w.lookup, language: w.language)
      ];
    }
    if (WiktionaryDictionary.looksCyrillic(text)) {
      return _onDisk('ru') ? _wiktionaryWords('ru', text) : null;
    }
    if (!EnglishDictionary.looksLatin(text)) return null;
    final latin = [
      for (final code in const ['en', 'es', 'fr', 'de', 'it', 'pt'])
        if (_packs[DictionaryPack.values.firstWhere((p) => p.language == code)]!.state
            case PackState.downloaded || PackState.loading || PackState.ready)
          code
    ];
    final language = _latin.guess(text, latin);
    // Read on first use; until then the line stays plain.
    if (language == null || !_onDisk(language)) return null;
    if (language == 'en') return english?.segment(text);
    return _wiktionaryWords(language, text);
  }

  List<WordToken>? _wiktionaryWords(String language, String text) {
    final dictionary = wiktionary(language);
    if (dictionary == null) return null;
    final words = _cut(language, text) ?? dictionary.segment(text);
    if (language != 'de') return words;
    // German nouns keep their capital, so only a sentence's first word is
    // looked up in lower case first: Ich is ich, not das Ich.
    var start = true;
    final out = <WordToken>[];
    for (final w in words) {
      if (!w.isWord) {
        if (RegExp(r'[.!?…:"„“»«-]').hasMatch(w.text)) start = true;
        out.add(w);
        continue;
      }
      final capital = w.key == w.text && w.text != w.text.toLowerCase();
      out.add(start && capital
          ? WordToken(w.text, w.reading,
              isWord: true, lookup: w.text.toLowerCase(), language: w.language)
          : w);
      start = false;
    }
    return out;
  }

  /// [text] cut into words by the core: elision and joined pronouns
  /// handled, Japanese, Korean and Chinese by their segmenter. Null when
  /// the core cannot, and the dictionary's own cutting is used.
  List<WordToken>? _cut(String language, String text) {
    if (const {'ja', 'ko', 'zh'}.contains(language) && !CoreWords.isOpen(language)) return null;
    final words = CoreWords.cut(language, text);
    if (words == null) return null;
    final tokens = <WordToken>[];
    var at = 0;
    for (final w in words) {
      if (w.start < at || w.end > text.length || w.keys.isEmpty) continue;
      if (w.start > at) {
        tokens.add(WordToken(text.substring(at, w.start), null, isWord: false, language: language));
      }
      final surface = text.substring(w.start, w.end);
      final reading = switch (language) {
        'ja' => w.reading,
        'ko' => WiktionaryDictionary.romanizeKorean(surface),
        'zh' => chinese?.readingWithChars(surface),
        _ => null,
      };
      tokens.add(WordToken(surface, reading,
          isWord: true, lookup: _bestKey(language, w.keys), language: language));
      at = w.end;
    }
    if (at < text.length) {
      tokens.add(WordToken(text.substring(at), null, isWord: false, language: language));
    }
    return tokens;
  }

  /// The first of [keys] the dictionary knows; the core puts the ones its
  /// own dictionaries know first already.
  String _bestKey(String language, List<String> keys) {
    final ja = japanese;
    if (language == 'ja' && ja != null) {
      for (final key in keys) {
        if (ja.lookUpInflected(key).isNotEmpty) return key;
      }
    }
    return keys.first;
  }

  /// The language of the dictionary [token] is looked up in.
  /// The dictionary [text] (a few subtitle lines) would need, by its
  /// script and, for Latin letters, the words in it.
  DictionaryPack? packFor(String text) {
    final String? language;
    if (JapaneseDictionary.looksJapanese(text)) {
      language = 'ja';
    } else if (ChineseDictionary.looksChinese(text)) {
      language = 'zh';
    } else if (WiktionaryDictionary.looksKorean(text)) {
      language = 'ko';
    } else if (WiktionaryDictionary.looksCyrillic(text)) {
      language = 'ru';
    } else if (EnglishDictionary.looksLatin(text)) {
      language = _latin.guess(text, const ['en', 'es', 'fr', 'de', 'it', 'pt']);
    } else {
      language = null;
    }
    return DictionaryPack.values.where((p) => p.language == language).firstOrNull;
  }

  static String languageOf(WordToken token) =>
      token.language ?? (ChineseDictionary.isHan(token.text) ? 'zh' : 'en');
  VocabularyBook? get book => _book;

  File? get _settingsFile => _directories == null
      ? null
      : File('${_directories!.config.path}${Platform.pathSeparator}learning.json');
  Directory? _folderOf(DictionaryPack pack) => _directories == null
      ? null
      : Directory(
          '${_directories!.data.path}${Platform.pathSeparator}learn${Platform.pathSeparator}${pack.language}');
  File? _fileOf(DictionaryPack pack) {
    final folder = _folderOf(pack);
    return folder == null ? null : File('${folder.path}${Platform.pathSeparator}${pack.stored}');
  }

  /// The SHA-256 sum of the download [pack]'s file came from, to tell
  /// when a newer one is published.
  File? _sumOf(DictionaryPack pack) {
    final file = _fileOf(pack);
    return file == null ? null : File('${file.path}.sha256');
  }

  /// Reads the saved license and settings; with a license, the
  /// dictionary is read in the background when it is there.
  Future<void> start(AppDirectories directories) async {
    if (_loaded) return;
    _loaded = true;
    _directories = directories;
    // Learners outside China know CEFR levels, not Chinese exam lists.
    EnglishEntry.preferCefr = !currentLanguage.isChinese;
    _voice = WordVoice(Directory('${directories.cache.path}${Platform.pathSeparator}word-sounds'));
    unawaited(_voice!.tidy());
    _book =
        VocabularyBook(File('${directories.data.path}${Platform.pathSeparator}vocabulary.json'));
    knownWordsOf(_book!).basesOf = basesOf;
    unawaited(videoDifficulty
        .open(File('${directories.data.path}${Platform.pathSeparator}video-difficulty.json')));
    // Small files, and only where the learner brought a list in.
    await _openOwnLevels();
    try {
      final file = _settingsFile!;
      if (await file.exists()) {
        final json = jsonDecode(await file.readAsString());
        if (json is Map) {
          _applyShared(json);
          if (json['settingsChanged'] case final int changed) _settingsChanged = changed;
          final code = json['license'];
          if (code is String && code.isNotEmpty) {
            _license = await Isolate.run(() => LearningLicense.parse(code));
          }
          _receipt = '${json['activation'] ?? ''}';
          _entered = DateTime.tryParse('${json['entered'] ?? ''}');
          _blocked = json['blocked'] == true;
          _stopReason = '${json['stopped'] ?? ''}';
          lookedUp = json['lookedUp'] == true;
          _guideClosed = json['guideClosed'] == true;
          final friend = json['friendReferral'];
          if (friend is String && isReferralCode(friend)) _friendReferral = friend;
          final share = json['shareCodes'];
          if (share is List) _shareCodes.addAll(share.whereType<String>());
          final trial = json['trial'];
          if (trial is Map) {
            _trialDay = '${trial['day'] ?? ''}';
            _trialTaken = trial['taken'] is int ? trial['taken'] as int : 0;
            _trialSeen = '${trial['seen'] ?? trial['day'] ?? ''}';
            _trialUsed = trial['used'] is int ? trial['used'] as int : 0;
            final words = trial['words'];
            if (words is List) _trialWords.addAll(words.whereType<String>());
          }
        }
      }
    } catch (e) {
      logWarn('Could not read the learning settings: $e');
    }
    _sharedSaved = jsonEncode(_shared());
    // Read when a line in its language first needs it: reading a
    // dictionary at start held up the window's first frames.
    for (final pack in DictionaryPack.values) {
      if (await _fileOf(pack)!.exists()) _packs[pack]!.state = PackState.downloaded;
    }
    if (_license != null) {
      final license = _license!;
      final device = await _device();
      final receipt = _receipt;
      _receiptDay = await Isolate.run(() =>
          ActivationReceipt.verify(receipt, codeId: license.id, device: device, kept: true)?.day);
      // A code kept before devices were counted gets the same grace as
      // one entered offline.
      if (_receiptDay == null && _entered == null) {
        _entered = DateTime.now();
        await _save();
      }
      // Asked again now and then, and at once when never confirmed here.
      if (_receiptDay == null || DateTime.now().difference(_receiptDay!) > recheck) {
        unawaited(_checkIn());
      }
    }
    notifyListeners();
    // Everyone can try the pack, so dictionaries on disk stay current.
    unawaited(_book!.load());
    unawaited(_openLearner(_book!));
    unawaited(_updateAll());
  }

  /// Reads the learner model, and redraws what its chances colour.
  Future<void> _openLearner(VocabularyBook book) async {
    final learner = learnerModelOf(book);
    await learner.load();
    if (learner.events.isNotEmpty) notifyListeners();
  }

  bool _updating = false;

  /// Downloads again, in the background, each dictionary on disk whose
  /// published file has changed since (one at a time, a little after
  /// start). The one in use stays until the new one is in place.
  Future<void> _updateAll() async {
    if (_updating) return;
    _updating = true;
    try {
      await Future<void>.delayed(const Duration(seconds: 20));
      final client = http.Client();
      final SignedSums sums;
      try {
        sums = await _signedSums(client);
      } finally {
        client.close();
      }
      if (_serverDay case final day? when !licensed && _see(day)) {
        await _save();
        notifyListeners();
      }
      for (final pack in DictionaryPack.values) {
        final file = _fileOf(pack);
        final sum = _sumOf(pack);
        if (file == null || sum == null || !await file.exists()) continue;
        final expected = sums.of(pack.file);
        if (expected == null) continue;
        final have = await sum.exists() ? (await sum.readAsString()).trim() : '';
        if (have == expected) continue;
        if (_packs[pack]!.state == PackState.downloading || !unlocked) continue;
        // Dictionaries run to tens of MB: on mobile data the update waits
        // for Wi-Fi.
        if (await AppUpdater.metered()) break;
        logInfo('A newer ${pack.name} dictionary is out; updating it');
        await download(pack, quiet: true);
      }
    } catch (e) {
      logWarn('Could not check for dictionary updates: $e');
    } finally {
      _updating = false;
    }
  }

  /// Today as the server's clock has it, in local time, when it said.
  static String? _serverDay;
  static String? _dayOf(String? date) {
    if (date == null) return null;
    try {
      return HttpDate.parse(date).toLocal().toIso8601String().substring(0, 10);
    } catch (_) {
      return null;
    }
  }

  static ({DateTime at, Future<SignedSums> sums})? _lastSums;

  /// The published SHA256SUMS, checked against its signature. Kept for a few
  /// minutes, as one dictionary's download asks for it several times.
  static Future<SignedSums> _signedSums(http.Client client) {
    final last = _lastSums;
    if (last != null && DateTime.now().difference(last.at) < const Duration(minutes: 5)) {
      return last.sums;
    }
    final sums = _fetchSignedSums(client);
    final kept = (at: DateTime.now(), sums: sums);
    _lastSums = kept;
    unawaited(sums.then((_) {}, onError: (Object _) {
      if (identical(_lastSums, kept)) _lastSums = null;
    }));
    return sums;
  }

  static Future<SignedSums> _fetchSignedSums(http.Client client) async {
    final sums = await client
        .get(Uri.parse('$learningPackRelease/SHA256SUMS'))
        .timeout(const Duration(seconds: 30));
    if (sums.statusCode != 200) throw HttpException('SHA256SUMS HTTP ${sums.statusCode}');
    _serverDay = _dayOf(sums.headers['date']);
    final signature = await client
        .get(Uri.parse('$learningPackRelease/${SignedSums.signatureName}'))
        .timeout(const Duration(seconds: 30));
    if (signature.statusCode != 200) {
      throw HttpException('${SignedSums.signatureName} HTTP ${signature.statusCode}');
    }
    final bytes = sums.bodyBytes;
    final text = signature.body;
    // Off the UI thread, as each check of a license or receipt.
    final signed = await Isolate.run(() => SignedSums.verify(bytes, text));
    if (signed == null) throw const FormatException('The dictionary list is not signed by Lumtub');
    return signed;
  }

  /// Checks [code], activates it on this device and keeps it when it is a
  /// license.
  Future<LicenseResult> enterLicense(String code) async {
    final license = await Isolate.run(() => LearningLicense.parse(code));
    if (license == null) return LicenseResult.invalid;
    final (answer, receipt) = await _activate(license);
    switch (answer) {
      case _Activation.revoked:
        return LicenseResult.revoked;
      case _Activation.devices:
        pendingLicense = license;
        notifyListeners();
        return LicenseResult.devices;
      case _Activation.ok:
      case _Activation.offline:
        break;
    }
    final wasLicensed = licensed;
    pendingLicense = null;
    _license = license;
    _blocked = false;
    _stopReason = '';
    _receipt = receipt ?? '';
    _receiptDay = receipt == null ? null : DateTime.now();
    _entered = receipt == null ? DateTime.now() : null;
    await _save();
    notifyListeners();
    if (!wasLicensed) {
      unawaited(_book?.load());
      unawaited(_updateAll());
    }
    return answer == _Activation.ok ? LicenseResult.ok : LicenseResult.offline;
  }

  Future<String> _device() async => _deviceId ??= await learningDeviceId(_directories!.data);

  /// The license server's address, published on the `learning` release so
  /// it can move without an app update.
  static Future<Uri?> _server(http.Client client) async {
    final where = await client
        .get(Uri.parse('$learningPackRelease/license-server.txt'))
        .timeout(const Duration(seconds: 20));
    final server = where.statusCode == 200 ? Uri.tryParse(where.body.trim()) : null;
    return server == null || server.scheme != 'https' ? null : server;
  }

  void _takeDevices(Object? answer) {
    if (answer is! Map) return;
    final list = answer['devices'];
    if (list is List) {
      devices = [
        for (final d in list)
          if (d is Map)
            LicenseDevice(
                id: '${d['id']}', label: '${d['label'] ?? ''}', seen: '${d['seen'] ?? ''}'),
      ];
    }
    if (answer['max'] is int) maxDevices = answer['max'] as int;
  }

  /// Asks the server to count this device for [license]; the receipt
  /// when it does.
  Future<(_Activation, String?)> _activate(LearningLicense license) async {
    final client = http.Client();
    try {
      final server = await _server(client);
      if (server == null) return (_Activation.offline, null);
      final response = await client
          .post(server.resolve('/activate'),
              headers: {'content-type': 'application/json'},
              body: jsonEncode({
                'code': license.code,
                'device': await _device(),
                'label': learningDeviceLabel()
              }))
          .timeout(const Duration(seconds: 20));
      final answer = jsonDecode(response.body);
      _takeDevices(answer);
      if (response.statusCode == 403 && answer is Map && answer['error'] == 'revoked') {
        lastRefunded = answer['reason'] == 'refunded';
        return (_Activation.revoked, null);
      }
      if (response.statusCode == 409) return (_Activation.devices, null);
      // receipt2 is Ed448; `receipt` (Ed25519) is for older versions.
      final receipt = answer is Map ? answer['receipt2'] : null;
      if (response.statusCode != 200 || receipt is! String) return (_Activation.offline, null);
      final device = await _device();
      final id = license.id;
      final valid = await Isolate.run(
          () => ActivationReceipt.verify(receipt, codeId: id, device: device) != null);
      return valid ? (_Activation.ok, receipt) : (_Activation.offline, null);
    } catch (e) {
      logWarn('Could not ask the license server about this device: $e');
      return (_Activation.offline, null);
    } finally {
      client.close();
    }
  }

  /// Asks the server again whether the kept code is still good here. Out
  /// of reach changes nothing; revoked, or this device taken off a full
  /// code, stops it here.
  Future<void> _checkIn() async {
    final license = _license;
    if (license == null) return;
    final (answer, receipt) = await _activate(license);
    if (_license != license) return;
    final was = licensed;
    switch (answer) {
      case _Activation.ok:
        _receipt = receipt!;
        _receiptDay = DateTime.now();
        _entered = null;
        _blocked = false;
      case _Activation.revoked:
        _blocked = true;
        _stopReason = lastRefunded ? 'refunded' : 'revoked';
        logWarn('The learning pack code was revoked');
      case _Activation.devices:
        _blocked = true;
        _stopReason = 'devices';
        pendingLicense = license;
        logWarn('This device is no longer among the learning pack code\'s devices');
      case _Activation.offline:
        return;
    }
    await _save();
    notifyListeners();
    if (!was && licensed) {
      unawaited(_book?.load());
      unawaited(_updateAll());
    }
  }

  /// The devices [license] (or the kept code) is active on, fresh from
  /// the server; null when it is out of reach.
  Future<List<LicenseDevice>?> loadDevices({LearningLicense? license}) async {
    final code = license ?? pendingLicense ?? _license;
    if (code == null) return null;
    if (code == _license && pendingLicense == null) {
      await _checkIn();
      return devices;
    }
    final (answer, _) = await _activate(code);
    if (answer == _Activation.offline) return null;
    if (answer == _Activation.ok) await enterLicense(code.code);
    return devices;
  }

  /// Takes [device] off the code's list, freeing its slot.
  Future<bool> removeDevice(String device, {LearningLicense? license}) async {
    final code = license ?? pendingLicense ?? _license;
    if (code == null) return false;
    final client = http.Client();
    try {
      final server = await _server(client);
      if (server == null) return false;
      final response = await client
          .post(server.resolve('/deactivate'),
              headers: {'content-type': 'application/json'},
              body: jsonEncode({'code': code.code, 'device': device}))
          .timeout(const Duration(seconds: 20));
      if (response.statusCode != 200) return false;
      _takeDevices(jsonDecode(response.body));
      notifyListeners();
      return true;
    } catch (e) {
      logWarn('Could not remove a device from the learning pack code: $e');
      return false;
    } finally {
      client.close();
    }
  }

  /// This device's id as the server counts it, to mark it in the list.
  Future<String?> thisDevice() async => _directories == null ? null : _device();

  /// When the server recorded the buyer's consent for the last code it
  /// sent, for the confirmation shown after unlocking.
  DateTime? lastConsent;

  /// Asks the license server for the code of a purchase: the order
  /// number, and for Ko-fi also the email paid with. The buyer has agreed
  /// to [learningConsentVersion].
  /// The server's address is published on the `learning` release, so it
  /// can move without an app update.
  Future<ClaimResult> claimLicense(
      {required PurchaseSource source,
      required String order,
      String email = '',
      String? referral}) async {
    referral = normalReferral(referral ?? _friendReferral);
    if (!isReferralCode(referral)) referral = '';
    final client = http.Client();
    try {
      final server = await _server(client);
      if (server == null) return ClaimResult.offline;
      final response = await client
          .post(
            server.resolve('/claim'),
            headers: {'content-type': 'application/json'},
            body: jsonEncode({
              'source': source.name,
              'order': order.trim(),
              if (source.needsEmail) 'email': email.trim(),
              'consent': learningConsentVersion,
              if (referral.isNotEmpty) ...{'ref': referral, 'device': await _device()},
            }),
          )
          .timeout(const Duration(seconds: 30));
      if (response.statusCode == 429) return ClaimResult.busy;
      if (response.statusCode == 403) {
        lastRefunded = response.body.contains('refunded');
        return ClaimResult.revoked;
      }
      final answer = response.statusCode == 200 ? jsonDecode(response.body) : null;
      final code = answer is Map ? answer['code'] : null;
      lastConsent = answer is Map ? DateTime.tryParse('${answer['consented']}')?.toLocal() : null;
      final referralAnswer = answer is Map ? answer['referral'] : null;
      lastReferral = referralAnswer is String ? referralAnswer : '';
      final extra = answer is Map ? answer['extra'] : null;
      if (extra is List) {
        for (final c in extra.whereType<String>()) {
          if (!_shareCodes.contains(c)) _shareCodes.add(c);
        }
      }
      if (code is! String) {
        return response.statusCode >= 500 ? ClaimResult.offline : ClaimResult.notFound;
      }
      return switch (await enterLicense(code)) {
        LicenseResult.ok || LicenseResult.offline => ClaimResult.ok,
        LicenseResult.revoked => ClaimResult.revoked,
        LicenseResult.devices => ClaimResult.devices,
        LicenseResult.invalid => ClaimResult.notFound,
      };
    } catch (e) {
      logWarn('Could not ask the license server: $e');
      return ClaimResult.offline;
    } finally {
      client.close();
    }
  }

  /// The other codes of a two-person pack bought here, for the buyer to
  /// pass on: each is its own license, with its own devices.
  List<String> get shareCodes => List.unmodifiable(_shareCodes);
  final _shareCodes = <String>[];

  /// How the last claim's referral code went, as the server put it: 'ok',
  /// 'held', 'self', 'already', 'late', 'unknown', or '' when none was
  /// sent.
  String lastReferral = '';

  /// Checks a friend's referral code with the server and keeps it: the
  /// trial grows to [trialReferred] lookups, and a purchase claimed here
  /// later goes on the friend's list.
  Future<ReferralCheck> useReferral(String text) async {
    final code = normalReferral(text);
    if (!isReferralCode(code)) return ReferralCheck.unknown;
    final answer = await _ask('/referral/check', {'ref': code});
    if (answer == null) return ReferralCheck.offline;
    if (answer['ok'] != true) return ReferralCheck.unknown;
    _friendReferral = code;
    _lastTrialCard = false;
    await _save();
    notifyListeners();
    return ReferralCheck.ok;
  }

  /// This code's referral code and what it brought; null offline or
  /// without a code.
  Future<ReferralStatus?> referralStatus() async {
    final code = _license;
    if (code == null) return null;
    final answer = await _ask('/referral', {'code': code.code});
    return answer == null || answer['ref'] is! String ? null : ReferralStatus.fromJson(answer);
  }

  /// POSTs [body] to the license server; its JSON answer, or null when
  /// it could not be reached or answered an error.
  Future<Map<Object?, Object?>?> _ask(String path, Map<String, Object?> body) async {
    final client = http.Client();
    try {
      final server = await _server(client);
      if (server == null) return null;
      final response = await client
          .post(server.resolve(path),
              headers: {'content-type': 'application/json'}, body: jsonEncode(body))
          .timeout(const Duration(seconds: 20));
      if (response.statusCode != 200) return null;
      final answer = jsonDecode(response.body);
      return answer is Map ? answer : null;
    } catch (e) {
      logWarn('Could not ask the license server ($path): $e');
      return null;
    } finally {
      client.close();
    }
  }

  /// Forgets the code here, and frees this device's slot when the server
  /// can be reached.
  Future<void> removeLicense() async {
    final license = _license;
    if (license != null && _directories != null) {
      await removeDevice(await _device(), license: license);
    }
    _license = null;
    pendingLicense = null;
    _receipt = '';
    _receiptDay = null;
    _entered = null;
    _blocked = false;
    _stopReason = '';
    await _save();
    notifyListeners();
  }

  Future<void> setShowPinyin(bool on) async {
    _showPinyin = on;
    notifyListeners();
    await _save();
  }

  Future<void> setVoiceService(VoiceService service) async {
    _voiceService = service;
    _voicePicked = true;
    notifyListeners();
    await _save();
  }

  Future<void> setMeanings(MeaningLanguage meanings) async {
    _meanings = meanings;
    notifyListeners();
    await _save();
  }

  Future<void> setHoverPause(bool on) async {
    _hoverPause = on;
    notifyListeners();
    await _save();
  }

  Future<void> setWordStates(bool on) async {
    _wordStates = on;
    notifyListeners();
    await _save();
  }

  Future<void> setHardWordsOnly(bool on) async {
    _hardWordsOnly = on;
    notifyListeners();
    await _save();
  }

  Future<void> setShowRomanization(bool on) async {
    _showRomanization = on;
    notifyListeners();
    await _save();
  }

  Future<void> setEnglishLevel(int? level) async {
    _englishLevel = level;
    notifyListeners();
    await _save();
  }

  /// The choices every device of the learner shares, read from [json]:
  /// this device's file, or another device's through a sync.
  void _applyShared(Map<Object?, Object?> json) {
    _showPinyin = json['pinyin'] != false;
    _showRomanization = json['romanization'] == true;
    _hoverPause = json['hoverPause'] != false;
    _wordStates = json['wordStates'] == true;
    _hardWordsOnly = json['hardWordsOnly'] == true;
    _meanings = MeaningLanguage.values.where((m) => m.name == json['meanings']).firstOrNull;
    _voicePicked = json['voicePicked'] == true;
    // Lumtub's server is now only what Edge's voices fall back on.
    if (_voicePicked) {
      _voiceService = VoiceService.values.firstWhere(
          (v) => v.name == json['voice'] && v != VoiceService.lumtub,
          orElse: () => VoiceService.edge);
    }
    final level = json['englishLevel'];
    _englishLevel = level is int && level >= 0 && level < EnglishLevel.beyond.index ? level : null;
    final levels = json['levels'];
    _myLevels.clear();
    if (levels is Map) {
      for (final MapEntry(:key, :value) in levels.entries) {
        final top = LevelScale.of('$key')?.top;
        if (top != null && value is int && value >= 1 && value <= top) {
          _myLevels['$key'] = value;
        }
      }
    }
  }

  Map<String, Object?> _shared() => {
        'pinyin': _showPinyin,
        'romanization': _showRomanization,
        'hoverPause': _hoverPause,
        'wordStates': _wordStates,
        'hardWordsOnly': _hardWordsOnly,
        'meanings': _meanings?.name ?? '',
        'voice': _voiceService.name,
        'voicePicked': _voicePicked,
        'englishLevel': _englishLevel ?? -1,
        'levels': _myLevels,
        'license': _license?.code ?? '',
      };

  /// When a shared choice last changed (milliseconds since 1970); the
  /// later device's choices win in a sync.
  int _settingsChanged = 0;
  String? _sharedSaved;

  /// Goes up when a shared choice changes, so a sync can tell.
  int get settingsRevision => _settingsChanged;

  /// The learning choices shared between the learner's devices, and the
  /// license code, which activates on a device that has none. The
  /// activation itself and the trial stay on each device.
  Map<String, Object?> syncedSettings() => {..._shared(), 'changed': _settingsChanged};

  /// Takes [doc], the shared choices merged with another device's.
  Future<void> absorbSettings(Object? doc) async {
    if (doc is! Map) return;
    final changed = doc['changed'];
    if (changed is! int || changed <= _settingsChanged) return;
    _applyShared(doc);
    _settingsChanged = changed;
    _sharedSaved = jsonEncode(_shared());
    notifyListeners();
    await _save();
    final code = doc['license'];
    if (_license == null && code is String && code.isNotEmpty) {
      final result = await enterLicense(code);
      logInfo('A license from another device: ${result.name}');
    }
  }

  Future<void> _save() async {
    final file = _settingsFile;
    if (file == null) return;
    final shared = jsonEncode(_shared());
    if (_sharedSaved != null && shared != _sharedSaved) {
      _settingsChanged = DateTime.now().millisecondsSinceEpoch;
    }
    _sharedSaved = shared;
    try {
      await writeFileAtomic(
          file,
          jsonEncode({
            'license': _license?.code ?? '',
            'activation': _receipt,
            'entered': _entered?.toIso8601String() ?? '',
            'blocked': _blocked,
            'stopped': _stopReason,
            'pinyin': _showPinyin,
            'romanization': _showRomanization,
            'hoverPause': _hoverPause,
            'wordStates': _wordStates,
            'meanings': _meanings?.name ?? '',
            'voice': _voiceService.name,
            'voicePicked': _voicePicked,
            'englishLevel': _englishLevel ?? -1,
            'levels': _myLevels,
            'trial': {
              'taken': _trialTaken,
              'seen': _trialSeen,
              'day': _trialDay,
              'used': _trialUsed,
              'words': _trialWords.toList()
            },
            'lookedUp': lookedUp,
            'guideClosed': _guideClosed,
            'friendReferral': _friendReferral,
            'shareCodes': _shareCodes,
            'settingsChanged': _settingsChanged,
          }));
    } catch (e) {
      logError('Could not save the learning settings', e);
    }
  }

  /// Whether [language]'s dictionary is on disk; reading it starts now
  /// when it has not been read.
  bool _onDisk(String language) {
    for (final pack in DictionaryPack.values) {
      if (pack.language != language) continue;
      final state = _packs[pack]!.state;
      if (state == PackState.downloaded) unawaited(load(pack));
      return state == PackState.downloaded ||
          state == PackState.loading ||
          state == PackState.ready;
    }
    return false;
  }

  /// Reads [pack]'s dictionary when it has been downloaded.
  Future<void> load(DictionaryPack pack) {
    final state = _packs[pack]!;
    return state.loading ??= _load(pack).whenComplete(() => state.loading = null);
  }

  Future<void> _load(DictionaryPack pack) async {
    final state = _packs[pack]!;
    final file = _fileOf(pack);
    if (state.dictionary != null || file == null || !await file.exists()) return;
    state.state = PackState.loading;
    notifyListeners();
    try {
      final path = file.path;
      final watch = Stopwatch()..start();
      // Both on another thread: opening a SQLite file counts its words.
      state.dictionary = pack.sqlite
          ? switch (pack) {
              DictionaryPack.english =>
                EnglishDictionary(await CoreLexicon.openInBackground(pack.language, path)),
              _ => WiktionaryDictionary(
                  pack.language, await CoreLexicon.openInBackground(pack.language, path)),
            }
          : await _readText(pack, file);
      logInfo('${pack.name} dictionary opened in ${watch.elapsedMilliseconds} ms');
      state.state = PackState.ready;
      unawaited(_openSegmenter(pack));
      unawaited(_openLevels(pack));
    } catch (e) {
      logError('Could not read the ${pack.name} dictionary', e);
      // An update that does not open: back to the version before it.
      final previous = File('${file.path}.prev');
      if (await previous.exists()) {
        try {
          _close(pack);
          await previous.rename(file.path);
          await _sumOf(pack)?.delete();
          logWarn('Went back to the previous ${pack.name} dictionary');
          return await _load(pack);
        } catch (e) {
          logWarn('Could not go back to the previous ${pack.name} dictionary: $e');
        }
      }
      state.error = '$e';
      state.state = PackState.failed;
    }
    notifyListeners();
  }

  /// The folder of the saved ja and zh indexes, kept apart so that no
  /// other cleanup trips over a file that is mapped.
  Directory? get _indexFolder => _directories == null
      ? null
      : Directory('${_directories!.cache.path}${Platform.pathSeparator}learn-index');

  /// Reads a text dictionary (ja, zh). Its index is built once, saved to
  /// the cache folder and from then on read in place through the core's
  /// file maps: the system pages it in as words are looked up instead of
  /// the app holding 15 to 30 MB of it (docs/PERFORMANCE.md). Without the
  /// core's maps, or when the index cannot be saved, it is built in
  /// memory as before.
  Future<Object> _readText(DictionaryPack pack, File file) async {
    final path = file.path;
    final folder = _indexFolder;
    if (!MappedFile.available || folder == null) return Isolate.run(() => _buildText(pack, path));
    final stat = await file.stat();
    final stamp =
        ((stat.size & 0xffffff) << 40) | (stat.modified.millisecondsSinceEpoch & 0xffffffffff);
    final index = File('${folder.path}${Platform.pathSeparator}${pack.language}-$stamp.index');
    if (!await index.exists()) {
      final built = await Isolate.run(() {
        final dictionary = _buildText(pack, path);
        try {
          Directory(folder.path).createSync(recursive: true);
          final part = File('${index.path}.part');
          part.writeAsBytesSync(
              switch (dictionary) {
                ChineseDictionary d => d.save(stamp: stamp),
                JapaneseDictionary d => d.save(stamp: stamp),
                _ => throw StateError('${pack.name} is a SQLite dictionary'),
              },
              flush: true);
          part.renameSync(index.path);
          return (null, null);
        } catch (e) {
          return (dictionary, '$e');
        }
      });
      if (built.$1 case final dictionary?) {
        logWarn('Could not save the ${pack.name} index: ${built.$2}');
        return dictionary;
      }
      unawaited(_dropIndexes(pack, keep: index.path));
    }
    final data = MappedFile.open(index.path);
    final dictionary = data == null
        ? null
        : switch (pack) {
            DictionaryPack.chinese => ChineseDictionary.view(data, stamp: stamp),
            DictionaryPack.japanese => JapaneseDictionary.view(data, stamp: stamp),
            _ => null,
          };
    if (dictionary != null) return dictionary;
    logWarn('The saved ${pack.name} index did not open; reading the dictionary into memory');
    unawaited(_dropIndexes(pack));
    return Isolate.run(() => _buildText(pack, path));
  }

  static Object _buildText(DictionaryPack pack, String path) {
    final unpacked = gzip.decode(File(path).readAsBytesSync());
    final bytes = unpacked is Uint8List ? unpacked : Uint8List.fromList(unpacked);
    return switch (pack) {
      DictionaryPack.chinese => ChineseDictionary.fromBytes(bytes),
      DictionaryPack.japanese => JapaneseDictionary.fromBytes(bytes),
      _ => throw StateError('${pack.name} is a SQLite dictionary'),
    };
  }

  /// Deletes [pack]'s saved indexes but [keep]. One still mapped cannot
  /// be deleted on Windows; it goes the next time.
  Future<void> _dropIndexes(DictionaryPack pack, {String? keep}) async {
    final folder = _indexFolder;
    if (folder == null || !await folder.exists()) return;
    final prefix = '${folder.path}${Platform.pathSeparator}${pack.language}-';
    await for (final entry in folder.list()) {
      if (entry is! File || !entry.path.startsWith(prefix) || entry.path == keep) continue;
      try {
        await entry.delete();
      } on FileSystemException catch (_) {}
    }
  }

  /// Keeps the version [file] replaces, one only, to go back to when the
  /// new one does not open.
  Future<void> _keepPrevious(File file) async {
    try {
      if (await file.exists()) await file.rename('${file.path}.prev');
    } catch (e) {
      logWarn('Could not keep the previous ${file.path}: $e');
    }
  }

  /// Downloads [pack]'s dictionary and checks it against the SHA-256 sum
  /// published beside it. [quiet], for an update of one on disk, keeps
  /// the old one in use until the new one is in place and only logs a
  /// failure.
  /// Gets [pack]'s dictionary: part of the pack, so only while [unlocked]
  /// (bought, or in the free trial). One already here keeps working.
  Future<void> download(DictionaryPack pack, {bool quiet = false}) async {
    final state = _packs[pack]!;
    final file = _fileOf(pack);
    if (file == null || state.state == PackState.downloading || !unlocked) return;
    if (!quiet) {
      state
        ..state = PackState.downloading
        ..progress = null
        ..error = null;
      notifyListeners();
    }
    // A quiet update reads the new file only where the old one was read.
    final wasRead = state.dictionary != null;
    final client = http.Client();
    final part = File('${file.path}.part');
    final unpacked = File('${file.path}.new');
    try {
      final expected = (await _signedSums(client)).of(pack.file);
      if (expected == null) {
        throw const FormatException('The dictionary is not listed in SHA256SUMS');
      }
      final response = await client
          .send(http.Request('GET', Uri.parse('$learningPackRelease/${pack.file}')))
          .timeout(const Duration(seconds: 30));
      if (response.statusCode != 200) throw HttpException('Dictionary HTTP ${response.statusCode}');
      await file.parent.create(recursive: true);
      final sink = part.openWrite();
      final total = response.contentLength;
      var received = 0;
      final hashSink = _DigestSink();
      final hasher = sha256.startChunkedConversion(hashSink);
      try {
        await for (final chunk in response.stream.timeout(const Duration(seconds: 60))) {
          sink.add(chunk);
          hasher.add(chunk);
          received += chunk.length;
          if (!quiet && total != null && total > 0) {
            // Once a percent, not once a network chunk.
            final now = received / total;
            if ((now * 100).floor() == ((state.progress ?? -1) * 100).floor()) continue;
            state.progress = now;
            notifyListeners();
          }
        }
      } finally {
        await sink.close();
      }
      hasher.close();
      if (hashSink.value.toString() != expected) {
        throw const FormatException('The dictionary download is damaged; try again');
      }
      if (pack.sqlite) {
        // Unpacked once, then looked up in place; the open copy is let go
        // first so it can be replaced.
        await part.openRead().transform(gzip.decoder).pipe(unpacked.openWrite());
        await part.delete();
        _close(pack);
        await _keepPrevious(file);
        await unpacked.rename(file.path);
      } else {
        _close(pack);
        await _keepPrevious(file);
        await part.rename(file.path);
      }
      try {
        await _sumOf(pack)!.writeAsString(expected);
      } catch (_) {}
      logInfo('${pack.name} dictionary downloaded: $received bytes');
      if (quiet && !wasRead) {
        state.state = PackState.downloaded;
        notifyListeners();
        return;
      }
      state
        ..state = PackState.loading
        ..progress = null;
      notifyListeners();
      await load(pack);
    } catch (e) {
      logError('Could not download the ${pack.name} dictionary', e);
      if (!quiet) {
        state
          ..error = '$e'
          ..state = PackState.failed;
      }
      for (final leftover in [part, unpacked]) {
        try {
          if (await leftover.exists()) await leftover.delete();
        } catch (_) {}
      }
      notifyListeners();
    } finally {
      client.close();
    }
  }

  /// Lets go of every dictionary and segmenter, for when learning is
  /// turned off; each opens again when a line next needs it.
  void sleep() {
    for (final pack in DictionaryPack.values) {
      final state = _packs[pack]!;
      if (state.dictionary == null) continue;
      _close(pack);
      state.state = PackState.downloaded;
    }
    _words.clear();
    notifyListeners();
  }

  void _close(DictionaryPack pack) {
    _packs[pack]!.dictionary = null;
    if (pack.sqlite) CoreLexicon.close(pack.language);
    if (pack.segmenter != null) CoreWords.close(pack.language);
    _wordLevels.remove(pack.language);
  }

  File? _levelsFileOf(DictionaryPack pack) {
    final folder = _folderOf(pack);
    return folder == null ? null : File('${folder.path}${Platform.pathSeparator}levels.tsv.gz');
  }

  /// Reads [pack]'s word levels, fetching them first when they are not
  /// there. Words are not marked by level until then.
  Future<void> _openLevels(DictionaryPack pack) async {
    final file = _levelsFileOf(pack);
    if (pack.levels == null || file == null || _wordLevels.containsKey(pack.language)) return;
    if (!await file.exists()) {
      if (!await _downloadLevels(pack, file)) return;
    }
    try {
      final levels = await WordLevels.read(file);
      if (_packs[pack]!.dictionary == null) return;
      _wordLevels[pack.language] = levels;
      logInfo('${pack.name} word levels read: ${levels.length}');
      notifyListeners();
    } catch (e) {
      logWarn('Could not read the ${pack.name} word levels: $e');
    }
  }

  Future<bool> _downloadLevels(DictionaryPack pack, File file) async {
    final name = pack.levels;
    if (name == null || !_fetchingLevels.add(pack)) return false;
    final client = http.Client();
    final part = File('${file.path}.part');
    try {
      final expected = (await _signedSums(client)).of(name);
      // Not published yet.
      if (expected == null) return false;
      final response = await client
          .get(Uri.parse('$learningPackRelease/$name'))
          .timeout(const Duration(seconds: 60));
      if (response.statusCode != 200) {
        throw HttpException('Word levels HTTP ${response.statusCode}');
      }
      // A few hundred kilobytes; anything far bigger is not this file.
      if (response.bodyBytes.length > 8 << 20) {
        throw const FormatException('The word levels are too big');
      }
      if (sha256.convert(response.bodyBytes).toString() != expected) {
        throw const FormatException('The word levels download is damaged');
      }
      await file.parent.create(recursive: true);
      await part.writeAsBytes(response.bodyBytes, flush: true);
      await part.rename(file.path);
      return true;
    } catch (e) {
      logWarn('Could not download the ${pack.name} word levels: $e');
      return false;
    } finally {
      client.close();
      _fetchingLevels.remove(pack);
      try {
        if (await part.exists()) await part.delete();
      } catch (_) {}
    }
  }

  /// The level test's items for [language]: checked against the signed
  /// list and kept, so a test works offline once fetched. Null when they
  /// are not published or cannot be had.
  Future<LevelTestBank?> levelTestBank(String language) async {
    final name = levelTestFile(language);
    final data = _directories?.data.path;
    final file = data == null
        ? null
        : File([data, 'learn', 'level-test', name].join(Platform.pathSeparator));
    Uint8List? bytes;
    final client = http.Client();
    try {
      final expected = (await _signedSums(client)).of(name);
      if (expected == null) return null;
      if (file != null && await file.exists()) {
        final kept = await file.readAsBytes();
        if (sha256.convert(kept).toString() == expected) bytes = kept;
      }
      if (bytes == null) {
        final response = await client
            .get(Uri.parse('$learningPackRelease/$name'))
            .timeout(const Duration(seconds: 60));
        if (response.statusCode != 200) {
          throw HttpException('Level test HTTP ${response.statusCode}');
        }
        if (response.bodyBytes.length > 4 << 20) {
          throw const FormatException('The level test is too big');
        }
        if (sha256.convert(response.bodyBytes).toString() != expected) {
          throw const FormatException('The level test download is damaged');
        }
        bytes = response.bodyBytes;
        if (file != null) {
          await file.parent.create(recursive: true);
          final part = File('${file.path}.part');
          await part.writeAsBytes(bytes, flush: true);
          await part.rename(file.path);
        }
      }
    } catch (e) {
      logWarn('Could not fetch the $language level test: $e');
      // Offline: the copy kept, which was checked when it came.
      if (file != null && await file.exists()) bytes = await file.readAsBytes();
    } finally {
      client.close();
    }
    if (bytes == null) return null;
    final kept = bytes;
    final bank = await Isolate.run(() => LevelTestBank.fromBytes(language, kept));
    return bank.usable ? bank : null;
  }

  Directory? _segmenterOf(DictionaryPack pack) {
    final folder = _folderOf(pack);
    return folder == null ? null : Directory('${folder.path}${Platform.pathSeparator}segmenter');
  }

  final _fetchingSegmenters = <DictionaryPack>{};

  /// Segmenters fetched again this run because the kept one would not
  /// open, such as one written by an older Lindera; once each, so a
  /// published one that does not open either is not fetched in a loop.
  final _refetchedSegmenters = <DictionaryPack>{};

  /// Opens [pack]'s segmenter, fetching it first when it is not there,
  /// such as for a dictionary downloaded before segmenters were. Lines
  /// are cut the old way until it is open.
  Future<void> _openSegmenter(DictionaryPack pack) async {
    final folder = _segmenterOf(pack);
    if (pack.segmenter == null ||
        folder == null ||
        !CoreWords.available ||
        CoreWords.isOpen(pack.language)) {
      return;
    }
    if (await File('${folder.path}${Platform.pathSeparator}metadata.json').exists()) {
      try {
        // Reading Lindera's dictionary takes a while; not on the window's thread.
        await CoreWords.openInBackground(pack.language, folder.path);
        // Deleted or replaced meanwhile.
        if (_packs[pack]!.dictionary == null) {
          CoreWords.close(pack.language);
          return;
        }
        logInfo('${pack.name} segmenter opened');
        viewChanges.value++;
      } catch (e) {
        logWarn('Could not open the ${pack.name} segmenter: $e');
        if (_refetchedSegmenters.add(pack)) unawaited(_downloadSegmenter(pack));
      }
      return;
    }
    unawaited(_downloadSegmenter(pack));
  }

  Future<void> _downloadSegmenter(DictionaryPack pack) async {
    final name = pack.segmenter;
    final folder = _segmenterOf(pack);
    if (name == null || folder == null || !_fetchingSegmenters.add(pack)) return;
    final client = http.Client();
    final archive = File('${folder.path}.zip');
    final unpacked = Directory('${folder.path}.new');
    try {
      final expected = (await _signedSums(client)).of(name);
      // Not published yet: the dictionary cuts lines itself meanwhile.
      if (expected == null) return;
      final response = await client
          .send(http.Request('GET', Uri.parse('$learningPackRelease/$name')))
          .timeout(const Duration(seconds: 30));
      if (response.statusCode != 200) throw HttpException('Segmenter HTTP ${response.statusCode}');
      await folder.parent.create(recursive: true);
      final sink = archive.openWrite();
      final hashSink = _DigestSink();
      final hasher = sha256.startChunkedConversion(hashSink);
      try {
        await for (final chunk in response.stream.timeout(const Duration(seconds: 60))) {
          sink.add(chunk);
          hasher.add(chunk);
        }
      } finally {
        await sink.close();
      }
      hasher.close();
      if (hashSink.value.toString() != expected) {
        throw const FormatException('The segmenter download is damaged');
      }
      if (await unpacked.exists()) await unpacked.delete(recursive: true);
      await extractZip(archive, unpacked);
      if (_packs[pack]!.dictionary == null) return;
      CoreWords.close(pack.language);
      if (await folder.exists()) await folder.delete(recursive: true);
      await unpacked.rename(folder.path);
      await _openSegmenter(pack);
    } catch (e) {
      logWarn('Could not download the ${pack.name} segmenter: $e');
    } finally {
      client.close();
      _fetchingSegmenters.remove(pack);
      for (final leftover in [archive, unpacked]) {
        try {
          if (await leftover.exists()) await leftover.delete(recursive: true);
        } catch (_) {}
      }
    }
  }

  Future<void> delete(DictionaryPack pack) async {
    _close(pack);
    _packs[pack]!
      ..dictionary = null
      ..state = PackState.missing;
    notifyListeners();
    try {
      final folder = _folderOf(pack);
      if (folder != null && await folder.exists()) await folder.delete(recursive: true);
    } catch (e) {
      logWarn('Could not delete the ${pack.name} dictionary: $e');
    }
    await _dropIndexes(pack);
  }
}

class _DigestSink implements Sink<Digest> {
  late Digest value;
  @override
  void add(Digest data) => value = data;
  @override
  void close() {}
}

/// The meanings a word card shows: Chinese first with a few English ones
/// below, Chinese only, or English only. Where a word has none in the
/// chosen language, the other's are shown.
enum MeaningLanguage { chineseFirst, chinese, english }

/// Where the learning pack was bought.
const _referralLetters = '23456789ABCDEFGHJKLMNPQRSTUVWXYZ';

/// [text] as a referral code is written: capitals, no spaces or dashes.
String normalReferral(String text) => text.trim().toUpperCase().replaceAll(RegExp(r'[\s-]'), '');

/// Whether [code] (already [normalReferral]) is shaped like a referral
/// code: six of the letters and digits that cannot be mistaken.
bool isReferralCode(String code) =>
    code.length == 6 && code.split('').every(_referralLetters.contains);

enum PurchaseSource {
  afdian,
  creem,
  polar,
  kofi;

  /// Card orders are claimed with the email paid with too.
  bool get needsEmail => this != afdian;
}

/// The card checkout for the learning pack, published on the `learning`
/// release so it can change without an app update: Ko-fi's shop, else
/// Creem's, else Polar's; null while card payments are closed (all
/// files empty).
Future<Uri?> cardCheckoutLink() async {
  final client = http.Client();
  try {
    for (final (file, host) in const [
      ('kofi-checkout.txt', 'ko-fi.com'),
      ('creem-checkout.txt', 'creem.io'),
      ('polar-checkout.txt', 'polar.sh')
    ]) {
      final answer = await client
          .get(Uri.parse('$learningPackRelease/$file'))
          .timeout(const Duration(seconds: 15));
      final uri = answer.statusCode == 200 ? Uri.tryParse(answer.body.trim()) : null;
      if (uri != null &&
          uri.scheme == 'https' &&
          (uri.host == host || uri.host.endsWith('.$host'))) {
        return uri;
      }
    }
    return null;
  } catch (e) {
    logWarn('Could not look up the card checkout: $e');
    return null;
  } finally {
    client.close();
  }
}
