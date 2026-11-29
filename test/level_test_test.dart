import 'dart:math';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/learning/level_test.dart';

LevelTestBank _bank(String language, {int levels = 6, int real = 30, int made = 15}) {
  final lines = ['# lumtub level test v1'];
  for (var l = 1; l <= levels; l++) {
    for (var i = 0; i < real; i++) {
      lines.add('w\t$l\t${language == 'zh' ? String.fromCharCodes([
              0x4e00 + l * 400 + i * 2,
              0x4e01 + l * 400 + i * 2
            ]) : 'real$l${'x' * (i % 5)}$i'}');
    }
    for (var i = 0; i < made; i++) {
      lines.add('n\t$l\t${language == 'zh' ? String.fromCharCodes([
              0x6000 + l * 200 + i * 2,
              0x6001 + l * 200 + i * 2
            ]) : 'made$l${'y' * (i % 5)}$i'}');
    }
  }
  lines.addAll(['bad line', 'w\tx\tword', 'q\t1\tword', 'w\t12\tword']);
  return LevelTestBank.parse(language, lines.join('\n'));
}

/// Runs a whole test with a learner who knows every real word of [knownUpTo] and below, and says
/// yes to made-up words when [yesToMade].
LevelTestSession _run(LevelTestBank bank, int seed,
    {required int knownUpTo, bool yesToMade = false, double Function()? seconds}) {
  final session = LevelTestSession(bank, Random(seed), seconds: seconds ?? () => 0);
  while (!session.done) {
    final item = session.current!;
    session.answer(item.real ? item.level <= knownUpTo : yesToMade);
  }
  return session;
}

void main() {
  test('items are read and bad lines skipped', () {
    final bank = LevelTestBank.parse('zh', 'w\t1\t学习\t學習\nn\t1\t找认\nw\tx\t坏\nq\t1\t坏\n');
    expect(bank.items.length, 2);
    expect(bank.items.first.shown(traditionalChinese: true), '學習');
    expect(bank.items.last.real, isFalse);
    expect(bank.beta, isFalse);
    expect(LevelTestBank.parse('fr', '').beta, isTrue);
  });

  test('the native estimator answers for a new test', () {
    final step = LevelCat.step([], [1, 5, 9], top: 9, seconds: 0);
    expect(step.done, isFalse);
    expect(step.made, isFalse);
    expect(step.next, 1);
    expect(step.known.length, 9);
  });

  test('the test is adaptive: a real word first, then a made-up one for every two', () {
    final session = _run(_bank('fr'), 1, knownUpTo: 3);
    final answers = session.answers;
    expect(answers.length, lessThanOrEqualTo(LevelTestSession.maxWords));
    expect(answers.take(3).map((a) => a.$1.real), [true, true, false]);
    final made = answers.where((a) => !a.$1.real).length;
    final reals = answers.length - made;
    expect(reals, greaterThanOrEqualTo(12));
    expect(made * 2, lessThanOrEqualTo(reals));
    expect((made + 1) * 2, greaterThanOrEqualTo(reals));
    expect(answers.map((a) => a.$1.text).toSet().length, answers.length);
  });

  test('learners of different levels get the level they know, within one', () {
    for (final known in [0, 2, 3, 5, 6]) {
      final session = _run(_bank('es'), 10 + known, knownUpTo: known);
      final result = session.result;
      expect((result.level - known).abs(), lessThanOrEqualTo(1), reason: 'knows up to $known');
      expect(result.unreliable, isFalse);
      expect(result.falseAlarms, 0);
      expect(result.score, inInclusiveRange(0.5, 1));
      expect(result.known.keys, [1, 2, 3, 4, 5, 6]);
      expect(result.known[1]!, greaterThan(result.known[6]!));
    }
  });

  test('the first word is from the middle and yeses make the next ones harder', () {
    final bank = _bank('de');
    final session = LevelTestSession(bank, Random(2), seconds: () => 0);
    final first = session.current!;
    expect(first.real, isTrue);
    expect(first.level, anyOf(3, 4));
    session.answer(true);
    session.answer(true);
    // Two yeses: the next real word is harder than the first.
    session.answer(false);
    expect(session.current!.level, greaterThan(first.level));
  });

  test('yes to made-up words flags the result as unreliable', () {
    final result = _run(_bank('it'), 6, knownUpTo: 6, yesToMade: true).result;
    expect(result.falseAlarms, 1);
    expect(result.unreliable, isTrue);
    expect(result.score, lessThan(0.6));
  });

  test('the test ends after two minutes', () {
    var calls = 0;
    final session = _run(_bank('ru'), 7, knownUpTo: 3, seconds: () => ++calls > 6 ? 130 : 0);
    expect(session.answers.length, lessThan(10));
    expect(session.done, isTrue);
  });

  test('a bank with too few words ends the test when they run out', () {
    final session = _run(_bank('pt', real: 4, made: 3), 8, knownUpTo: 3);
    expect(session.answers.where((a) => a.$1.real).length, lessThanOrEqualTo(24));
    expect(session.done, isTrue);
  });

  test('going back asks the last word again and does not count it', () {
    final session = LevelTestSession(_bank('fr'), Random(3), seconds: () => 0);
    final first = session.current!;
    session.answer(true);
    expect(session.answers.length, 1);
    session.back();
    expect(session.answers, isEmpty);
    expect(session.current, same(first));
  });

  test('Chinese tests never show a character twice', () {
    final session = _run(_bank('zh', levels: 7), 3, knownUpTo: 4);
    final chars = [for (final (item, _) in session.answers) ...item.text.runes];
    expect(chars.toSet().length, chars.length);
  });
}
