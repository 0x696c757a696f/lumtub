import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';

import '../app_directories.dart' show writeFileAtomic;
import '../app_log.dart';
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

  /// Marked one by one on word cards.
  final Set<String> _keys = {};

  /// Brought in from Anki or a word list ([importWords]), kept apart so they
  /// can be taken out again without touching the words marked by hand.
  final Set<String> _imported = {};
  bool _loaded = false;

  /// The words a word is a form of (`ran` → `run`), so knowing a word
  /// counts for its forms; set by [Learning] once its dictionaries can tell.
  List<String> Function(WordToken token)? basesOf;

  static String keyOf(String language, String word) => '$language:${word.toLowerCase()}';
  static String tokenKey(WordToken token) => keyOf(Learning.languageOf(token), token.key);

  int get marked => _keys.union(_imported).length;

  /// How many words came from Anki or word lists.
  int get imported => _imported.length;

  /// The characters of the [language] words known (`zh`, `ja`), for
  /// telling a new word made of known characters.
  Set<int> characters(String language) {
    final prefix = '$language:';
    return {
      for (final key in _keys.followedBy(_imported))
        if (key.startsWith(prefix)) ...key.substring(prefix.length).runes,
      for (final key in review.knownKeys)
        if (key.startsWith(prefix)) ...key.substring(prefix.length).runes,
    };
  }

  Future<void> load() async {
    if (_loaded) return;
    _loaded = true;
    await review.load();
    try {
      if (await file.exists()) {
        final json = jsonDecode(await file.readAsString());
        final words = json is Map ? json['words'] : null;
        if (words is List) _keys.addAll(words.whereType<String>());
        final imported = json is Map ? json['imported'] : null;
        if (imported is List) _imported.addAll(imported.whereType<String>());
      }
    } catch (e) {
      logWarn('Could not read the known words: $e');
    }
    notifyListeners();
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
    if (_keys.contains(key) || _imported.contains(key)) return true;
    final state = review.of('$language:$word') ?? review.of(key);
    return state?.known ?? false;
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
    return _keys.contains(key) || _imported.contains(key);
  }

  Future<void> mark(WordToken token, bool known) async {
    final key = tokenKey(token);
    // Unmarking an imported word takes it out of the import too.
    final removed = !known && _imported.remove(key);
    if ((known ? !_keys.add(key) : !_keys.remove(key)) && !removed) return;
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
      if (!_keys.contains(key) && _imported.add(key)) added++;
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
    _changed();
    await _save();
  }

  Future<void> _save() async {
    try {
      await writeFileAtomic(
          file,
          jsonEncode({
            'version': 1,
            'words': _keys.toList()..sort(),
            if (_imported.isNotEmpty) 'imported': _imported.toList()..sort(),
          }));
    } catch (e) {
      logError('Could not save the known words', e);
    }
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
        unawaited(words.load());
        return words;
      },
    );
