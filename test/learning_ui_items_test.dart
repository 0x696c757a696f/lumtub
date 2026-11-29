import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/app_directories.dart';
import 'package:lumtub/l10n/l10n.dart';
import 'package:lumtub/learning/learning_log.dart';
import 'package:lumtub/learning/sentence_explainer.dart';
import 'package:lumtub/learning/vocabulary.dart';
import 'package:lumtub/ui/learning/learning_page.dart';
import 'package:lumtub/ui/learning/line_explanation.dart';
import 'package:lumtub/ui/learning/line_sound.dart';
import 'package:material_ui/material_ui.dart';

Future<AppController> _controller(WidgetTester tester) async {
  final controller = AppController()..ready = true;
  await tester.runAsync(() async {
    final root = Directory.systemTemp.createTempSync('ui_items');
    addTearDown(() => root.deleteSync(recursive: true));
    Directory('${root.path}/config').createSync(recursive: true);
    await controller.learning.start(AppDirectories.at(root));
  });
  return controller;
}

Uint8List _wav(int rate, int samples) {
  final data = ByteData(44 + samples * 2);
  void text(int at, String s) {
    for (var i = 0; i < s.length; i++) {
      data.setUint8(at + i, s.codeUnitAt(i));
    }
  }

  text(0, 'RIFF');
  data.setUint32(4, 36 + samples * 2, Endian.little);
  text(8, 'WAVE');
  text(12, 'fmt ');
  data.setUint32(16, 16, Endian.little);
  data.setUint16(20, 1, Endian.little);
  data.setUint16(22, 1, Endian.little);
  data.setUint32(24, rate, Endian.little);
  data.setUint32(28, rate * 2, Endian.little);
  data.setUint16(32, 2, Endian.little);
  data.setUint16(34, 16, Endian.little);
  text(36, 'data');
  data.setUint32(40, samples * 2, Endian.little);
  return data.buffer.asUint8List();
}

void main() {
  setUpAll(loadTranslations);
  tearDown(() => setLanguage(AppLanguage.en));

  test('wavSeconds reads a clip\'s length and refuses what is not a WAV', () {
    expect(wavSeconds(_wav(16000, 8000)), closeTo(0.5, 1e-9));
    expect(wavSeconds(_wav(16000, 0)), isNull);
    expect(wavSeconds([1, 2, 3]), isNull);
  });

  testWidgets('the learning home lists the last imports and exports, newest first', (tester) async {
    tester.view.physicalSize = const Size(1400, 1800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final controller = await _controller(tester);
    final book = controller.learning.book!;
    // Made and read outside the test's fake clock, as it does real file work.
    final log = (await tester.runAsync(() async => learningLogOf(book)))!;
    await tester.runAsync(log.load);
    await tester
        .pumpWidget(MaterialApp(home: Scaffold(body: LearningHome(controller: controller))));
    await tester.pump();
    expect(find.byKey(const ValueKey('recent-log')), findsNothing);
    await tester.runAsync(() async {
      for (var i = 0; i < 7; i++) {
        await log.add(i.isEven ? LearningLogKind.csv : LearningLogKind.ankiSend, 10 + i);
      }
    });
    await tester.pump();
    expect(find.byKey(const ValueKey('recent-log')), findsOneWidget);
    expect(find.text('Recent imports and exports'), findsOneWidget);
    // Five rows at most; the newest (16 words) first.
    expect(find.text('Exported a CSV file'), findsNWidgets(3));
    expect(find.text('Sent to Anki'), findsNWidgets(2));
    expect(find.textContaining('16 words'), findsOneWidget);
    expect(find.textContaining('10 words'), findsNothing);
  });

  testWidgets('a word without a sound clip draws no waveform and no recording buttons',
      (tester) async {
    final controller = await _controller(tester);
    final book = controller.learning.book!;
    final word = VocabularyWord(
        word: 'engine',
        sentence: 'The engine runs.',
        language: 'en',
        added: DateTime(2026),
        at: const Duration(seconds: 3));
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(body: LineSoundStrip(controller: controller, word: word, book: book))));
    await tester.pump();
    await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 200)));
    await tester.pump();
    expect(find.byKey(const ValueKey('line-sound')), findsNothing);
    expect(find.text('Record yourself'), findsNothing);
  });

  group('the AI explanation panel', () {
    const answer = SentenceExplanation(
      translation: 'x',
      parts: [(text: 'Curiosity', role: 'subject', meaning: 'a', note: '')],
      grammar: ['one', 'two'],
      mistakes: [(wrong: 'is engine', right: 'is the engine', note: 'the')],
    );

    Future<void> open(WidgetTester tester, double width) async {
      tester.view.physicalSize = Size(width, 700);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      final controller = await _controller(tester);
      await tester.pumpWidget(MaterialApp(
        home: Scaffold(
          body: LineExplanationPanel(
            controller: controller,
            text: 'Curiosity is the engine.',
            at: Duration.zero,
            explain: ({bool fresh = false}) => Future.value(answer),
          ),
        ),
      ));
      await tester.pumpAndSettle();
    }

    testWidgets('wide: a rail of section icons with their names, scrolling to the part',
        (tester) async {
      await open(tester, 900);
      final rail = find.byKey(const ValueKey('section-rail'));
      expect(rail, findsOneWidget);
      expect(find.descendant(of: rail, matching: find.byType(IconButton)), findsNWidgets(3));
      expect(find.byTooltip('Common mistakes'), findsOneWidget);
      final before = tester.getTopLeft(find.text('Common mistakes').last).dy;
      await tester.tap(find.byTooltip('Common mistakes'));
      await tester.pumpAndSettle();
      final after = tester.getTopLeft(find.text('Common mistakes').last).dy;
      expect(after, lessThanOrEqualTo(before));
      expect(tester.takeException(), isNull);
    });

    testWidgets('narrow: one scroll, no rail', (tester) async {
      await open(tester, 420);
      expect(find.byKey(const ValueKey('section-rail')), findsNothing);
      expect(tester.takeException(), isNull);
    });
  });
}
