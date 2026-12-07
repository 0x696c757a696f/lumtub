import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/device.dart';
import 'package:lumtub/l10n/l10n.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/ui/common.dart';
import 'package:lumtub/ui/danmaku_panel.dart';
import 'package:lumtub/ui/learning_drawer.dart';
import 'package:lumtub/ui/player_controls.dart';
import 'package:lumtub/ui/subtitle_list_panel.dart';
import 'package:lumtub/ui/subtitle_style_panel.dart';
import 'package:lumtub/ui/theme.dart';
import 'package:material_ui/material_ui.dart';

import 'narrow_layout_sweep_test.dart' show collapsedLists, squeezedTexts;
import 'player_controls_test.dart' show FakePlayer;
import 'tooltip_finder.dart';

Future<void> _font(String family, String path) =>
    (FontLoader(family)..addFont(Future.value(ByteData.sublistView(File(path).readAsBytesSync()))))
        .load();

/// Every player panel on phones held either way, tablets and desktop
/// windows, in long languages: nothing overflows, no text stands on end,
/// and no list is squeezed to a sliver (the subtitle panel's, on an iPhone
/// held sideways, 2026-12-07).
void main() {
  setUpAll(() async {
    await loadTranslations();
    // The bundled faces, so text takes the room it takes in the app.
    for (final family in ['Inter', 'Roboto', 'Lumtub Quotes']) {
      await _font(family, 'assets/fonts/InterVariable.ttf');
    }
    await _font('Noto Sans CJK SC', 'assets/fonts/NotoSansSC-Regular.ttf');
    await _font('Phosphor', 'assets/fonts/phosphor/Phosphor-Regular.ttf');
    await _font('Phosphor Fill', 'assets/fonts/phosphor/Phosphor-Fill.ttf');
  });
  tearDown(() => setLanguage(AppLanguage.en));

  final screens = <(String, Size, EdgeInsets, bool)>[
    ('iPhone sideways', const Size(932, 430), const EdgeInsets.fromLTRB(59, 0, 59, 21), true),
    ('phone sideways', const Size(800, 360), EdgeInsets.zero, true),
    ('small phone sideways', const Size(667, 375), EdgeInsets.zero, true),
    ('phone', const Size(360, 640), const EdgeInsets.only(top: 24), true),
    ('tablet', const Size(1180, 820), EdgeInsets.zero, true),
    ('short window', const Size(900, 480), EdgeInsets.zero, false),
  ];
  final panels =
      <String, Future<void> Function(WidgetTester, BuildContext, AppController, FakePlayer)>{
    'subtitles': (t, c, a, p) => t.tap(byTooltip(tr('Subtitles')).first),
    'more settings': (t, c, a, p) => t.tap(byTooltip(tr('More settings')).first),
    'subtitle style': (t, c, a, p) async => unawaited(showSubtitleStylePanel(c, a)),
    'subtitle list': (t, c, a, p) async => unawaited(showSubtitleList(c, a, p)),
    'danmaku': (t, c, a, p) async => unawaited(showDanmakuPanel(c, a)),
    'learning': (t, c, a, p) async => unawaited(showLearningDrawer(c, a)),
  };

  for (final (screen, size, padding, touch) in screens) {
    for (final language in ['en', 'de', 'ru', 'fr', 'zh-Hans']) {
      testWidgets('player panels fit a $screen in $language', (tester) async {
        debugTouchFirst = touch;
        Device.debugMobile = touch;
        addTearDown(() {
          debugTouchFirst = null;
          Device.debugMobile = null;
        });
        await tester.runAsync(() => readLanguage(AppLanguage(language)));
        setLanguage(AppLanguage(language));
        tester.view.physicalSize = size;
        tester.view.devicePixelRatio = 1;
        tester.view.padding = FakeViewPadding(
            left: padding.left, top: padding.top, right: padding.right, bottom: padding.bottom);
        addTearDown(tester.view.reset);
        final problems = <String>[];
        for (final MapEntry(key: name, value: open) in panels.entries) {
          final controller = AppController();
          final player = FakePlayer();
          controller.player = player;
          controller.playing = const VideoItem(
              id: 'dQw4w9WgXcQ',
              title: 'Analizziamo la tavola',
              channel: 'Cerbero Podcast',
              url: 'https://www.youtube.com/watch?v=dQw4w9WgXcQ');
          controller.details = VideoDetails(title: 'A', channel: 'B', language: 'it', subtitles: [
            const SubtitleOption(
                language: 'it',
                name: '',
                url: 'https://yt.example/api/timedtext?v=1&lang=it',
                kind: SubtitleKind.automatic),
            for (final l in ['en', 'fr', 'de', 'ja', 'ko', 'es', 'pt', 'ru'])
              SubtitleOption(
                  language: l,
                  name: '',
                  url: 'https://yt.example/api/timedtext?v=1&lang=it&tlang=$l',
                  kind: SubtitleKind.translated),
          ]);
          await tester.pumpWidget(MaterialApp(
            theme: buildAppTheme(Colors.teal, Brightness.light, fontFamily: 'Inter'),
            home: Scaffold(
                body: ColoredBox(
                    color: Colors.black,
                    child: PlayerControls(player: player, state: null, controller: controller))),
          ));
          await tester.pump();
          await open(tester, tester.element(find.byType(PlayerControls)), controller, player);
          // Some panels animate for as long as they are open.
          for (var i = 0; i < 6; i++) {
            await tester.pump(const Duration(milliseconds: 150));
          }
          final error = tester.takeException();
          if (error != null) problems.add('$name: $error');
          problems.addAll([for (final text in squeezedTexts(tester)) '$name: $text']);
          problems.addAll([for (final list in collapsedLists(tester)) '$name: $list']);
          await tester.pumpWidget(const SizedBox());
          await player.close();
        }
        expect(problems.toSet().toList(), isEmpty);
      });
    }
  }
}
