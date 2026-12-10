import 'dart:async';
import 'dart:collection';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';

import '../app_directories.dart' show writeFileAtomic;
import '../app_log.dart';
import 'learner_model.dart';
import 'learning.dart';
import 'review.dart';
import 'vocabulary.dart';
import 'word_token.dart';

/// Words the learner knows: marked as known on a word card, or reviewed
/// until they stay for weeks. Known words lose their reading above the
/// subtitles, so the line gets quieter as the learner gets better; kept
/// in `known.json` beside the vocabulary book.
class KnownWords extends ChangeNotifier {
  KnownWords(this.file, this.book, this.review) {
    review.addListener(_changed);
  }

  /// Goes up with every change, for caches of what depends on it.
  int revision = 0;

  void _changed() {
    revision++;
    notifyListeners();
  }

  final File file;
  final VocabularyBook book;
  final ReviewStore review;

  /// Marked one by one on word cards, with when (milliseconds since 1970),
  /// so two devices' marks merge: the later of a mark and an unmark wins.
  final Map<String, int> _keys = {};

  /// Brought in from Anki or a word list ([importWords]), kept apart so they
  /// can be taken out again without touching the words marked by hand.
  final Map<String, int> _imported = {};

  /// Marks taken back, with when.
  final Map<String, int> _removed = {};

  /// When every imported word was taken out ([forgetImported]).
  int _importedCleared = 0;

  static int get _now => DateTime.now().millisecondsSinceEpoch;

  /// The words a word is a form of (`ran` → `run`), so knowing a word
  /// counts for its forms; set by [Learning] once its dictionaries can tell.
  List<String> Function(WordToken token)? basesOf;

  static String keyOf(String language, String word) => '$language:${word.toLowerCase()}';
  static String tokenKey(WordToken token) => keyOf(Learning.languageOf(token), token.key);

  /// Words marked or imported. Counted once per change, as every video
  /// measured for 按水平找视频 asks ([LevelVideos.stampOf]).
  int get marked =>
      _cached(-1, () => _keys.length + _imported.keys.where((k) => !_keys.containsKey(k)).length);

  /// Words reviewed until they stay ([ReviewStore.knownKeys]), counted
  /// once per change.
  int get reviewedKnown => _cached(-2, () => review.knownKeys.length);

  /// What [_cached] counted, by what, and at which change.
  final Map<Object, (int, int, int, Object)> _counts = {};

  /// [count] of [what], counted again only after a change here or in the
  /// review schedule. The lengths guard a change made without [_changed].
  T _cached<T extends Object>(Object what, T Function() count) {
    final at = (revision, review.revision, _keys.length + _imported.length);
    final kept = _counts[what];
    if (kept != null && (kept.$1, kept.$2, kept.$3) == at) return kept.$4 as T;
    final value = count();
    _counts[what] = (at.$1, at.$2, at.$3, value);
    return value;
  }

  /// How many words came from Anki or word lists.
  int get imported => _imported.length;

  /// The characters of the [language] words known (`zh`, `ja`), for
  /// telling a new word made of known characters.
  /// Gathered once per change and language: every video measured asks.
  Set<int> characters(String language) =>
      _cached('chars:$language', () => UnmodifiableSetView(_characters(language)));

  Set<int> _characters(String language) {
    final prefix = '$language:';
    return {
      for (final key in _keys.keys.followedBy(_imported.keys))
        if (key.startsWith(prefix)) ...key.substring(prefix.length).runes,
      for (final key in review.knownKeys)
        if (key.startsWith(prefix)) ...key.substring(prefix.length).runes,
    };
  }

  /// Reads the file once; every caller waits for the same read, so none
  /// goes on before the data is in.
  Future<void> load() => _loading ??= _load();
  Future<void>? _loading;

  Future<void> _load() async {
    await review.load();
    try {
      if (await file.exists()) _read(jsonDecode(await file.readAsString()));
    } catch (e) {
      logWarn('Could not read the known words: $e');
    }
    notifyListeners();
  }

  void _read(Object? json) {
    _keys.clear();
    _imported.clear();
    _removed.clear();
    _importedCleared = 0;
    if (json is! Map) return;
    void into(Map<String, int> map, Object? value) {
      // Version 1 kept plain lists, without times.
      if (value is List) {
        for (final key in value.whereType<String>()) {
          map[key] = 0;
        }
      } else if (value is Map) {
        for (final MapEntry(:key, :value) in value.entries) {
          if (key is String && value is int) map[key] = value;
        }
      }
    }

    into(_keys, json['words']);
    into(_imported, json['imported']);
    into(_removed, json['removed']);
    if (json['importedCleared'] case final int cleared) _importedCleared = cleared;
  }

  /// Marked as known, imported, or a vocabulary word reviewed until it
  /// stays; the word itself or a word it is a form of.
  bool knows(WordToken token) {
    if (!token.isWord) return true;
    final language = Learning.languageOf(token);
    if (_knowsWord(language, token.key)) return true;
    for (final base in basesOf?.call(token) ?? const <String>[]) {
      if (_knowsWord(language, base)) return true;
    }
    return false;
  }

  bool _knowsWord(String language, String word) {
    final key = keyOf(language, word);
    if (_keys.containsKey(key) || _imported.containsKey(key)) return true;
    final state = review.of('$language:$word') ?? review.of(key);
    return state?.known ?? false;
  }

  /// Marked as known or imported, the word itself or a word it is a form
  /// of; reviews left out.
  bool markedKnown(WordToken token) {
    if (!token.isWord) return true;
    final language = Learning.languageOf(token);
    bool has(String word) {
      final key = keyOf(language, word);
      return _keys.containsKey(key) || _imported.containsKey(key);
    }

    return has(token.key) || (basesOf?.call(token) ?? const <String>[]).any(has);
  }

  /// The review state of [token] or of a word it is a form of.
  ReviewState? reviewOf(WordToken token) {
    if (!token.isWord) return null;
    final language = Learning.languageOf(token);
    for (final word in [token.key, ...?basesOf?.call(token)]) {
      if (review.of('$language:$word') ?? review.of(keyOf(language, word)) case final state?) {
        return state;
      }
    }
    return null;
  }

  /// In the vocabulary book and not yet known: a word being learnt.
  bool learning(WordToken token) {
    if (!token.isWord || knows(token)) return false;
    final language = Learning.languageOf(token);
    bool saved(String word) =>
        book.contains(language, word) || book.contains(language, word.toLowerCase());
    return saved(token.key) || (basesOf?.call(token) ?? const <String>[]).any(saved);
  }

  bool marks(WordToken token) {
    final key = tokenKey(token);
    return _keys.containsKey(key) || _imported.containsKey(key);
  }

  Future<void> mark(WordToken token, bool known) async {
    final key = tokenKey(token);
    unawaited(learnerModelOf(book).note(key, known ? LearnerSign.known : LearnerSign.unknown));
    if (known) {
      if (_keys.containsKey(key)) return;
      _keys[key] = _now;
    } else {
      // Unmarking an imported word takes it out of the import too.
      final was = _keys.remove(key) != null;
      if (_imported.remove(key) == null && !was) return;
      _removed[key] = _now;
    }
    _changed();
    await _save();
  }

  /// Adds [words] of [language] as known, from Anki or a word list; how
  /// many were new. Linear in the number of words.
  Future<int> importWords(String language, Iterable<String> words) async {
    await load();
    var added = 0;
    for (final word in words) {
      final key = keyOf(language, word);
      if (_keys.containsKey(key) || _imported.containsKey(key)) continue;
      _imported[key] = _now;
      added++;
    }
    if (added == 0) return 0;
    _changed();
    await _save();
    return added;
  }

  /// Takes out every imported word, leaving those marked by hand.
  Future<void> forgetImported() async {
    if (_imported.isEmpty) return;
    _imported.clear();
    _importedCleared = _now;
    _changed();
    await _save();
  }

  Future<void> _save() async {
    try {
      await writeFileAtomic(file, jsonEncode(snapshot()));
    } catch (e) {
      logError('Could not save the known words', e);
    }
  }

  /// The known words as they are kept on disk, for a backup or a sync.
  Map<String, Object?> snapshot() => {
        'version': 2,
        'words': _keys,
        if (_imported.isNotEmpty) 'imported': _imported,
        if (_removed.isNotEmpty) 'removed': _removed,
        if (_importedCleared > 0) 'importedCleared': _importedCleared,
      };

  /// Takes [doc], the known words merged with another device's.
  Future<void> absorb(Object? doc) async {
    await load();
    _read(doc);
    _changed();
    await _save();
  }

  /// The words of [tokens] the learner does not know yet, each once.
  Set<String> unknownIn(List<WordToken> tokens) => {
        for (final t in tokens)
          if (t.isWord && counts(t) && !knows(t)) tokenKey(t)
      };

  /// Numbers, names in Latin letters inside other scripts and single
  /// letters say nothing about what is understood.
  static bool counts(WordToken token) {
    if (!_letter.hasMatch(token.text)) return false;
    final language = Learning.languageOf(token);
    return token.text.runes.length > (language == 'zh' || language == 'ja' ? 0 : 1);
  }

  static final _letter = RegExp(r'\p{L}', unicode: true);

  /// A line with exactly one unknown word among at least three: the
  /// easiest line to learn something from.
  bool oneNew(List<WordToken> tokens) {
    final words = tokens.where((t) => t.isWord && counts(t)).length;
    return words >= 3 && unknownIn(tokens).length == 1;
  }
}

final _known = <String, KnownWords>{};

/// The known words kept beside [book].
KnownWords knownWordsOf(VocabularyBook book) => _known.putIfAbsent(
      book.file.path,
      () {
        final words = KnownWords(
            File('${book.file.parent.path}${Platform.pathSeparator}known.json'),
            book,
            reviewStoreOf(book));
        // The learner's own signs move which words count as known.
        learnerModelOf(book).addListener(words._changed);
        unawaited(words.load());
        return words;
      },
    );
