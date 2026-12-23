import 'dart:io';

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/device.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/skins/jsonc.dart';
import 'package:lumtub/skins/skin.dart';
import 'package:lumtub/ui/app_icons.dart';
import 'package:lumtub/ui/theme.dart';
import 'package:lumtub/ui/tv/tv_grid.dart';
import 'package:lumtub/ui/tv/tv_layout.dart';
import 'package:lumtub/ui/tv/tv_nav.dart';
import 'package:lumtub/ui/tv/tv_press.dart';
import 'package:lumtub/ui/tv/tv_video_card.dart';
import 'package:material_ui/material_ui.dart';

const _item = VideoItem(id: 'abcdefghijk', title: '标题', channel: 'Channel', url: 'u');

void main() {
  Future<void> pumpCard(WidgetTester tester, VoidCallback onOpen) async {
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: Center(
          child: SizedBox(
            width: TvLayout.cardWidth,
            height: TvVideoCard.heightFor(TvLayout.cardWidth, TextScaler.noScaling),
            child: TvVideoCard(item: _item, onOpen: onOpen),
          ),
        ),
      ),
    ));
    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await tester.pump();
  }

  testWidgets('OK opens a card when it is let go, and the focused card is the one shown',
      (tester) async {
    var opened = 0;
    await pumpCard(tester, () => opened++);
    expect(tvFocusedVideo.value?.id, _item.id);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.select);
    await tester.pump();
    expect(opened, 0, reason: 'it waits to see whether OK is held');
    await tester.sendKeyUpEvent(LogicalKeyboardKey.select);
    await tester.pump();
    expect(opened, 1);
    expect(tester.takeException(), isNull);
  });

  testWidgets('OK held opens the menu instead of the video', (tester) async {
    var opened = 0;
    await pumpCard(tester, () => opened++);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.select);
    await tester.pump(TvLayout.holdForMenu + const Duration(milliseconds: 50));
    await tester.pumpAndSettle();
    expect(find.text('Copy link'), findsOneWidget);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.select);
    await tester.pump();
    expect(opened, 0);
  });

  testWidgets('a card sinks while OK is held and comes back when it is let go', (tester) async {
    await pumpCard(tester, () {});
    await tester.pumpAndSettle();
    double scale() => tester
        .widget<AnimatedScale>(
            find.descendant(of: find.byType(TvVideoCard), matching: find.byType(AnimatedScale)))
        .scale;
    expect(scale(), TvLayout.focusScale);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.select);
    await tester.pump();
    expect(scale(), 1);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.select);
    await tester.pump();
    expect(scale(), TvLayout.focusScale);
  });

  testWidgets('a page opens with the remote on what it shows, not on the buttons above it',
      (tester) async {
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: Column(children: [
          TextButton(onPressed: () {}, child: const Text('Shuffle')),
          SizedBox(
            width: TvLayout.cardWidth,
            height: TvVideoCard.heightFor(TvLayout.cardWidth, TextScaler.noScaling),
            child: TvVideoCard(item: _item, onOpen: () {}),
          ),
        ]),
      ),
    ));
    final nodes = FocusManager.instance.rootScope.traversalDescendants.toList();
    expect(Device.tvStart(nodes), isNot(nodes.first), reason: 'the button comes first in the tree');
    Device.tvStart(nodes)!.requestFocus();
    await tester.pump();
    expect(tvFocusedVideo.value?.id, _item.id);
    // Without any content the first control is where it starts.
    expect(Device.tvStart(nodes.take(1)), nodes.first);
    expect(Device.tvStart(const []), isNull);
  });

  test('a TV row holds as many whole cards as fit, at least the narrowest card wide', () {
    for (final width in [400.0, 600.0, 800.0, 1200.0]) {
      final layout = const TvGridDelegate(TextScaler.noScaling).getLayout(SliverConstraints(
        axisDirection: AxisDirection.down,
        growthDirection: GrowthDirection.forward,
        userScrollDirection: ScrollDirection.idle,
        scrollOffset: 0,
        precedingScrollExtent: 0,
        overlap: 0,
        remainingPaintExtent: 600,
        crossAxisExtent: width,
        crossAxisDirection: AxisDirection.right,
        viewportMainAxisExtent: 600,
        remainingCacheExtent: 600,
        cacheOrigin: 0,
      )) as SliverGridRegularTileLayout;
      expect(layout.childCrossAxisExtent, greaterThanOrEqualTo(TvLayout.cardWidth));
      expect(layout.childCrossAxisExtent, lessThan(TvLayout.cardWidth * 2 + TvLayout.gap));
    }
  });

  testWidgets('the side menu opens with names when it takes focus, at the chosen page',
      (tester) async {
    tester.view.physicalSize = const Size(960, 540);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    var chosen = '';
    final menu = FocusNode();
    addTearDown(menu.dispose);
    TvNavEntry entry(String label, {bool selected = false}) => TvNavEntry(
        icon: AppIcons.house,
        selectedIcon: AppIcons.houseFill,
        label: label,
        selected: selected,
        onSelect: () => chosen = label);
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: Stack(children: [
          TvNav(
            focusNode: menu,
            top: [entry('Search')],
            pages: [entry('Home'), entry('Explore', selected: true)],
            bottom: [entry('Settings')],
          ),
        ]),
      ),
    ));
    final panel = find.descendant(of: find.byType(TvNav), matching: find.byType(AnimatedContainer));
    // The panel runs on through the margin to the screen's edge.
    expect(tester.getSize(panel.first).width, TvLayout.navClosed + TvLayout.safeArea.left);
    menu.requestFocus();
    await tester.pumpAndSettle();
    expect(tester.getSize(panel.first).width, TvLayout.navOpen + TvLayout.safeArea.left);
    await tester.sendKeyEvent(LogicalKeyboardKey.select);
    await tester.pump();
    expect(chosen, 'Explore');
    expect(tester.takeException(), isNull);
  });

  testWidgets('up and down step through the menu and stop at its ends', (tester) async {
    tester.view.physicalSize = const Size(960, 540);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    var chosen = '';
    final menu = FocusNode();
    addTearDown(menu.dispose);
    TvNavEntry entry(String label, {bool selected = false}) => TvNavEntry(
        icon: AppIcons.house,
        selectedIcon: AppIcons.houseFill,
        label: label,
        selected: selected,
        onSelect: () => chosen = label);
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: Stack(children: [
          // A control of the page under the open menu, nearer to a row
          // than the next row is: the menu must not hand the focus to it.
          Positioned(
              left: 100,
              top: 40,
              child:
                  TextButton(onPressed: () => chosen = 'page', child: const Text('On the page'))),
          Padding(
            padding: TvLayout.safeArea,
            child: TvNav(
              focusNode: menu,
              top: [entry('Search')],
              pages: [entry('Home', selected: true), entry('Explore')],
              bottom: [entry('Settings')],
            ),
          ),
        ]),
      ),
    ));
    Future<String> press(LogicalKeyboardKey key) async {
      await tester.sendKeyEvent(key);
      await tester.pumpAndSettle();
      await tester.sendKeyEvent(LogicalKeyboardKey.select);
      await tester.pumpAndSettle();
      return chosen;
    }

    menu.requestFocus();
    await tester.pumpAndSettle();
    expect(await press(LogicalKeyboardKey.arrowUp), 'Search');
    expect(await press(LogicalKeyboardKey.arrowUp), 'Search', reason: 'it stops at the top');
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    expect(await press(LogicalKeyboardKey.arrowDown), 'Settings');
    expect(await press(LogicalKeyboardKey.arrowDown), 'Settings', reason: 'and at the bottom');
    expect(tester.takeException(), isNull);
  });

  testWidgets('a menu row sinks while OK is held', (tester) async {
    final menu = FocusNode();
    addTearDown(menu.dispose);
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: TvNav(
          focusNode: menu,
          top: const [],
          pages: [
            TvNavEntry(
                icon: AppIcons.house,
                selectedIcon: AppIcons.houseFill,
                label: 'Home',
                selected: true,
                onSelect: () {})
          ],
          bottom: const [],
        ),
      ),
    ));
    menu.requestFocus();
    await tester.pumpAndSettle();
    double scale() => tester
        .widget<AnimatedScale>(
            find.descendant(of: find.byType(TvPress), matching: find.byType(AnimatedScale)))
        .scale;
    expect(scale(), 1);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.select);
    await tester.pump();
    expect(scale(), TvLayout.pressScale);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.select);
    await tester.pump();
    expect(scale(), 1);
    // Held with no release seen, as when the press opened another page:
    // it comes back on its own.
    await tester.sendKeyDownEvent(LogicalKeyboardKey.select);
    await tester.pump();
    expect(scale(), TvLayout.pressScale);
    await tester.pump(TvLayout.pressShown);
    expect(scale(), 1);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.select);
  });

  // The focused row is filled with the skin's menu text colour, which some
  // skins make see-through or close to their side bar's: its words must
  // still read on that fill in every skin.
  final skins = Directory('skins')
      .listSync()
      .whereType<Directory>()
      .where((d) => File('${d.path}/skin.jsonc').existsSync() && !d.path.endsWith('template'));
  for (final dir in skins) {
    testWidgets('${dir.path}: the focused menu row reads on its fill', (tester) async {
      final skin = Skin.parse(decodeJsonc(File('${dir.path}/skin.jsonc').readAsStringSync()),
          folder: dir.path, builtIn: true);
      for (final mode in Brightness.values) {
        final side = skin.forBrightness(mode);
        final menu = FocusNode();
        await tester.pumpWidget(MaterialApp(
          theme: buildAppTheme(const Color(0xFF3366FF), side.brightness, skin: side),
          home: Scaffold(
            body: TvNav(
              focusNode: menu,
              top: const [],
              pages: [
                for (final (label, selected) in [('Home', true), ('Explore', false)])
                  TvNavEntry(
                      icon: AppIcons.house,
                      selectedIcon: AppIcons.houseFill,
                      label: label,
                      selected: selected,
                      onSelect: () {})
              ],
              bottom: const [],
            ),
          ),
        ));
        menu.requestFocus();
        await tester.pumpAndSettle();
        for (final label in ['Home', 'Explore']) {
          tester
              .widget<InkWell>(find.ancestor(of: find.text(label), matching: find.byType(InkWell)))
              .focusNode!
              .requestFocus();
          await tester.pumpAndSettle();
          final words = tester.widget<Text>(find.text(label)).style!.color!;
          final fill = tester
              .widget<Material>(
                  find.ancestor(of: find.text(label), matching: find.byType(Material)).first)
              .color!;
          expect(contrastRatio(words, Color.alphaBlend(fill, side.colors.page)),
              greaterThanOrEqualTo(4.5),
              reason: '${dir.path} ${mode.name} $label');
        }
        menu.dispose();
      }
    });
  }
}
