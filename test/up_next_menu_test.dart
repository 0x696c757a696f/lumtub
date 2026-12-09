import 'dart:async';
import 'dart:convert';

import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/app/video_list_loader.dart';
import 'package:lumtub/l10n/l10n.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/ui/pages/watch_page.dart';
import 'package:lumtub/ui/video_card.dart';
import 'package:lumtub/video_repository.dart';
import 'package:material_ui/material_ui.dart';

VideoItem _video(String id, String channel) => VideoItem(
    id: id.padRight(11, 'x'),
    title: 'Video $id',
    channel: 'Channel $channel',
    channelId: 'UC${channel.padRight(22, '0')}',
    url: 'https://www.youtube.com/watch?v=$id',
    duration: 600);

void main() {
  setUpAll(loadTranslations);

  final playing = _video('now', 'a');
  final upNext = [_video('up1', 'b'), _video('up2', 'c'), _video('up3', 'b'), _video('up4', 'd')];
  final related = [_video('rel1', 'b'), _video('rel2', 'e'), _video('rel3', 'f')];

  Future<AppController> open(WidgetTester tester) async {
    tester.view.physicalSize = const Size(500, 2400);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final controller = AppController()
      ..queue = [playing, ...upNext]
      ..playing = playing;
    addTearDown(controller.dispose);
    Stream<String> all() async* {
      for (final item in related) {
        yield jsonEncode({
          'id': item.id,
          'title': item.title,
          'channel': item.channel,
          'channel_id': item.channelId,
          'duration': item.duration,
        });
      }
    }

    controller.related = VideoListLoader(() => Listing(all), readAhead: false)
      // ignore: invalid_use_of_protected_member, invalid_use_of_visible_for_testing_member
      ..addListener(controller.notifyListeners)
      ..loadMore();
    await tester.pumpWidget(MaterialApp(
        home: Scaffold(
            body: VideoActions(
                controller: controller,
                child: ListenableBuilder(
                    listenable: controller, builder: (context, _) => upNextForTest(controller))))));
    await tester.pumpAndSettle();
    return controller;
  }

  Future<void> choose(WidgetTester tester, VideoItem item, String entry) async {
    await tester.tap(find.text(item.title), buttons: kSecondaryButton);
    await tester.pumpAndSettle();
    await tester.tap(find.text(entry).last);
    await tester.pumpAndSettle();
  }

  List<String> upNextIds(AppController c) => [for (final item in c.upNext) item.id];

  testWidgets('Play next and Add to play queue take a video out of Up next and Related',
      (tester) async {
    final controller = await open(tester);
    expect(find.text(related[1].title), findsOneWidget);

    await choose(tester, upNext[1], 'Play next');
    expect(controller.playQueue.items.map((v) => v.id), [upNext[1].id]);
    expect(upNextIds(controller), isNot(contains(upNext[1].id)));

    await choose(tester, related[1], 'Add to play queue');
    expect(controller.playQueue.items.map((v) => v.id), [upNext[1].id, related[1].id]);
    // Each now shows once, in the play queue.
    expect(find.text(upNext[1].title), findsOneWidget);
    expect(find.text(related[1].title), findsOneWidget);

    expect(upNextIds(controller), [upNext[0].id, upNext[2].id, upNext[3].id]);
  });

  testWidgets("Don't recommend this channel takes all its videos out of Up next and Related",
      (tester) async {
    final controller = await open(tester);
    expect(find.text(related[0].title), findsOneWidget);
    await choose(tester, upNext[0], "Don't recommend this channel");
    expect(upNextIds(controller), [upNext[1].id, upNext[3].id]);
    expect(find.text(upNext[0].title), findsNothing);
    expect(find.text(upNext[2].title), findsNothing);
    expect(find.text(related[0].title), findsNothing);
    expect(find.text(related[1].title), findsOneWidget);
  });

  testWidgets('Block this channel takes all its videos out of Up next and Related', (tester) async {
    final controller = await open(tester);
    await choose(tester, related[0], 'Block this channel');
    expect(upNextIds(controller), [upNext[1].id, upNext[3].id]);
    expect(find.text(upNext[2].title), findsNothing);
    expect(find.text(related[0].title), findsNothing);
    // The video playing stays, even when its own channel is blocked.
    controller.blockChannel(playing.channelRef!);
    expect(controller.queue.first.id, playing.id);
  });
}
