import 'dart:async';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/app_directories.dart';
import 'package:lumtub/l10n/l10n.dart';
import 'package:lumtub/learning/english_dictionary.dart';
import 'package:lumtub/learning/learning.dart';
import 'package:lumtub/learning/sentence_explainer.dart';
import 'package:lumtub/study_flow.dart';
import 'package:lumtub/ui/learning/line_explanation.dart';
import 'package:lumtub/ui/learning/word_card.dart';
import 'package:material_ui/material_ui.dart';

const _line = 'Curiosity is the engine of human discovery.';

Future<AppController> _controller(WidgetTester tester) async {
  final controller = AppController()..ready = true;
  await tester.runAsync(() async {
    final root = Directory.systemTemp.createTempSync('panels');
    // Windows may still hold the learning store open as the test ends.
    addTearDown(() {
      try {
        root.deleteSync(recursive: true);
      } on FileSystemException {
        // Left in the temp folder.
      }
    });
    Directory('${root.path}/config').createSync(recursive: true);
    await controller.learning.start(AppDirectories.at(root));
  });
  controller.learning.debugUseDictionary(
      DictionaryPack.english,
      EnglishDictionary.parse('engine\tˈendʒɪn\tn. 引擎\t\tcet4\t4\t1800\n'
          'curiosity\t\tn. 好奇心\t\t\t4\t2500\n'));
  return controller;
}

void main() {
  setUpAll(loadTranslations);
  tearDown(() => setLanguage(AppLanguage.en));

  testWidgets('the explanation shows the parts in order, mistakes both ways, and the words',
      (tester) async {
    tester.view.physicalSize = const Size(1280, 2000);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final controller = await _controller(tester);
    final answer = Completer<SentenceExplanation>();
    var asked = 0;
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: LineExplanationPanel(
          controller: controller,
          text: _line,
          at: const Duration(seconds: 84),
          explain: ({bool fresh = false}) {
            asked++;
            return answer.future;
          },
        ),
      ),
    ));
    expect(find.text('Asking AI…'), findsWidgets);
    answer.complete(const SentenceExplanation(
      translation: '好奇心是人类发现的引擎。',
      parts: [
        (text: 'Curiosity', role: 'subject', meaning: '好奇心', note: '抽象名词作主语，不加冠词'),
        (text: 'is the engine', role: 'verb', meaning: '是引擎', note: ''),
      ],
      mistakes: [(wrong: 'is engine', right: 'is the engine', note: 'the')],
      words: [(word: 'engine', reading: '', meaning: 'n. 引擎', pos: '名词')],
    ));
    await tester.pumpAndSettle();
    expect(asked, 1);
    expect(find.text('好奇心是人类发现的引擎。'), findsOneWidget);
    expect(find.text('Its parts'), findsOneWidget);
    final first = tester.getTopLeft(find.text('Curiosity').first);
    final second = tester.getTopLeft(find.text('is the engine').first);
    expect(first.dx < second.dx || first.dy < second.dy, isTrue);
    expect(find.bySemanticsLabel('Wrong'), findsOneWidget);
    expect(find.bySemanticsLabel('Right'), findsOneWidget);
    // The line is in English, which the dictionary reads: its words can
    // be kept; nothing is offered for Anki before one is.
    expect(find.text('Vocabulary book'), findsOneWidget);
    expect(find.textContaining('to Anki'), findsNothing);
    await tester.tap(find.byTooltip('Ask again'));
    await tester.pump();
    expect(asked, 2);
  });

  testWidgets('a word card opens beside the word, above it when there is room', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final controller = await _controller(tester);
    await tester.pumpWidget(const MaterialApp(home: Scaffold(body: Center(child: Text(_line)))));
    final context = tester.element(find.text(_line));
    final token = controller.learning.wordsOf(_line)!.firstWhere((t) => t.key == 'engine');
    const anchor = Rect.fromLTWH(600, 700, 80, 36);
    await tester.runAsync(() async {
      unawaited(showWordCard(context, controller, token, sentence: _line, anchor: anchor));
    });
    // The lookup reads the learning store from disk first, which can take
    // well over a fixed wait on a busy machine: wait for the card itself.
    final meaning = find.textContaining('n. 引擎');
    for (var i = 0; i < 200 && meaning.evaluate().isEmpty; i++) {
      await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
      await tester.pump();
    }
    await tester.pumpAndSettle();
    final card = tester.getRect(find.textContaining('n. 引擎').last);
    expect(card.bottom, lessThan(anchor.top));
    expect((card.center.dx - anchor.center.dx).abs(), lessThan(260));
    await tester.tapAt(const Offset(10, 10));
    await tester.pumpAndSettle();
    expect(find.textContaining('n. 引擎'), findsNothing);
  });

  test('the video studied last is kept with its title', () async {
    final dir = Directory.systemTemp.createTempSync('study');
    addTearDown(() => dir.deleteSync(recursive: true));
    final store = StudyStore(File('${dir.path}/study.json'))
      ..remember('aaaaaaaaaaa', Duration.zero, StudyStep.blind, title: 'First')
      ..remember('bbbbbbbbbbb', const Duration(seconds: 30), StudyStep.shadow, title: 'Second');
    await store.save();
    final again = StudyStore(store.file);
    await again.load();
    expect(again.latest?.id, 'bbbbbbbbbbb');
    expect(again.latest?.title, 'Second');
    expect(again.latest?.step, StudyStep.shadow);
    again.forget('bbbbbbbbbbb');
    expect(again.latest?.title, 'First');
  });
}
