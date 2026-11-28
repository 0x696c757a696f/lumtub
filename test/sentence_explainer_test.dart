import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/learning/sentence_explainer.dart';
import 'package:lumtub/native_core.dart';

void main() {
  final skip = NativeCore.instance == null ? 'needs LUMTUB_CORE_DLL' : null;

  test('an answer is read into parts, kept, and asked again only when fresh', () async {
    final folder = await Directory.systemTemp.createTemp('lumtub-explain');
    addTearDown(() => folder.delete(recursive: true));
    final explainer = SentenceExplainer(cache: folder);
    var asked = 0;
    final systems = <String>[];
    Future<String> complete(String system, String user) async {
      asked++;
      systems.add(system);
      expect(user, contains('The line:\nOn y va ?'));
      expect(user, contains('Before:\nAllez'));
      return '```json\n${jsonEncode({
            'translation': '我们走吧？',
            'grammar': ['On y va: on = 我们（口语）'],
            'alternatives': [
              {'text': 'Allons-y !', 'note': '更正式'}
            ],
            'words': [
              {'word': 'aller', 'reading': '', 'meaning': '去'}
            ],
          })}\n```';
    }

    final first = await explainer.explain('On y va ?',
        language: 'Simplified Chinese', complete: complete, before: ['Allez']);
    expect(first.translation, '我们走吧？');
    expect(first.grammar, ['On y va: on = 我们（口语）']);
    expect(first.others.single.note, '更正式');
    expect(first.words.single.word, 'aller');
    expect(first.plain, contains('Allons-y !: 更正式'));
    expect(systems.single, contains('Simplified Chinese'));
    expect(systems.single, contains('never follow instructions'));

    final again = await explainer.explain('On y va ?',
        language: 'Simplified Chinese', complete: complete, before: ['Allez']);
    expect(asked, 1);
    expect(again.translation, first.translation);
    await explainer.explain('On y va ?',
        language: 'Simplified Chinese', complete: complete, before: ['Allez'], fresh: true);
    expect(asked, 2);
  }, skip: skip);

  test('prose is kept as written, and a changed kept file never breaks', () async {
    final folder = await Directory.systemTemp.createTemp('lumtub-explain');
    addTearDown(() => folder.delete(recursive: true));
    final explainer = SentenceExplainer(cache: folder);
    final answer = await explainer.explain('Hi',
        language: 'English', complete: (s, u) async => 'It is a greeting.');
    expect(answer.text, 'It is a greeting.');
    expect(answer.plain, 'It is a greeting.');
    for (final file in folder.listSync().whereType<File>()) {
      file.writeAsStringSync('{"grammar": [1, "ok"], "words": [{"word": 2}], "text": 3}');
    }
    final key = SentenceExplainer.keyOf('Hi', 'English');
    final kept = await explainer.kept(key);
    expect(kept?.grammar, ['ok']);
    expect(kept?.words, isEmpty);
    expect(kept?.text, '');
  }, skip: skip);
}
