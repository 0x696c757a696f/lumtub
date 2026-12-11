import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/learning/learner_model.dart';
import 'package:lumtub/learning/partial_captions.dart';
import 'package:lumtub/learning/word_token.dart';
import 'package:lumtub/native_core.dart';

void main() {
  final start = DateTime.utc(2026, 11, 29, 10);

  test('signs move a word, reading and listening apart, within bounds', () async {
    final dir = Directory.systemTemp.createTempSync('learner');
    addTearDown(() => dir.deleteSync(recursive: true));
    final model = LearnerModel(File('${dir.path}/learner.json'));
    await model.note('en:dog', LearnerSign.known, at: start);
    expect(model.shift('en:dog', Skill.read), 1.0);
    expect(model.shift('en:dog', Skill.listen), 1.0);
    await model.note('en:dog', LearnerSign.testNo, skill: Skill.read, at: start);
    expect(model.shift('en:dog', Skill.read), closeTo(-0.2, 1e-9));
    expect(model.shift('en:dog', Skill.listen), 1.0);
    for (var i = 0; i < 10; i++) {
      await model.note('en:cat', LearnerSign.unknown, at: start.add(Duration(minutes: i)));
    }
    expect(model.shift('en:cat', Skill.read), -LearnerModel.maxShift);
    expect(model.shift('en:bird', Skill.read), 0);
  });

  test('a lookup again within ten minutes counts once', () async {
    final dir = Directory.systemTemp.createTempSync('learner');
    addTearDown(() => dir.deleteSync(recursive: true));
    final model = LearnerModel(File('${dir.path}/learner.json'));
    await model.note('ja:食べる', LearnerSign.lookup, at: start);
    await model.note('ja:食べる', LearnerSign.lookup, at: start.add(const Duration(minutes: 5)));
    expect(model.events.length, 1);
    await model.note('ja:食べる', LearnerSign.lookup, at: start.add(const Duration(minutes: 11)));
    expect(model.events.length, 2);
    expect(model.shift('ja:食べる', Skill.listen), closeTo(-0.3, 1e-9));
  });

  test('the sign table matches the core, and the replay matches Dart', () async {
    final logits = LearnerModel.coreLogits();
    // Without the core the Dart replay is all there is.
    if (logits == null) return;
    expect(logits, {for (final s in LearnerSign.values) s.name: s.logit});
    final dir = Directory.systemTemp.createTempSync('learner');
    addTearDown(() => dir.deleteSync(recursive: true));
    final doc = {
      'events': [
        for (var i = 0; i < 12; i++)
          {
            'k': 'en:w${i % 3}',
            't': start.millisecondsSinceEpoch + (i * 7919 % 12) * 1000,
            'kind': LearnerSign.values[i % 5].name,
            'skill': const ['read', 'listen', 'both'][i % 3],
          },
        {'k': 'en:bad', 't': 'x', 'kind': 'lookup'},
      ]
    };
    final model = LearnerModel(File('${dir.path}/learner.json'));
    await model.absorb(doc);
    // The same rows replayed by hand, as the Dart fallback does.
    final events = [
      for (final row in doc['events']! as List)
        if (LearnerEvent.fromJson(row) case final e?) e
    ]..sort((a, b) => a.time.compareTo(b.time));
    expect(model.events.map((e) => e.toJson()), events.map((e) => e.toJson()));
    for (final key in {for (final e in events) e.key}) {
      for (final skill in Skill.values) {
        var shift = 0.0;
        for (final e in events.where((e) => e.key == key)) {
          if (e.skill == null || e.skill == skill) {
            shift = (shift + e.sign.logit).clamp(-LearnerModel.maxShift, LearnerModel.maxShift);
          }
        }
        expect(model.shift(key, skill), closeTo(shift, 1e-9), reason: '$key $skill');
      }
    }
  });

  test('kept on disk and merged as a union', () async {
    final dir = Directory.systemTemp.createTempSync('learner');
    addTearDown(() => dir.deleteSync(recursive: true));
    final model = LearnerModel(File('${dir.path}/learner.json'));
    await model.note('en:dog', LearnerSign.testYes, skill: Skill.read, at: start);
    final back = LearnerModel(File('${dir.path}/learner.json'));
    await back.load();
    expect(back.shift('en:dog', Skill.read), 1.2);
    expect(back.shift('en:dog', Skill.listen), 0);
    final row = back.snapshot()['events']! as List;
    expect(row.single,
        {'k': 'en:dog', 't': start.millisecondsSinceEpoch, 'kind': 'testYes', 'skill': 'read'});
    await back.absorb({
      'events': [
        ...row,
        {'k': 'en:dog', 't': start.millisecondsSinceEpoch + 1, 'kind': 'lookup', 'skill': 'both'},
        {'k': 'en:dog', 't': 'bad', 'kind': 'lookup'},
      ]
    });
    expect(back.events.length, 2);
    expect(back.shift('en:dog', Skill.read), closeTo(1.05, 1e-9));
  });

  test('where a word starts: marked, reviewed, by level, or unknown', () {
    final core = NativeCore.instance;
    if (core == null) return;
    final answer = core.wordChances({
      'now': start.millisecondsSinceEpoch,
      'words': [
        [true, null, null, null, 0],
        [false, null, 3, 3, 0],
        [false, null, 3, 2, 0],
        [false, null, 3, 4, 0],
        [false, null, null, null, 0],
      ],
    });
    final chances = [for (final c in answer['chances'] as List) (c as num).toDouble()];
    expect(chances[0], greaterThan(0.95));
    // At the learner's level likely known, one above likely not.
    expect(chances[1], greaterThan(knownChance));
    expect(chances[2], greaterThan(0.9));
    expect(chances[3], lessThan(knownChance));
    expect(chances[4], lessThan(knownChance));
  });

  test('hard words only: the least known, at most four in ten, names too', () {
    WordToken w(String text) => WordToken(text, null, isWord: true, language: 'en');
    const space = WordToken(' ', null, isWord: false);
    final words = ['I', 'think', 'the', 'ubiquitous', 'phenomenon', 'is', 'real', 'Lisbon'];
    final tokens = [
      for (final (i, t) in words.indexed) ...[if (i > 0) space, w(t)]
    ];
    final chances = {'ubiquitous': 0.1, 'phenomenon': 0.5, 'real': 0.8};
    final shown = wordsToShow(tokens,
        chance: (t) => chances[t.text] ?? 0.99, term: (t) => t.text == 'Lisbon');
    String at(int i) => tokens[i].text;
    expect({for (final i in shown) at(i)}, {'Lisbon', 'ubiquitous', 'phenomenon'});
    // A line of only hard words still shows at most four in ten.
    final hard = [for (var i = 0; i < 10; i++) w('x$i')];
    expect(wordsToShow(hard, chance: (_) => 0.1, term: (_) => false).length, 4);
    expect(wordsToShow(const [space], chance: (_) => 0, term: (_) => false), isEmpty);
  });
}
