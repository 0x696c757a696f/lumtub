import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/ui/comments_view.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('posts the text and clears the field once it went through', (tester) async {
    final sent = <String>[];
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(
            body: CommentComposer(
                hint: 'Add a comment…',
                onSubmit: (text) async {
                  sent.add(text);
                  return true;
                }))));
    final send = find.widgetWithText(FilledButton, 'Publish');
    expect(tester.widget<FilledButton>(send).onPressed, isNull);
    await tester.enterText(find.byType(TextField), '  第一条  ');
    await tester.pump();
    await tester.tap(send);
    await tester.pump();
    expect(sent, ['第一条']);
    expect(find.text('  第一条  '), findsNothing);
  });
  testWidgets('long button labels fit a narrow panel', (tester) async {
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(
            body: Align(
                alignment: Alignment.topLeft,
                child: SizedBox(
                    width: 200,
                    child: CommentComposer(
                      hint: 'Add a reply…',
                      onSubmit: (_) async => true,
                      onCancel: () {},
                      thanksFor: 'x',
                    ))))));
    expect(tester.takeException(), isNull);
  });

  testWidgets('a failed post keeps the text and offers to try again', (tester) async {
    var answers = [false, true];
    final sent = <String>[];
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(
            body: CommentComposer(
                hint: 'Add a reply…',
                onSubmit: (text) async {
                  sent.add(text);
                  final ok = answers.first;
                  answers = answers.sublist(1);
                  return ok;
                }))));
    await tester.enterText(find.byType(TextField), 'They are birches.');
    await tester.pump();
    await tester.tap(find.widgetWithText(FilledButton, 'Publish'));
    await tester.pump();
    expect(find.text('They are birches.'), findsOneWidget);
    expect(find.text("Couldn't post"), findsOneWidget);
    expect(find.widgetWithText(FilledButton, 'Retry'), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'They are white birches.');
    await tester.pump();
    expect(find.text("Couldn't post"), findsNothing, reason: 'the note was about the old text');
    expect(find.widgetWithText(FilledButton, 'Publish'), findsOneWidget);
    await tester.enterText(find.byType(TextField), 'They are birches.');
    await tester.pump();

    await tester.tap(find.widgetWithText(FilledButton, 'Retry'));
    await tester.pump();
    expect(sent, ['They are birches.', 'They are birches.']);
    expect(find.text("Couldn't post"), findsNothing);
    expect(find.text('They are birches.'), findsNothing);
  });
}
