import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/ui/motion.dart';
import 'package:lumtub/ui/reflow.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  tearDown(() => Motion.reduced = false);

  Widget list(List<String> ids) => MaterialApp(
        home: CustomScrollView(slivers: [
          ReflowArea(
            change: ReflowArea.of(ids, null),
            child: SliverList(
              delegate: SliverChildBuilderDelegate(
                (context, i) => ReflowItem(
                  key: ValueKey(ids[i]),
                  id: ids[i],
                  child: SizedBox(height: 50, child: Text(ids[i])),
                ),
                childCount: ids.length,
              ),
            ),
          ),
        ]),
      );

  double top(WidgetTester tester, String id) => tester.getTopLeft(find.text(id)).dy;

  testWidgets('removing an item lets the ones after it slide up', (tester) async {
    await tester.pumpWidget(list(['a', 'b', 'c', 'd']));
    expect(top(tester, 'c'), 100);
    await tester.pumpWidget(list(['a', 'c', 'd']));
    await tester.pump();
    // Still where it was, then on its way to 50.
    expect(top(tester, 'c'), closeTo(100, 1));
    await tester.pump(const Duration(milliseconds: 160));
    expect(top(tester, 'c'), inExclusiveRange(50, 100));
    await tester.pumpAndSettle();
    expect(top(tester, 'c'), 50);
    expect(top(tester, 'a'), 0);
  });

  testWidgets('a new item fades in once the others are half way', (tester) async {
    await tester.pumpWidget(list(['a', 'c']));
    await tester.pumpWidget(list(['a', 'b', 'c']));
    await tester.pump();
    final fade = tester
        .widget<Opacity>(find.ancestor(of: find.text('b'), matching: find.byType(Opacity)).first);
    expect(fade.opacity, 0);
    await tester.pumpAndSettle();
    expect(
        tester
            .widget<Opacity>(
                find.ancestor(of: find.text('b'), matching: find.byType(Opacity)).first)
            .opacity,
        1);
  });

  testWidgets('scrolling moves nothing by itself, and reduced motion jumps', (tester) async {
    Motion.reduced = true;
    await tester.pumpWidget(list(['a', 'b', 'c', 'd']));
    await tester.pumpWidget(list(['a', 'c', 'd']));
    await tester.pump();
    expect(top(tester, 'c'), 50);
  });
}
