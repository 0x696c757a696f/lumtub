import '../subtitle_cues.dart' show SubtitleCue;
import 'english_dictionary.dart';
import 'learning.dart';
import 'lexicon.dart';
import 'wiktionary_dictionary.dart';
import 'word_token.dart';

/// What the line around a clicked word says about it: the multi-word
/// entries it belongs to, and the words that put one of its senses first.
class WordContext {
  const WordContext(
      {this.phrases = const [], this.words = const {}, this.lemmas, this.skip = const {}});

  /// No context: nothing is added to the card and no sense moves.
  static const none = WordContext();

  /// The multi-word entries the word is part of, the longest first.
  final List<PhraseMatch> phrases;

  /// The words of the line, its neighbours and its translation, and the
  /// words they are forms of, in lower case.
  final Set<String> words;

  /// The words [word] is a form of, for the words of a sense.
  final Iterable<String> Function(String word)? lemmas;

  /// The clicked word and its forms: a sense naming it says nothing.
  final Set<String> skip;

  /// Reads the context of [token] in [sentence] from what [learning] has
  /// loaded: [translation] and the lines [around] it add words to rank by.
  static WordContext of(Learning learning, WordToken token, String sentence,
      {String? translation, List<String> around = const []}) {
    final language = Learning.languageOf(token);
    if (language == 'zh' || language == 'ja' || language == 'ko') {
      return _ranking(learning, token, sentence, translation, around, const []);
    }
    return _ranking(learning, token, sentence, translation, around,
        phrasesOf(learning, language, token, sentence));
  }

  static WordContext _ranking(Learning learning, WordToken token, String sentence,
      String? translation, List<String> around, List<PhraseMatch> phrases) {
    final english = learning.english;
    Iterable<String> lemmas(String word) => english == null
        ? const []
        : english.lookup(word).map((e) => e.word.toLowerCase()).where((w) => w != word);
    final words = <String>{};
    for (final text in [sentence, ...around, if (translation != null) translation]) {
      for (final word in contentWords(text)) {
        words.add(word);
        if (word.length > 2 && _latin.hasMatch(word)) words.addAll(lemmas(word));
      }
    }
    return WordContext(
      phrases: phrases,
      words: words,
      lemmas: lemmas,
      skip: {token.key.toLowerCase(), ...learning.basesOf(token)},
    );
  }

  static final _latin = RegExp(r'^[a-zà-ɏ]+$');

  /// [senses] with the one that shares most words with the context
  /// first, when it shares at least one more than any other; otherwise as
  /// they are. Nothing is dropped.
  List<String> rank(List<String> senses) {
    if (senses.length < 2 || words.isEmpty) return senses;
    final scores = [for (final s in senses) _overlap(s)];
    final best = scores.reduce((a, b) => a > b ? a : b);
    if (best == 0) return senses;
    final others = [...scores]..remove(best);
    final next = others.reduce((a, b) => a > b ? a : b);
    if (best - next < 1) return senses;
    // Stable: the dictionary's order among equals.
    final order = [for (var i = 0; i < senses.length; i++) i]..sort((a, b) {
        final by = scores[b].compareTo(scores[a]);
        return by != 0 ? by : a.compareTo(b);
      });
    return [for (final i in order) senses[i]];
  }

  /// How many words of [sense] the context has, once each.
  int _overlap(String sense) {
    var count = 0;
    for (final word in contentWords(_withoutTags(sense))) {
      if (skip.contains(word)) continue;
      if (words.contains(word) ||
          (word.length > 2 &&
              _latin.hasMatch(word) &&
              (lemmas?.call(word) ?? const []).any(words.contains))) {
        count++;
      }
    }
    return count;
  }

  /// A dictionary line without its leading part of speech (`n. `, `vt. `).
  static String _withoutTags(String sense) =>
      sense.replaceFirst(RegExp(r'^\s*(?:[A-Za-z]{1,5}\.\s*)+'), '');

  /// [entry] with its senses in the order the context asks.
  EnglishEntry rankedEnglish(EnglishEntry entry) => words.isEmpty
      ? entry
      : entry.withSenses(meanings: rank(entry.meanings), english: rank(entry.english));

  WiktionaryEntry rankedWiktionary(WiktionaryEntry entry) => words.isEmpty
      ? entry
      : entry.withSenses(chinese: rank(entry.chinese), english: rank(entry.english));

  static final _han = RegExp(r'[㐀-鿿]+');
  static final _run = RegExp(r"[\p{L}\p{M}]+(?:['’][\p{L}\p{M}]+)*", unicode: true);

  /// The words of [text] that say something, in lower case: words of
  /// three letters and more but the common little ones, and for Chinese
  /// each pair of neighbouring characters.
  static Set<String> contentWords(String text) {
    final out = <String>{};
    for (final m in _run.allMatches(text.toLowerCase())) {
      final run = m[0]!.replaceAll('’', "'");
      if (_han.hasMatch(run)) {
        for (final h in _han.allMatches(run)) {
          final chars = h[0]!.runes.map(String.fromCharCode).toList();
          for (var i = 0; i + 1 < chars.length; i++) {
            out.add(chars[i] + chars[i + 1]);
          }
        }
      } else if (run.length > 2 && !_little.contains(run)) {
        out.add(run);
      }
    }
    return out;
  }

  /// English words that tie a sentence together and tell nothing of a
  /// sense. Longer than the three letters the cut-off drops.
  static const _little = {
    'the', 'and', 'that', 'this', 'with', 'for', 'from', 'was', 'were', 'are', 'been', 'being',
    'have', 'has', 'had', 'not', 'but', 'you', 'your', 'his', 'her', 'its', 'our', 'their',
    'they', 'them', 'who', 'whom', 'whose', 'which', 'what', 'when', 'where', 'why', 'how',
    'will', 'would', 'can', 'could', 'shall', 'should', 'may', 'might', 'must', 'does', 'did',
    'done', 'into', 'onto', 'over', 'under', 'than', 'then', 'there', 'here', 'these', 'those',
    'some', 'any', 'each', 'every', 'such', 'other', 'another', 'also', 'very', 'too', 'just',
    'about', 'out', 'off', 'one', 'ones', 'all', 'more', 'most', 'less', 'person', 'thing',
    'something', 'someone', 'etc', 'usually', 'especially', 'often', 'used', 'use', 'make',
    'made', 'way', 'having', 'doing', "it's", "don't", "that's", "i'm", "you're",
    // The same little words in other languages, so a line in Latin
    // letters is not matched by them.
    'der', 'die', 'das', 'und', 'nicht', 'ein', 'eine', 'ich', 'sie', 'wir', 'ihr', 'mit', 'von',
    'les', 'des', 'une', 'est', 'pas', 'que', 'qui', 'dans', 'pour', 'sur', 'vous', 'nous',
    'los', 'las', 'del', 'por', 'con', 'una', 'para', 'como', 'che', 'non', 'per',
  };
}

/// The multi-word entries of [language]'s dictionary that [token] of
/// [sentence] is part of; none while it is not loaded.
List<PhraseMatch> phrasesOf(Learning learning, String language, WordToken token, String sentence) {
  final tokens = learning.wordsOf(sentence);
  if (tokens == null) return const [];
  final words = <PhraseWord>[];
  var at = -1, same = -1;
  var brk = false;
  for (final t in tokens) {
    if (!t.isWord) {
      brk = brk || _breaks.hasMatch(t.text);
      continue;
    }
    if (identical(t, token)) at = words.length;
    if (same < 0 && t.key == token.key) same = words.length;
    words.add((text: t.key, brk: brk));
    brk = false;
  }
  // A token from another cut of the line: the first word spelt the same.
  if (at < 0) at = same;
  if (at < 0) return const [];
  return switch (language) {
        'en' => learning.english?.phrases(words, at),
        'zh' || 'ja' || 'ko' => null,
        _ => learning.wiktionary(language)?.phrases(words, at),
      } ??
      const [];
}

final _breaks = RegExp(r'[.,!?;:…。！？，；：—–()\[\]\n]');

/// The lines either side of [sentence] in [lines], for the words around a
/// word: the one closest to [at] when the line is said more than once.
List<String> neighbouringLines(List<SubtitleCue> lines, String sentence, Duration? at) {
  String flat(String text) => text.replaceAll('\n', ' ').trim();
  final wanted = flat(sentence);
  int? best;
  for (var i = 0; i < lines.length; i++) {
    if (flat(lines[i].text) != wanted) continue;
    if (at == null) {
      best = i;
      break;
    }
    final distance = (lines[i].start - at).abs();
    if (best == null || distance < (lines[best].start - at).abs()) best = i;
  }
  if (best == null) return const [];
  return [
    if (best > 0) flat(lines[best - 1].text),
    if (best + 1 < lines.length) flat(lines[best + 1].text),
  ];
}
