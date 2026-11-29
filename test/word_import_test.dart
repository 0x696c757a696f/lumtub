import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/learning/word_import.dart';
import 'package:lumtub/native_core.dart';

void main() {
  final skip = NativeCore.instance == null ? 'needs LUMTUB_CORE_DLL' : null;

  test('a word list gives its first cells, each once', () async {
    expect(await WordImport.ofList('#separator:tab\nder Hund\tdog\nhund\n"Katze, die",cat', 'de'),
        ['Hund', 'Katze']);
  }, skip: skip);

  test('Anki fields give their word', () async {
    expect(await WordImport.ofFields(['<b>食[た]べる</b>', '[sound:a.mp3]', 'to run'], 'ja'),
        ['食べる', 'to run']);
    expect(await WordImport.ofFields(['to run'], 'en'), ['run']);
  }, skip: skip);

  test('an exam list gives words and levels', () async {
    expect(await WordImport.levelsOfList('Wort;Niveau\nder Hund;A1\nGeduld\tB2\nnoch', 'de'),
        [('Hund', 1), ('Geduld', 4)]);
  }, skip: skip);
}
