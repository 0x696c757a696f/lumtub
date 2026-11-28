import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/learning/known_words.dart';
import 'package:lumtub/learning/review.dart';
import 'package:lumtub/learning/vocabulary.dart';
import 'package:lumtub/learning/word_token.dart';

WordToken word(String text, String language) =>
    WordToken(text, null, isWord: true, lookup: text.toLowerCase(), language: language);

void main() {
  late Directory folder;
  late VocabularyBook book;
  late File file;

  setUp(() async {
    folder = await Directory.systemTemp.createTemp('lumtub-known');
    book = VocabularyBook(File('${folder.path}/vocabulary.json'));
    file = File('${folder.path}/known.json');
  });
  tearDown(() => folder.delete(recursive: true));

  KnownWords known() => KnownWords(file, book, reviewStoreOf(book));

  test('imported words are known, kept apart and saved', () async {
    final words = known();
    await words.load();
    await words.mark(word('chien', 'fr'), true);
    expect(await words.importWords('fr', ['Chien', 'chat', 'maison']), 2);
    expect(words.knows(word('chat', 'fr')), isTrue);
    expect(words.knows(word('chat', 'es')), isFalse);
    expect(words.marked, 3);
    expect(words.imported, 2);
    final saved = jsonDecode(await file.readAsString()) as Map;
    // Each mark keeps when it was made, so two devices' marks merge.
    expect((saved['words'] as Map).keys, ['fr:chien']);
    expect((saved['imported'] as Map).keys.toList()..sort(), ['fr:chat', 'fr:maison']);

    final again = known();
    await again.load();
    expect(again.knows(word('maison', 'fr')), isTrue);
    // Unmarking an imported word takes it out of the import.
    await again.mark(word('maison', 'fr'), false);
    expect(again.knows(word('maison', 'fr')), isFalse);
    expect(again.imported, 1);
    // Taking the import out keeps what was marked by hand.
    await again.forgetImported();
    expect(again.knows(word('chat', 'fr')), isFalse);
    expect(again.knows(word('chien', 'fr')), isTrue);
  });

  test('a known word counts for its forms', () async {
    final words = known()..basesOf = (t) => t.key == 'ran' ? const ['run'] : const [];
    await words.load();
    await words.importWords('en', ['run']);
    expect(words.knows(word('ran', 'en')), isTrue);
    expect(words.knows(word('walked', 'en')), isFalse);
    await book.add(VocabularyWord(word: 'walk', language: 'en', added: DateTime(2026)));
    words.basesOf = (t) => t.key == 'walked' ? const ['walk'] : const [];
    expect(words.learning(word('walked', 'en')), isTrue);
  });

  test('a known file from before imports opens', () async {
    await file.writeAsString(jsonEncode({
      'version': 1,
      'words': ['en:cat']
    }));
    final words = known();
    await words.load();
    expect(words.knows(word('cat', 'en')), isTrue);
    expect(words.imported, 0);
  });
}
