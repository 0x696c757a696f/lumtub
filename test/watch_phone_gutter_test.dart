import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/ui/comments_view.dart';
import 'package:lumtub/ui/common.dart';
import 'package:lumtub/ui/pages/watch_page.dart';
import 'package:lumtub/ui/subtitle_list_panel.dart';
import 'package:lumtub/ui/theme.dart';
import 'package:lumtub/ui/video_card.dart';
import 'package:material_ui/material_ui.dart';

import 'player_controls_test.dart' show FakePlayer;

void main() {
  /// Pumps a phone's watch page at [size] with [insets] from the system
  /// (a notch, the home indicator) and opens [tab].
  Future<void> watch(WidgetTester tester, Size size, EdgeInsets insets, String tab) async {
    debugTouchFirst = true;
    addTearDown(() => debugTouchFirst = null);
    // The test has no video output; the player's place is left empty.
    final errorBuilder = ErrorWidget.builder;
    ErrorWidget.builder = (_) => const SizedBox.expand();
    addTearDown(() => ErrorWidget.builder = errorBuilder);
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    tester.view.padding = FakeViewPadding(
        left: insets.left, top: insets.top, right: insets.right, bottom: insets.bottom);
    addTearDown(tester.view.reset);
    final controller = AppController()
      ..ready = true
      ..player = FakePlayer()
      ..playing = const VideoItem(
          id: 'dQw4w9WgXcQ',
          title: 'Title',
          channel: 'Channel',
          url: 'https://www.youtube.com/watch?v=dQw4w9WgXcQ')
      ..details = const VideoDetails(title: 'Title', channel: 'Channel', subtitles: [
        SubtitleOption(
            language: 'en',
            name: '',
            url: 'https://yt.example/api/timedtext?v=1&lang=en',
            kind: SubtitleKind.automatic),
      ]);
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(
            body: SafeArea(
                left: false,
                right: false,
                bottom: false,
                child: VideoActions(
                    controller: controller, child: WatchPage(controller: controller))))));
    await tester.pump();
    if (tab != 'Overview') await tester.tap(find.widgetWithText(Tab, tab));
    await tester.pumpAndSettle();
    while (tester.takeException() != null) {}
  }

  /// Every text and field under [of] keeps [left] and [right] from the
  /// screen's sides.
  void expectInside(WidgetTester tester, Finder of, double left, double right) {
    final width = tester.view.physicalSize.width;
    final boxes = find.descendant(
        of: of, matching: find.byWidgetPredicate((w) => w is RichText || w is TextField));
    expect(boxes, findsWidgets);
    for (final element in boxes.evaluate()) {
      final box = element.renderObject! as RenderBox;
      if (!box.hasSize || box.size.isEmpty) continue;
      final rect = box.localToGlobal(Offset.zero) & box.size;
      if (rect.bottom <= 0 || rect.top >= tester.view.physicalSize.height) continue;
      expect(rect.left, greaterThanOrEqualTo(left - 0.5), reason: '${element.widget}');
      expect(rect.right, lessThanOrEqualTo(width - right + 0.5), reason: '${element.widget}');
    }
  }

  testWidgets("a phone's comments keep the page's margin from the screen's sides", (tester) async {
    await watch(
        tester, const Size(412, 800), const EdgeInsets.only(top: 24, bottom: 34), 'Comments');
    expectInside(tester, find.byType(CommentsSection), AppStyle.pagePadding, AppStyle.pagePadding);
  });

  testWidgets('the subtitle list keeps a margin too', (tester) async {
    await watch(tester, const Size(412, 800), EdgeInsets.zero, 'Subtitles');
    expectInside(tester, find.byType(SubtitleList), AppStyle.pagePadding, AppStyle.pagePadding);
  });

  testWidgets('the tabs also keep clear of what the system takes at the sides, such as a notch',
      (tester) async {
    const insets = EdgeInsets.fromLTRB(30, 24, 30, 21);
    await watch(tester, const Size(500, 900), insets, 'Comments');
    expectInside(tester, find.byType(CommentsSection), AppStyle.pagePadding + insets.left,
        AppStyle.pagePadding + insets.right);
    await tester.tap(find.widgetWithText(Tab, 'Overview'));
    await tester.pumpAndSettle();
    expectInside(tester, find.byType(CustomScrollView).first, AppStyle.pagePadding + insets.left,
        AppStyle.pagePadding + insets.right);
  });
}
