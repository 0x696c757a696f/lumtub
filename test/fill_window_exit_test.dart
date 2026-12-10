import 'dart:async';

import 'package:flutter/gestures.dart' show kSecondaryButton;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/main.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/ui/common.dart' show debugTouchFirst;
import 'package:lumtub/ui/fill_window.dart';
import 'package:lumtub/ui/theater_mode.dart';
import 'package:lumtub/window_frame.dart';
import 'package:material_ui/material_ui.dart';
import 'package:media_kit/media_kit.dart' show Player;
import 'package:media_kit_video/media_kit_video.dart';

import 'player_controls_test.dart' show FakePlayer;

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

final _videos = find.byType(Video, skipOffstage: false);

Future<void> _frames(WidgetTester tester) async {
  for (var i = 0; i < 40; i++) {
    await tester.pump(const Duration(milliseconds: 50));
  }
}

void main() {
  late AppController controller;
  late FakePlayer player;

  setUp(() {
    debugTouchFirst = false;
    WindowFrame.debugSupported = true;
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
    fillingWindow.value = false;
    await player.close();
  });

  Future<void> openVideo(WidgetTester tester) async {
    final messenger = tester.binding.defaultBinaryMessenger;
    for (final channel in const [
      SystemChannels.platform,
      MethodChannel('com.alexmercerind/media_kit_video'),
      MethodChannel('lumtub/window_frame'),
    ]) {
      messenger.setMockMethodCallHandler(channel, (_) async => null);
      addTearDown(() => messenger.setMockMethodCallHandler(channel, null));
    }
    tester.view.physicalSize = const Size(1400, 900);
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

  testWidgets('the fill button leaves fill window', (tester) async {
    await openVideo(tester);
    unawaited(toggleFillWindow(tester.state<VideoState>(_videos.first)));
    await _frames(tester);
    expect(_videos, findsNWidgets(2));
    expect(fillingWindow.value, isTrue);

    final own = tester.state<VideoState>(_videos.last);
    unawaited(toggleFillWindow(own));
    await _frames(tester);
    expect(_videos, findsOneWidget);
    expect(fillingWindow.value, isFalse);
    controller.player = null;
  });

  testWidgets('W leaves fill window', (tester) async {
    await openVideo(tester);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyW);
    await _frames(tester);
    expect(_videos, findsNWidgets(2), reason: 'W fills the window');
    await tester.sendKeyEvent(LogicalKeyboardKey.keyW);
    await _frames(tester);
    expect(_videos, findsOneWidget);
    controller.player = null;
  });

  testWidgets('right click leaves fill window', (tester) async {
    await openVideo(tester);
    final center = tester.getCenter(_videos.first);
    await tester.tapAt(center, buttons: kSecondaryButton);
    await _frames(tester);
    expect(_videos, findsNWidgets(2), reason: 'right click fills the window');
    await tester.tapAt(tester.getCenter(_videos.last), buttons: kSecondaryButton);
    await _frames(tester);
    expect(_videos, findsOneWidget);
    controller.player = null;
  });
}
