import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/ui/edge_swipe_back.dart';
import 'package:material_ui/material_ui.dart';

/// Counts how often its state is made, so a test sees the page kept.
class _Page extends StatefulWidget {
  const _Page();

  static int made = 0;

  @override
  State<_Page> createState() => _PageState();
}

class _PageState extends State<_Page> {
  @override
  void initState() {
    super.initState();
    _Page.made++;
  }

  @override
  Widget build(BuildContext context) => const SizedBox.expand(key: ValueKey('page'));
}

void main() {
  var backs = 0;
  var follows = true;

  Future<void> show(WidgetTester tester, {bool canGoBack = true}) async {
    backs = 0;
    await tester.pumpWidget(MaterialApp(
      home: EdgeSwipeBack(
          enabled: true,
          canGoBack: () => canGoBack,
          onBack: () => backs++,
          follows: () => follows,
          child: const _Page()),
    ));
  }

  /// Where the page is drawn now, from the left.
  double pageLeft(WidgetTester tester) => tester.getTopLeft(find.byKey(const ValueKey('page'))).dx;

  setUp(() {
    follows = true;
    _Page.made = 0;
  });

  Future<int> swipe(WidgetTester tester,
      {required Offset from, required double by, bool canGoBack = true}) async {
    await show(tester, canGoBack: canGoBack);
    // Slow, so only the distance decides.
    await tester.timedDragFrom(from, Offset(by, 0), const Duration(seconds: 1));
    await tester.pumpAndSettle();
    return backs;
  }

  testWidgets('a long swipe from the left edge goes back', (tester) async {
    expect(await swipe(tester, from: const Offset(5, 300), by: 500), 1);
  });

  testWidgets('a short or mid-screen swipe does not', (tester) async {
    expect(await swipe(tester, from: const Offset(5, 300), by: 40), 0);
    expect(await swipe(tester, from: const Offset(200, 300), by: 500), 0);
  });

  testWidgets('nothing to go back to: nothing happens', (tester) async {
    expect(await swipe(tester, from: const Offset(5, 300), by: 500, canGoBack: false), 0);
  });

  testWidgets('the page follows the finger and is back in place as it goes back', (tester) async {
    await show(tester);
    final finger = await tester.startGesture(const Offset(5, 300));
    for (var i = 0; i < 10; i++) {
      await finger.moveBy(const Offset(40, 0));
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(pageLeft(tester), greaterThan(300));
    await finger.up();
    // No animation to wait for: in place in the very next frame.
    await tester.pump();
    expect(backs, 1);
    expect(pageLeft(tester), 0);
  });

  testWidgets('where a video shows, the page stays put and an arrow comes in', (tester) async {
    follows = false;
    await show(tester);
    final finger = await tester.startGesture(const Offset(5, 300));
    for (var i = 0; i < 10; i++) {
      await finger.moveBy(const Offset(40, 0));
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(pageLeft(tester), 0);
    final arrow = find.byType(Icon);
    expect(arrow, findsOneWidget);
    expect(tester.getCenter(arrow).dy, closeTo(300, 1));
    await finger.up();
    await tester.pump();
    expect(backs, 1);
    expect(find.byType(Icon), findsNothing, reason: 'the arrow goes with the finger');
    expect(pageLeft(tester), 0);
  });

  testWidgets('switching between the two keeps the page', (tester) async {
    await show(tester);
    await tester.timedDragFrom(
        const Offset(5, 300), const Offset(40, 0), const Duration(seconds: 1));
    await tester.pumpAndSettle();
    follows = false;
    await tester.timedDragFrom(
        const Offset(5, 300), const Offset(40, 0), const Duration(seconds: 1));
    await tester.pumpAndSettle();
    expect(_Page.made, 1);
    expect(backs, 0);
  });
}
