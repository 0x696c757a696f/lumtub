import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app_directories.dart';
import 'package:lumtub/learning/chinese_dictionary.dart';
import 'package:lumtub/learning/japanese_dictionary.dart';
import 'package:lumtub/learning/learning.dart';
import 'package:lumtub/learning/packed_lines.dart';
import 'package:lumtub/mapped_file.dart';

void main() {
  test('keys find their lines in file order, once a line', () {
    final bytes = utf8.encode('a b\r\nb\n\nc a a\nb');
    final lines = PackedLines.build(bytes, (start, end, key) {
      var at = start;
      for (var i = start; i <= end; i++) {
        if (i == end || bytes[i] == 0x20) {
          key(at, i);
          at = i + 1;
        }
      }
    });
    expect(lines.size, 4);
    expect([for (final i in lines.linesOf('a')) lines.line(i)], ['a b', 'c a a']);
    expect([for (final i in lines.linesOf('b')) lines.line(i)], ['a b', 'b', 'b']);
    expect(lines.linesOf('d'), isEmpty);
    expect(lines.contains(''), isFalse);
    expect(lines.contains('c'), isTrue);
  });

  test('many keys, each found', () {
    final text = [for (var i = 0; i < 5000; i++) '語$i\tご$i\t\tword $i\t1'].join('\n');
    final d = JapaneseDictionary.parse(text);
    expect(d.size, 5000);
    for (final i in [0, 1, 2499, 4999]) {
      expect(d.lookup('語$i').single.kana, ['ご$i']);
      expect(d.lookup('ご$i').single.kanji, ['語$i']);
    }
    expect(d.lookup('語5000'), isEmpty);
  });

  test('CC-CEDICT lines found by both scripts, comments left out', () {
    final d = ChineseDictionary.parse(
        '# CC-CEDICT\n傳統 传统 [chuan2 tong3] /tradition/\n中 中 [zhong1] /middle/\nbroken line\n');
    expect(d.size, 2);
    expect(d.lookup('传统').single.traditional, '傳統');
    expect(d.lookup('傳統').single.simplified, '传统');
    expect(d.contains('中'), isTrue);
    expect(d.longest, 2);
  });

  test('a saved index reads back in place, only for its own source', () {
    final ja = JapaneseDictionary.parse(
        [for (var i = 0; i < 300; i++) '語$i\tご$i\t\tword $i\t1'].join('\n'));
    final saved = ja.save(stamp: 1 << 40 | 7);
    final again = JapaneseDictionary.view(saved, stamp: 1 << 40 | 7)!;
    expect(again.size, 300);
    expect(again.lookup('語299').single.kana, ['ご299']);
    expect(again.lookup('語300'), isEmpty);
    expect(JapaneseDictionary.view(saved, stamp: 7), isNull);
    expect(
        JapaneseDictionary.view(Uint8List.sublistView(saved, 0, saved.length - 4),
            stamp: 1 << 40 | 7),
        isNull);
    expect(JapaneseDictionary.view(Uint8List(64)), isNull);

    final zh = ChineseDictionary.parse('傳統 传统 [chuan2 tong3] /tradition/\n中 中 [zhong1] /middle/\n');
    final back = ChineseDictionary.view(zh.save(stamp: 3), stamp: 3)!;
    expect(back.longest, 2);
    expect(back.lookup('传统').single.traditional, '傳統');
    expect(back.contains('中'), isTrue);
  });

  test('a mapped index finds the same words as one built in memory', () {
    if (!MappedFile.available) return markTestSkipped('needs the core (LUMTUB_CORE_DLL)');
    final dir = Directory.systemTemp.createTempSync('mapped');
    addTearDown(() => dir.deleteSync(recursive: true));
    final zh = ChineseDictionary.parse('傳統 传统 [chuan2 tong3] /tradition/\n');
    final file = File('${dir.path}/zh.index')..writeAsBytesSync(zh.save(stamp: 9));
    final data = MappedFile.open(file.path)!;
    expect(data.length, file.lengthSync());
    expect(ChineseDictionary.view(data, stamp: 9)!.lookup('傳統').single.simplified, '传统');
    expect(MappedFile.open('${dir.path}/missing'), isNull);
  });

  test('the learning pack saves its index once and then reads it in place', () async {
    final root = Directory.systemTemp.createTempSync('learn');
    addTearDown(() => root.deleteSync(recursive: true));
    Directory('${root.path}/config').createSync(recursive: true);
    final folder = Directory('${root.path}/data/learn/zh')..createSync(recursive: true);
    File('${folder.path}/${DictionaryPack.chinese.stored}').writeAsBytesSync(
        gzip.encode(utf8.encode('傳統 传统 [chuan2 tong3] /tradition/\n中 中 [zhong1] /middle/\n')));
    for (var round = 0; round < 2; round++) {
      final learning = Learning();
      await learning.start(AppDirectories.at(root));
      await learning.load(DictionaryPack.chinese);
      expect(learning.stateOf(DictionaryPack.chinese), PackState.ready);
      expect(learning.chinese!.lookup('传统').single.traditional, '傳統');
    }
    final saved = Directory('${root.path}/cache/learn-index');
    expect(saved.existsSync(), MappedFile.available);
    if (MappedFile.available) {
      expect([for (final f in saved.listSync()) f.path.split(Platform.pathSeparator).last],
          [matches(RegExp(r'^zh-\d+\.index$'))]);
    }
  });
}
