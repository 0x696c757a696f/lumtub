import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/learning/anki_card.dart';
import 'package:lumtub/learning/review.dart';
import 'package:lumtub/learning/vocabulary.dart';

VocabularyWord _line(String text, {bool reviewOff = false}) => VocabularyWord.line(
      text: text,
      language: 'ja',
      added: DateTime.utc(2026, 11, 20),
      translation: 'Nice!',
      explanation: 'An easy way to praise.',
      videoId: 'abc123',
      videoTitle: 'Lesson',
      at: const Duration(seconds: 75),
      reviewOff: reviewOff,
    );

void main() {
  test('a sentence card keeps kind, reviewOff and unknown fields across a round trip', () {
    final card = _line('いいね', reviewOff: true);
    expect(card.key, startsWith('ja:s:'));
    expect(card.key.length, 'ja:s:'.length + 16);
    final json = jsonDecode(jsonEncode({...card.toJson(), 'future': 7})) as Map;
    expect(json['kind'], 'sentence');
    expect(json['reviewOff'], true);
    expect(json['key'], card.key);
    final back = VocabularyWord.fromJson(json)!;
    expect(back.isSentence, isTrue);
    expect(back.reviewOff, isTrue);
    expect(back.key, card.key);
    expect(back.toJson()['future'], 7);
    // A word has neither field.
    final word = VocabularyWord(word: '猫', language: 'zh', added: DateTime.utc(2026));
    expect(word.toJson().keys, isNot(containsAll(['kind', 'reviewOff'])));
    expect(word.key, 'zh:猫');
  });

  test('a key written by another device is kept', () {
    final back = VocabularyWord.fromJson({
      'key': 'ja:s:0123456789abcdef',
      'kind': 'sentence',
      'word': 'いいね',
      'language': 'ja',
      'reviewOff': false,
    })!;
    expect(back.key, 'ja:s:0123456789abcdef');
    expect(back.toJson()['key'], 'ja:s:0123456789abcdef');
  });

  test('the book keeps lines beside words, switches review in place, and counts words', () async {
    final folder = await Directory.systemTemp.createTemp('sentences');
    addTearDown(() => folder.delete(recursive: true));
    final file = File('${folder.path}/vocabulary.json');
    final book = VocabularyBook(file);
    await book.add(VocabularyWord(word: '猫', language: 'zh', added: DateTime.utc(2026)));
    await book.add(_line('いいね'));
    await book.add(_line('いいね'));
    expect(book.words.length, 2);
    expect(book.wordCount, 1);
    await book.add(VocabularyWord(word: '犬', language: 'zh', added: DateTime.utc(2026)));
    await book.setReviewOff(book.words.firstWhere((w) => w.isSentence), true);
    expect(book.words.map((w) => w.word), ['犬', 'いいね', '猫']);
    final again = VocabularyBook(file);
    await again.load();
    expect(again.words.firstWhere((w) => w.isSentence).reviewOff, isTrue);
    expect([for (final w in again.words) w.isSentence], [false, true, false]);
    // The filter of the book page: lines only, words only.
    expect(again.words.where((w) => w.isSentence).length, 1);
    expect(again.words.where((w) => !w.isSentence).length, 2);
  });

  test('review skips lines saved only to keep, and asks the others like words', () async {
    final dir = Directory.systemTemp.createTempSync('sentence-review');
    addTearDown(() => dir.deleteSync(recursive: true));
    final store = ReviewStore(File('${dir.path}/review.json'));
    await store.load();
    final now = DateTime(2026, 11, 21, 10);
    final kept = _line('いいね', reviewOff: true);
    final asked = _line('すごいね');
    final word = VocabularyWord(word: '猫', language: 'zh', added: DateTime.utc(2026));
    final due = store.due([kept, asked, word], now);
    expect(due.map((w) => w.word), containsAll(['すごいね', '猫']));
    expect(due.map((w) => w.word), isNot(contains('いいね')));
    await store.grade(asked.key, ReviewGrade.good, now);
    expect(store.due([kept, asked, word], now).map((w) => w.word), ['猫']);
  });

  test('CSV and Anki put the line on the front and its translation and explanation behind', () {
    final card = _line('いいね');
    final anki = vocabularyAnki([card]);
    final row = anki.split('\n').firstWhere((l) => l.startsWith('いいね\t'));
    expect(row, contains('Nice!'));
    expect(row, contains('An easy way to praise.'));
    expect(row, contains('lumtub::ja'));
    final fields = AnkiCard.noteFields(card);
    expect(fields['Word'], 'いいね');
    expect(fields['Sentence'], '');
    expect(fields['Translation'], 'Nice!');
    expect(fields['Meaning'], 'An easy way to praise.');
    expect(AnkiCard.tags(card), contains('lumtub::sentence'));
    expect(vocabularyCsv([card]), contains('いいね,,An easy way to praise.,,Nice!'));
  });
}
