import 'dart:io';

import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/l10n/l10n.dart';
import 'package:lumtub/skins/jsonc.dart';
import 'package:lumtub/skins/skin.dart';
import 'package:lumtub/skins/skin_library.dart';
import 'package:lumtub/ui/pages/skins_page.dart';
import 'package:lumtub/ui/skin_paint.dart';
import 'package:lumtub/ui/theme.dart';
import 'package:material_ui/material_ui.dart';

/// The Skins page shows every built-in skin at once. Moving the pointer
/// over it must not draw their pattern tiles again: drawn on every frame,
/// each a new GPU picture, they ran the graphics memory out.
void main() {
  setUpAll(loadTranslations);

  testWidgets('hovering skin cards draws no pattern tile again', (tester) async {
    Skin.formFactor = 'desktop';
    final skins = [
      for (final dir in Directory('skins').listSync().whereType<Directory>())
        if (File('${dir.path}/skin.jsonc').existsSync() && !dir.path.endsWith('template'))
          Skin.parse(decodeJsonc(File('${dir.path}/skin.jsonc').readAsStringSync()),
              folder: dir.path, builtIn: true),
    ]..sort((a, b) => a.id.compareTo(b.id));
    expect(skins.length, greaterThan(40));

    tester.view.physicalSize = const Size(2400, 4000);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.teal, Brightness.light),
      home: Scaffold(
        body: SingleChildScrollView(
          child: Wrap(spacing: 12, runSpacing: 12, children: [
            for (final skin in skins)
              SkinCard(skin: skin, name: skin.id, selected: false, note: skin.id, onTap: () {}),
          ]),
        ),
      ),
    ));
    await tester.pumpAndSettle();
    final drawn = skinTilesDrawn;
    expect(drawn, greaterThan(24), reason: 'the page holds more tiles than the old cache');

    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    await mouse.addPointer(location: Offset.zero);
    addTearDown(mouse.removePointer);
    for (final card in find.byType(SkinCard).evaluate().take(12)) {
      final box = card.renderObject! as RenderBox;
      await mouse.moveTo(box.localToGlobal(box.size.center(Offset.zero)));
      for (var i = 0; i < 10; i++) {
        await tester.pump(const Duration(milliseconds: 16));
      }
    }
    await mouse.moveTo(Offset.zero);
    await tester.pumpAndSettle();
    expect(skinTilesDrawn, drawn);
  });

  testWidgets('wheel and pointer over the Skins page record nothing again', (tester) async {
    Skin.formFactor = 'desktop';
    await tester.runAsync(SkinLibrary.instance.load);
    expect(SkinLibrary.instance.builtIn.length, greaterThan(40));
    final controller = AppController();
    addTearDown(controller.dispose);
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.teal, Brightness.light),
      home: Builder(
          builder: (context) => TextButton(
              onPressed: () => openSkins(context, controller), child: const Text('open'))),
    ));
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    expect(find.byType(SkinCard), findsWidgets);

    final mouse = TestPointer(7, PointerDeviceKind.mouse);
    var at = const Offset(640, 400);
    Future<void> moveTo(Offset to) => tester.sendEventToBinding(mouse.hover(at = to));
    await tester.sendEventToBinding(mouse.addPointer(location: at));
    addTearDown(() => tester.sendEventToBinding(mouse.removePointer()));
    Future<void> wheel(double dy, int notches) async {
      for (var i = 0; i < notches; i++) {
        await moveTo(at + Offset(i.isEven ? 37 : -37, 0));
        await tester.sendEventToBinding(mouse.scroll(Offset(0, dy)));
        for (var f = 0; f < 6; f++) {
          await tester.pump(const Duration(milliseconds: 16));
        }
      }
      await tester.pumpAndSettle();
    }

    // Once down the whole page and back, so every card has been drawn.
    await wheel(120, 60);
    await wheel(-120, 60);
    final tiles = skinTilesDrawn, surfaces = SurfacePainter.recordings;

    // As in the report: on and on up past the top, the pointer moving over
    // the cards, then down and up again.
    await wheel(-120, 30);
    for (var y = 120.0; y < 780; y += 40) {
      await moveTo(Offset(40 + y, y));
      await tester.pump(const Duration(milliseconds: 16));
      await tester.pump(const Duration(milliseconds: 16));
    }
    await wheel(120, 20);
    await wheel(-120, 30);
    expect(skinTilesDrawn, tiles);
    expect(SurfacePainter.recordings, surfaces);
  });
}
