import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/learning/known_words.dart';
import 'package:lumtub/learning/learning_log.dart';
import 'package:lumtub/learning/learning_sync.dart';
import 'package:lumtub/learning/review.dart';
import 'package:lumtub/learning/vocabulary.dart';
import 'package:lumtub/learning/word_token.dart';
import 'package:lumtub/native_core.dart';

/// One device's learning data in [folder], as the app opens it.
class _Device {
  _Device(this.folder)
      : book = VocabularyBook(File('${folder.path}/vocabulary.json')),
        explanations = Directory('${folder.path}/cache/explanations') {
    review = reviewStoreOf(book);
    known = knownWordsOf(book);
    log = learningLogOf(book);
  }

  final Directory folder;
  final VocabularyBook book;
  final Directory explanations;
  late final ReviewStore review;
  late final KnownWords known;
  late final LearningLog log;

  LearningData get data => LearningData([
        SyncedStore('vocabulary',
            revision: () => book.revision, snapshot: book.snapshot, absorb: book.absorb),
        SyncedStore('review',
            revision: () => review.revision, snapshot: review.snapshot, absorb: review.absorb),
        SyncedStore('known',
            revision: () => known.revision, snapshot: known.snapshot, absorb: known.absorb),
        SyncedStore('log',
            revision: () => log.revision, snapshot: log.snapshot, absorb: log.absorb),
      ], {
        'vocabulary-frames': '${folder.path}/vocabulary-frames',
        'vocabulary-sounds': '${folder.path}/vocabulary-sounds',
        'explanations': explanations.path,
      });

  Future<void> open() async {
    await book.load();
    await (review.load(), known.load(), log.load()).wait;
  }
}

VocabularyWord _word(String word, String language) =>
    VocabularyWord(word: word, language: language, added: DateTime.now(), meaning: '$word!');

void main() {
  final core = NativeCore.instance != null;

  test('a backup brought to another device merges both books', () async {
    final root = await Directory.systemTemp.createTemp('lumtub-sync');
    addTearDown(() => root.delete(recursive: true));
    final pc = _Device(Directory('${root.path}/pc'));
    final phone = _Device(Directory('${root.path}/phone'));
    await pc.open();
    await phone.open();

    await pc.book.add(_word('猫', 'zh'));
    await pc.book.add(_word('狗', 'zh'));
    await pc.review.grade('zh:猫', ReviewGrade.good, DateTime.now());
    await pc.known.mark(const WordToken('cat', null, isWord: true, language: 'en'), true);
    await pc.log.add(LearningLogKind.csv, 2);
    final frame = pc.book.frameOf('zh:猫');
    await frame.parent.create(recursive: true);
    await frame.writeAsBytes([1, 2, 3]);
    await pc.explanations.create(recursive: true);
    await File('${pc.explanations.path}/abc.json').writeAsString('{}');

    await phone.book.add(_word('chat', 'fr'));
    await phone.book.add(_word('狗', 'zh'));
    // Taken out on the phone after the PC saved it: it stays out.
    await phone.book.remove(phone.book.words.firstWhere((w) => w.word == '狗'));
    await phone.review.grade('fr:chat', ReviewGrade.easy, DateTime.now());

    final out = File('${root.path}/backup.zip');
    await writeBackup(out, pc.data, {'app': 'Lumtub', 'version': 2});
    final got = await readBackup(out, phone.data);

    expect(got.settings?['app'], 'Lumtub');
    expect(phone.book.words.map((w) => w.key).toSet(), {'zh:猫', 'fr:chat'});
    expect(phone.review.of('zh:猫'), isNotNull);
    expect(phone.review.of('fr:chat'), isNotNull);
    expect(phone.review.reviewedOn(DateTime.now()), 2, reason: 'one review on each device');
    expect(phone.known.marks(const WordToken('cat', null, isWord: true, language: 'en')), isTrue);
    expect(phone.log.entries, hasLength(1));
    expect(await phone.book.frameOf('zh:猫').readAsBytes(), [1, 2, 3]);
    expect(await File('${phone.explanations.path}/abc.json').exists(), isTrue);

    // What the phone saved is what a restart reads.
    final again = _Device(phone.folder);
    await again.open();
    expect(again.book.words.map((w) => w.key).toSet(), {'zh:猫', 'fr:chat'});
    expect(again.review.reviewedOn(DateTime.now()), 2);

    // Bringing the same backup in again changes nothing.
    final twice = await readBackup(out, phone.data);
    expect(twice.changed, 0);
    expect(twice.media, 0);
  }, skip: core ? false : 'needs the Lumtub core (LUMTUB_CORE_DLL)');

  test('a change made while a merge ran is merged again, not lost', () async {
    final root = await Directory.systemTemp.createTemp('lumtub-sync');
    addTearDown(() => root.delete(recursive: true));
    final device = _Device(root);
    await device.open();
    await device.book.add(_word('one', 'en'));
    final data = device.data;
    final taken = data.revisions();
    final merged = NativeCore.learningMerge('vocabulary', device.book.snapshot(), {
      'words': [_word('two', 'en').toJson()]
    })!;
    await device.book.add(_word('three', 'en'));
    await data.absorb({
      'vocabulary': {'doc': merged.doc, 'changed': merged.changed}
    }, taken);
    expect(device.book.words.map((w) => w.word).toSet(), {'one', 'two', 'three'});
  }, skip: core ? false : 'needs the Lumtub core (LUMTUB_CORE_DLL)');

  test('files of older versions are read', () async {
    final root = await Directory.systemTemp.createTemp('lumtub-sync');
    addTearDown(() => root.delete(recursive: true));
    await File('${root.path}/known.json').writeAsString(jsonEncode({
      'version': 1,
      'words': ['en:cat'],
      'imported': ['en:dog']
    }));
    await File('${root.path}/review.json').writeAsString(jsonEncode({
      'version': 1,
      'words': <String, Object?>{},
      'days': {'2026-11-01': 3},
      'pace': 10
    }));
    final device = _Device(root);
    await device.open();
    expect(device.known.marks(const WordToken('cat', null, isWord: true, language: 'en')), isTrue);
    expect(device.known.marks(const WordToken('dog', null, isWord: true, language: 'en')), isTrue);
    expect(device.review.reviewedOn(DateTime(2026, 11)), 3);
    expect(device.review.secondsPerWord, 10);
    final known = device.known.snapshot();
    expect(known['version'], 2);
    expect((known['words']! as Map)['en:cat'], 0);
  });

  test('a vocabulary entry keeps fields this version does not know', () {
    final word = VocabularyWord.fromJson({
      'word': 'いいね',
      'language': 'ja',
      'added': '2026-11-01T00:00:00.000Z',
      'kind': 'sentence',
      'reviewOff': true,
    })!;
    final json = word.editedAt(DateTime.utc(2026, 11, 2)).toJson();
    expect(json['kind'], 'sentence');
    expect(json['reviewOff'], true);
    expect(json['edited'], '2026-11-02T00:00:00.000Z');
    expect(json['added'], '2026-11-01T00:00:00.000Z');
  });
}
