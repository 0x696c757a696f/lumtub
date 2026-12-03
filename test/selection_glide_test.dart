import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/ui/chip_strip.dart';
import 'package:lumtub/ui/motion.dart';
import 'package:lumtub/ui/selection_glide.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  tearDown(() => Motion.reduced = false);

  group('between', () {
    const a = Rect.fromLTWH(0, 0, 40, 20);
    const b = Rect.fromLTWH(200, 0, 40, 20);

    test('starts and ends on the items', () {
      expect(SelectionGlide.between(a, b, 0), a);
      expect(SelectionGlide.between(a, b, 1), b);
    });

    test('the leading edge goes first, so the mark stretches and thins', () {
      final mid = SelectionGlide.between(a, b, 0.3);
      expect(mid.right - a.right, greaterThan(mid.left - a.left));
      expect(mid.width, greaterThan(a.width));
      expect(mid.height, lessThan(a.height));
      expect(mid.height, greaterThanOrEqualTo(a.height * 0.85 - 0.001));
      // Going back the other way, the other edge leads.
      final back = SelectionGlide.between(b, a, 0.3);
      expect(b.left - back.left, greaterThan(b.right - back.right));
    });

    test('a column moves along its height', () {
      const top = Rect.fromLTWH(0, 0, 56, 32);
      const low = Rect.fromLTWH(0, 300, 56, 32);
      final mid = SelectionGlide.between(top, low, 0.3);
      expect(mid.height, greaterThan(top.height));
      expect(mid.width, lessThan(top.width));
    });
  });

  Widget rail(int index) => MaterialApp(
        home: Scaffold(
          body: Row(children: [
            GlidingNavigation(
              selectedIndex: index,
              background: Colors.white,
              child: NavigationRail(
                backgroundColor: Colors.transparent,
                selectedIndex: index,
                destinations: const [
                  NavigationRailDestination(icon: Icon(Icons.home), label: Text('Home')),
                  NavigationRailDestination(icon: Icon(Icons.explore), label: Text('Explore')),
                  NavigationRailDestination(icon: Icon(Icons.history), label: Text('History')),
                ],
              ),
            ),
            const Expanded(child: SizedBox()),
          ]),
        ),
      );

  Rect indicator(WidgetTester tester, int i) =>
      tester.getRect(find.byType(NavigationIndicator).at(i));

  Rect? mark(WidgetTester tester) {
    final r = SelectionGlide.debugMarkOf(tester.element(find.byType(SelectionGlide)));
    if (r == null) return null;
    return r.shift(tester.getTopLeft(find.byType(SelectionGlide)));
  }

  testWidgets('the rail has one mark, which travels to the new page', (tester) async {
    await tester.pumpWidget(rail(0));
    await tester.pump();
    expect(mark(tester), indicator(tester, 0));
    await tester.pumpWidget(rail(2));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 120));
    final mid = mark(tester)!;
    expect(mid.top, greaterThan(indicator(tester, 0).top));
    expect(mid.bottom, lessThan(indicator(tester, 2).bottom));
    await tester.pumpAndSettle();
    expect(mark(tester), indicator(tester, 2));
    // The rail's own indicators are clear: the mark is the only one.
    expect(tester.widget<NavigationIndicator>(find.byType(NavigationIndicator).at(2)).color,
        Colors.transparent);
  });

  testWidgets('with animations reduced the mark moves at once', (tester) async {
    Motion.reduced = true;
    await tester.pumpWidget(rail(0));
    await tester.pump();
    await tester.pumpWidget(rail(2));
    await tester.pump();
    expect(mark(tester), indicator(tester, 2));
  });

  testWidgets('a chip strip label turns to its chosen colour as the mark arrives', (tester) async {
    var selected = 0;
    late StateSetter update;
    await tester.pumpWidget(MaterialApp(
      theme: ThemeData(
          chipTheme: ChipThemeData(
              labelStyle: TextStyle(
                  color: WidgetStateColor.resolveWith(
                      (s) => s.contains(WidgetState.selected) ? Colors.white : Colors.black)),
              selectedColor: Colors.black,
              backgroundColor: Colors.white,
              shape: const StadiumBorder())),
      home: Scaffold(
        body: StatefulBuilder(builder: (context, setState) {
          update = setState;
          return ChipStrip(
            choices: const [
              (label: 'One', icon: null),
              (label: 'Two', icon: null),
              (label: 'Three', icon: null),
            ],
            selected: selected,
            onSelected: (i) => setState(() => selected = i),
          );
        }),
      ),
    ));
    await tester.pump();
    Color? colour(String label) => tester
        .widget<ChoiceChip>(find.ancestor(of: find.text(label), matching: find.byType(ChoiceChip)))
        .labelStyle
        ?.color;
    expect(colour('One'), Colors.white);
    expect(colour('Three'), Colors.black);
    update(() => selected = 2);
    await tester.pump();
    await tester.pumpAndSettle();
    expect(colour('One'), Colors.black);
    expect(colour('Three'), Colors.white);
    expect(tester.takeException(), isNull);
  });
}
