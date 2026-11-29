import 'dart:isolate';

import '../native_core.dart';

/// Words brought in as known from somewhere else: an Anki deck's word
/// field, or a word list (one word a line, or a table whose first column
/// is the word, as Anki's "Notes in Plain Text" export writes it). The
/// core reads them (word_import.rs): tags, sounds, furigana, cloze marks
/// and articles off, each word once, at most 200,000.
abstract final class WordImport {
  /// The words of a word list's [text]; null without the core.
  static Future<List<String>?> ofList(String text, String language) =>
      Isolate.run(() => NativeCore.knownWords({'language': language, 'list': text}));

  /// The words and levels of an exam word list's [text] (word, then a
  /// level such as `B1`, `N3`, `HSK 4` or a digit); null without the core.
  static Future<List<(String, int)>?> levelsOfList(String text, String language) =>
      Isolate.run(() => NativeCore.wordLevels(language, text));

  /// The words in Anki [fields] (HTML, as AnkiConnect gives them); null
  /// without the core.
  static Future<List<String>?> ofFields(List<String> fields, String language) =>
      Isolate.run(() => NativeCore.knownWords({'language': language, 'fields': fields}));
}
