import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/main.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/ui/common.dart' show debugTouchFirst;
import 'package:lumtub/ui/pages/watch_page.dart';
import 'package:lumtub/window_frame.dart';
import 'package:material_ui/material_ui.dart';
import 'package:media_kit/media_kit.dart' show Player;
import 'package:media_kit_video/media_kit_video.dart';

import 'player_controls_test.dart' show FakePlayer;

/// A video controller without libmpv: no picture, which full screen does not
/// need.
class _FakeVideoController implements VideoController {
  _FakeVideoController(this.player);

  @override
  final Player player;

  @override
  final notifier = ValueNotifier<PlatformVideoController?>(null);

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

const _video = VideoItem(
    id: 'dQw4w9WgXcQ',
    title: 'Video',
    channel: 'Channel',
    url: 'https://www.youtube.com/watch?v=dQw4w9WgXcQ');

const _upright = Size(430, 932);
const _sideways = Size(932, 430);

/// Every [Video], also the page's under an opaque full screen view.
final _videos = find.byType(Video, skipOffstage: false);

Future<void> _frames(WidgetTester tester) async {
  for (var i = 0; i < 40; i++) {
    await tester.pump(const Duration(milliseconds: 50));
  }
}

void main() {
  testWidgets('a second exit does not pop the page under the full screen view', (tester) async {
    final player = FakePlayer();
    addTearDown(player.close);
    final videoKey = GlobalKey<VideoState>();
    var pagePops = 0;
    await tester.pumpWidget(MaterialApp(
      home: PopScope(
        canPop: false,
        onPopInvokedWithResult: (didPop, _) => pagePops++,
        child: Video(
          key: videoKey,
          controller: _FakeVideoController(player),
          controls: null,
          onEnterFullscreen: () async {},
          onExitFullscreen: () async {},
        ),
      ),
    ));
    await tester.pump();
    final state = videoKey.currentState!;
    unawaited(state.enterFullscreen());
    await tester.pumpAndSettle();
    expect(_videos, findsNWidgets(2));

    unawaited(state.exitFullscreen());
    unawaited(state.exitFullscreen());
    await tester.pumpAndSettle();
    expect(_videos, findsOneWidget);
    expect(pagePops, 0, reason: 'only the full screen view was popped');
  });

  testWidgets('an exit closes what was opened over the full screen view', (tester) async {
    final player = FakePlayer();
    addTearDown(player.close);
    final videoKey = GlobalKey<VideoState>();
    await tester.pumpWidget(MaterialApp(
      home: Video(
        key: videoKey,
        controller: _FakeVideoController(player),
        controls: null,
        onEnterFullscreen: () async {},
        onExitFullscreen: () async {},
      ),
    ));
    await tester.pump();
    final state = videoKey.currentState!;
    unawaited(state.enterFullscreen());
    await tester.pumpAndSettle();
    final fullscreen = tester.element(_videos.last);
    unawaited(showDialog<void>(context: fullscreen, builder: (_) => const Text('panel')));
    await tester.pumpAndSettle();
    expect(find.text('panel'), findsOneWidget);

    unawaited(state.exitFullscreen());
    await tester.pumpAndSettle();
    expect(find.text('panel'), findsNothing);
    expect(_videos, findsOneWidget);
  });

  testWidgets('the full screen view\'s own player leaves full screen', (tester) async {
    final player = FakePlayer();
    addTearDown(player.close);
    final videoKey = GlobalKey<VideoState>();
    var exits = 0;
    await tester.pumpWidget(MaterialApp(
      home: Video(
        key: videoKey,
        controller: _FakeVideoController(player),
        controls: null,
        onEnterFullscreen: () async {},
        onExitFullscreen: () async => exits++,
      ),
    ));
    await tester.pump();
    unawaited(videoKey.currentState!.enterFullscreen());
    await tester.pumpAndSettle();
    expect(_videos, findsNWidgets(2));

    // The controls and keys in full screen hold the view's own state.
    final own = tester.state<VideoState>(_videos.last);
    expect(identical(own, videoKey.currentState), isFalse);
    expect(own.isFullscreen(), isTrue);
    unawaited(own.exitFullscreen());
    await tester.pumpAndSettle();
    expect(_videos, findsOneWidget);
    expect(exits, 1);
  });

  group('a phone turned sideways and back', () {
    late AppController controller;
    late FakePlayer player;

    setUp(() {
      debugTouchFirst = true;
      // A phone: the window has no frame and the shell's back handling is on.
      WindowFrame.debugSupported = false;
      controller = AppController();
      player = FakePlayer();
      controller
        ..player = player
        ..videoController = _FakeVideoController(player)
        ..ready = true;
    });

    tearDown(() async {
      debugTouchFirst = null;
      WindowFrame.debugSupported = null;
      await player.close();
    });

    Future<void> openVideo(WidgetTester tester) async {
      final messenger = tester.binding.defaultBinaryMessenger;
      messenger.setMockMethodCallHandler(SystemChannels.platform, (_) async => null);
      messenger.setMockMethodCallHandler(
          const MethodChannel('com.alexmercerind/media_kit_video'), (_) async => null);
      addTearDown(() {
        messenger.setMockMethodCallHandler(SystemChannels.platform, null);
        messenger.setMockMethodCallHandler(
            const MethodChannel('com.alexmercerind/media_kit_video'), null);
      });
      tester.view.physicalSize = _upright;
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpWidget(LumtubApp(controller: controller));
      await _frames(tester);
      controller.navigate(PageMode.history);
      await _frames(tester);
      controller.playing = _video;
      controller.notifyListeners();
      await player.playOrPause();
      await _frames(tester);
      expect(controller.onWatchPage, isTrue);
    }

    testWidgets('leaves full screen and stays on the watch page', (tester) async {
      await openVideo(tester);
      tester.view.physicalSize = _sideways;
      await tester.pump();
      await _frames(tester);
      expect(_videos, findsNWidgets(2), reason: 'turning sideways goes full screen');

      // Upright again: iOS reports the new size, then the safe area the
      // status bar takes back, before the first exit has run.
      tester.view.physicalSize = _upright;
      tester.view.padding = const FakeViewPadding(top: 47);
      await tester.pump();
      await _frames(tester);
      expect(_videos, findsOneWidget);
      expect(controller.onWatchPage, isTrue, reason: 'back did not go past the full screen view');
      expect(controller.mini, isFalse);
      expect(find.byType(WatchPage), findsOneWidget);
      expect(tester.takeException(), isNull);
      // The app disposes its controller with the tree, and the fake player
      // is closed by the test.
      controller.player = null;
    });

    testWidgets('the back arrow and turning upright together leave full screen once',
        (tester) async {
      await openVideo(tester);
      tester.view.physicalSize = _sideways;
      await tester.pump();
      await _frames(tester);
      final state = tester.state<VideoState>(_videos.first);

      unawaited(state.exitFullscreen());
      tester.view.physicalSize = _upright;
      await tester.pump();
      await _frames(tester);
      expect(_videos, findsOneWidget);
      expect(controller.onWatchPage, isTrue);
      expect(find.byType(WatchPage), findsOneWidget);
      expect(tester.takeException(), isNull);
      // The app disposes its controller with the tree, and the fake player
      // is closed by the test.
      controller.player = null;
    });
  });
}
