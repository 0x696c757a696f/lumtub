import 'dart:io';
import 'dart:math';

import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/l10n/l10n.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/skins/jsonc.dart';
import 'package:lumtub/skins/skin.dart';
import 'package:lumtub/ui/common.dart';
import 'package:lumtub/ui/reveal.dart';
import 'package:lumtub/ui/skin_paint.dart';
import 'package:lumtub/ui/smooth_wheel.dart';
import 'package:lumtub/ui/theme.dart';
import 'package:lumtub/ui/video_card.dart';
import 'package:material_ui/material_ui.dart';

/// Scrolling down the home feed on and on, as its pages keep coming, with
/// the pointer over the cards: what is kept stays bounded, and nothing is
/// drawn again for every frame.
void main() {
  setUpAll(loadTranslations);

  late Directory thumbnails;
  setUp(() => thumbnails = Directory.systemTemp.createTempSync('thumbs'));
  tearDown(() => thumbnails.deleteSync(recursive: true));

  for (final skinId in ['', 'softclub']) {
    testWidgets('a long scroll down the feed under ${skinId.isEmpty ? 'no skin' : skinId}',
        (tester) async {
      Skin.formFactor = 'desktop';
      final skin = skinId.isEmpty
          ? null
          : Skin.parse(decodeJsonc(File('skins/$skinId/skin.jsonc').readAsStringSync()),
              folder: 'skins/$skinId', builtIn: true);
      final picture = File('assets/app_icons/gold.png').readAsBytesSync();
      final random = Random(1);
      String id(int i) => 'v${i.toString().padLeft(10, '0')}';
      for (var i = 0; i < 200; i++) {
        File('${thumbnails.path}/${id(i)}.jpg').writeAsBytesSync(picture);
      }
      final words = ['Lorem', 'ipsum', 'Chopin', 'nocturne', 'review', 'Roma', '中文标题', 'ライブ'];
      VideoItem video(int i) => VideoItem(
            id: id(i % 400),
            title: List.generate(4 + random.nextInt(10), (_) => words[random.nextInt(8)]).join(' '),
            channel: 'Channel ${i % 37}',
            url: 'https://www.youtube.com/watch?v=${id(i % 400)}',
            duration: 60 + random.nextInt(3600),
            viewCount: random.nextInt(5000000),
            published: DateTime(2026, 11, 2).subtract(Duration(hours: random.nextInt(5000))),
          );
      final items = ValueNotifier([for (var i = 0; i < 24; i++) video(i)]);
      void more() {
        if (items.value.length >= 3000) return;
        items.value = [
          ...items.value,
          for (var i = items.value.length; i < items.value.length + 24; i++) video(i)
        ];
      }

      tester.view.physicalSize = const Size(1600, 1000);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpWidget(MaterialApp(
        theme: buildAppTheme(Colors.teal, skin?.brightness ?? Brightness.light, skin: skin),
        builder: (context, child) =>
            SmoothWheel(child: skin == null ? child! : SkinBackdrop(skin: skin, child: child!)),
        home: Scaffold(
          backgroundColor: Colors.transparent,
          body: NearEndListener(
            onNearEnd: more,
            child: ValueListenableBuilder(
              valueListenable: items,
              builder: (context, list, _) => CustomScrollView(slivers: [
                SliverReveal(
                    key: const ValueKey('feed'),
                    sliver: SliverVideoGrid(
                        items: list,
                        thumbnails: thumbnails,
                        onOpen: (_) {},
                        onRemove: (_) {},
                        removeLabel: 'Not interested',
                        reasons: {for (final v in list.take(50)) v.id: 'Popular this week'})),
              ]),
            ),
          ),
        ),
      ));
      await tester.pump();

      final mouse = TestPointer(9, PointerDeviceKind.mouse);
      var at = const Offset(800, 500);
      await tester.sendEventToBinding(mouse.addPointer(location: at));
      Future<void> notches(int count, double dy) async {
        for (var i = 0; i < count; i++) {
          at = Offset(200 + (i * 97) % 1200, 150 + (i * 53) % 700);
          await tester.sendEventToBinding(mouse.hover(at));
          await tester.sendEventToBinding(mouse.scroll(Offset(0, dy)));
          for (var f = 0; f < 4; f++) {
            await tester.pump(const Duration(milliseconds: 16));
          }
          // Lets the pictures on disk be read and decoded now and then.
          if (i % 25 == 0) {
            await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 5)));
          }
        }
      }

      await notches(300, 120);
      final tiles = skinTilesDrawn, surfaces = SurfacePainter.recordings;
      final cardsEarly = find.byType(VideoCard).evaluate().length;
      await notches(600, 120);
      await notches(200, -120);
      await notches(200, 120);
      await tester.pumpAndSettle();

      expect(items.value.length, greaterThan(600), reason: 'the feed kept loading');
      expect(tester.takeException(), isNull);
      expect(skinTilesDrawn, tiles, reason: 'no pattern tile drawn again');
      // Cards of new sizes (titles of one line or two) are recorded once.
      expect(SurfacePainter.recordings - surfaces, lessThan(20));
      expect(find.byType(VideoCard).evaluate().length, lessThan(cardsEarly * 2 + 20),
          reason: 'cards off screen are let go');
      final cache = PaintingBinding.instance.imageCache;
      expect(cache.currentSizeBytes, lessThanOrEqualTo(cache.maximumSizeBytes));
      expect(cache.currentSize, lessThanOrEqualTo(cache.maximumSize));
      await tester.sendEventToBinding(mouse.removePointer());
    });
  }
}
