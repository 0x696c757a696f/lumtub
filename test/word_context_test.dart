import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/learning/english_dictionary.dart';
import 'package:lumtub/learning/word_context.dart';

const _bank = [
  'n. A financial institution that accepts deposits and lends money.',
  'n. Sloping land beside a river or a lake.',
  'v. To tilt an aircraft in a turn.',
];

void main() {
  WordContext about(String line, {List<String> around = const [], Set<String> skip = const {}}) =>
      WordContext(words: {
        for (final l in [line, ...around]) ...WordContext.contentWords(l)
      }, skip: {
        'bank',
        ...skip
      });

  test('the sense sharing the most words with the line goes first', () {
    final context = about('We sat on the bank of the river and watched the lake');
    expect(context.rank(_bank), [_bank[1], _bank[0], _bank[2]]);
    final money = about('She deposits her money at the bank every week');
    expect(money.rank(_bank).first, _bank[0]);
  });

  test('no clear winner, no change; nothing is dropped', () {
    // One word each for the first two senses.
    final tied = about('The river and the money');
    expect(tied.rank(_bank), _bank);
    // No word in common.
    expect(about('Hello there my friend').rank(_bank), _bank);
    // One sense only, or no context.
    expect(about('river').rank([_bank[1]]), [_bank[1]]);
    expect(WordContext.none.rank(_bank), _bank);
    final ranked = about('a river lake').rank(_bank);
    expect(ranked.toSet(), _bank.toSet());
    expect(ranked.length, _bank.length);
  });

  test('ties keep the dictionary order below the winner', () {
    const senses = ['n. first sense', 'n. second sense', 'n. river bank sense river'];
    final context = about('the river is wide');
    expect(context.rank(senses), [senses[2], senses[0], senses[1]]);
  });

  test('the neighbouring line counts, the word itself does not', () {
    final near = about('He went to the bank', around: ['Then he walked along the river']);
    expect(near.rank(_bank).first, _bank[1]);
    // A sense that only repeats the clicked word says nothing.
    final repeats = about('the bank closed', skip: {'closed'});
    expect(repeats.rank(['n. the bank itself', 'n. a closed shop']).first, 'n. the bank itself');
  });

  test('forms are matched by their lemma', () {
    final context = WordContext(
        words: WordContext.contentWords('the rivers flooded').union({'river'}),
        lemmas: (word) => word == 'rivers' ? ['river'] : const []);
    expect(context.rank(['n. a deposit', 'n. beside rivers']).first, 'n. beside rivers');
  });

  test('Chinese lines are ranked by neighbouring characters', () {
    final context = WordContext(words: WordContext.contentWords('他去银行取钱'));
    expect(context.rank(['n. 河岸', 'n. 银行；钱庄']).first, 'n. 银行；钱庄');
  });

  test('an entry keeps everything but the order of its senses', () {
    final entry = EnglishEntry.parse('bank\tbæŋk\tn. 银行\\nn. 河岸\tp:banked\tzk\t3\t900\t'
        '${_bank.take(2).join(r'\n')}\tB1\t');
    final context = about('the river bank');
    final ranked = context.rankedEnglish(entry);
    expect(ranked.english, [_bank[1], _bank[0]]);
    expect(ranked.meanings, entry.meanings);
    expect(ranked.word, 'bank');
    expect(ranked.cefr, 'B1');
    expect(ranked.tags, entry.tags);
  });

  test('a context of texts ranks the same as one of words', () {
    // With the core this goes through lumtub_senses_rank, without it
    // through Dart; either way the order is the same.
    final context = WordContext(texts: ['We sat on the bank of the river'], skip: {'bank'});
    expect(context.rank(_bank), [_bank[1], _bank[0], _bank[2]]);
    expect(WordContext(texts: ['The river and the money']).rank(_bank), _bank);
    final entry = EnglishEntry.parse('bank\tbæŋk\tn. 银行\\nn. 河岸\tp:banked\tzk\t3\t900\t'
        '${_bank.take(2).join(r'\n')}\tB1\t');
    expect(context.rankedEnglish(entry).english, [_bank[1], _bank[0]]);
  });

  test('lines around a line, the one closest in time when it repeats', () {
    final lines = [
      (start: Duration.zero, end: const Duration(seconds: 2), text: 'one'),
      (start: const Duration(seconds: 2), end: const Duration(seconds: 4), text: 'two'),
      (start: const Duration(seconds: 4), end: const Duration(seconds: 6), text: 'three'),
      (start: const Duration(seconds: 6), end: const Duration(seconds: 8), text: 'two'),
      (start: const Duration(seconds: 8), end: const Duration(seconds: 9), text: 'four'),
    ];
    expect(neighbouringLines(lines, 'two', const Duration(seconds: 3)), ['one', 'three']);
    expect(neighbouringLines(lines, 'two', const Duration(seconds: 7)), ['three', 'four']);
    expect(neighbouringLines(lines, 'nine', null), isEmpty);
    expect(neighbouringLines(lines, 'one', null), ['two']);
  });
}
