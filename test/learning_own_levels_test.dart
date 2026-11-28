import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app_directories.dart';
import 'package:lumtub/learning/learning.dart';
import 'package:lumtub/learning/word_token.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  Future<(Learning, Directory)> start([Directory? at]) async {
    final root = at ?? Directory.systemTemp.createTempSync('own-levels');
    if (at == null) addTearDown(() => root.deleteSync(recursive: true));
    Directory('${root.path}/config').createSync(recursive: true);
    final learning = Learning();
    await learning.start(AppDirectories.at(root));
    return (learning, root);
  }

  const hund = WordToken('Hund', null, isWord: true, language: 'de');

  test('an own exam list gives levels, survives a restart and can be taken out', () async {
    final (learning, root) = await start();
    expect(learning.levelOfWord(hund), isNull);
    await learning.importLevels('de', [('Hund', 1), ('Geduld', 4), ('bad\tword', 2), ('x', 9)]);
    expect(learning.ownLevels('de'), 2);
    expect(learning.hasLevels('de'), isTrue);
    expect(learning.levelOfWord(hund), 1);
    // A language whose levels are exam lists already takes none.
    await learning.importLevels('en', [('dog', 1)]);
    expect(learning.ownLevels('en'), 0);

    final (again, _) = await start(root);
    expect(again.levelOfWord(hund), 1);
    await again.setLevel('de', 2);
    expect(again.isHard(const WordToken('Geduld', null, isWord: true, language: 'de')), isTrue);
    await again.forgetOwnLevels('de');
    expect(again.levelOfWord(hund), isNull);
    expect(File('${root.path}/data/learn/de/levels-mine.tsv').existsSync(), isFalse);
  });

  test('word states are off until turned on, and kept', () async {
    final (learning, root) = await start();
    expect(learning.wordStates, isFalse);
    await learning.setWordStates(true);
    final (again, _) = await start(root);
    expect(again.wordStates, isTrue);
  });
}
