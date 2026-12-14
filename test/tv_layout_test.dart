import 'dart:io';

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/skins/jsonc.dart';
import 'package:lumtub/skins/skin.dart';
import 'package:lumtub/ui/app_icons.dart';
import 'package:lumtub/ui/theme.dart';
import 'package:lumtub/ui/tv/tv_grid.dart';
import 'package:lumtub/ui/tv/tv_layout.dart';
import 'package:lumtub/ui/tv/tv_nav.dart';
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
    expect(tester.getSize(panel.first).width, TvLayout.navClosed);
    menu.requestFocus();
    await tester.pumpAndSettle();
    expect(tester.getSize(panel.first).width, TvLayout.navOpen);
    await tester.sendKeyEvent(LogicalKeyboardKey.select);
    await tester.pump();
    expect(chosen, 'Explore');
    expect(tester.takeException(), isNull);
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
