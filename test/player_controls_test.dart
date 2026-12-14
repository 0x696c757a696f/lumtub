import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/device.dart';
import 'package:lumtub/l10n/l10n.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/player_settings.dart';
import 'package:lumtub/small_player_swipe.dart';
import 'package:lumtub/ui/app_icons.dart';
import 'package:lumtub/ui/common.dart';
import 'package:lumtub/ui/learning_drawer.dart';
import 'package:lumtub/ui/lights_off.dart';
import 'package:lumtub/ui/pip_view.dart';
import 'package:lumtub/ui/player_controls.dart';
import 'package:lumtub/ui/player_shortcuts.dart';
import 'package:lumtub/ui/theme.dart';
import 'package:lumtub/wheel_gesture.dart';
import 'package:lumtub/widgets/video_progress_bar.dart';
import 'package:material_ui/material_ui.dart';
import 'package:media_kit/media_kit.dart';

import 'tooltip_finder.dart';

/// A player without libmpv: state changes are pushed through the streams
/// the controls listen to.
class FakePlayer implements Player {
  FakePlayer() {
    stream = PlayerStream(
      const Stream.empty(),
      _playing.stream,
      _completed.stream,
      _position.stream,
      const Stream.empty(),
      _volume.stream,
      _rate.stream,
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
      const Stream.empty(),
    );
  }

  final _playing = StreamController<bool>.broadcast();
  final _completed = StreamController<bool>.broadcast();
  final _position = StreamController<Duration>.broadcast();
  final _volume = StreamController<double>.broadcast();
  final _rate = StreamController<double>.broadcast();

  @override
  PlayerState state = const PlayerState(
      duration: Duration(minutes: 10), position: Duration(minutes: 1), height: 1080, width: 1920);

  @override
  late final PlayerStream stream;

  final seeks = <Duration>[];

  @override
  PlatformPlayer? get platform => null;

  @override
  Future<void> playOrPause() async {
    state = state.copyWith(playing: !state.playing);
    _playing.add(state.playing);
  }

  @override
  Future<void> pause() async {
    state = state.copyWith(playing: false);
    _playing.add(false);
  }

  /// Unloads the video, as libmpv's stop does.
  @override
  Future<void> stop({bool open = false}) async {
    state = state.copyWith(playing: false);
    _playing.add(false);
  }

  @override
  Future<void> seek(Duration duration) async {
    seeks.add(duration);
    state = state.copyWith(position: duration);
    _position.add(duration);
  }

  @override
  Future<void> setRate(double rate) async {
    state = state.copyWith(rate: rate);
    _rate.add(rate);
  }

  @override
  Future<void> setVolume(double volume) async {
    state = state.copyWith(volume: volume);
    _volume.add(volume);
  }

  /// Ends the streams once a test is over.
  Future<void> close() async {
    await Future.wait(
        [_playing.close(), _completed.close(), _position.close(), _volume.close(), _rate.close()]);
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

void main() {
  late AppController controller;
  late FakePlayer player;

  setUpAll(loadTranslations);

  setUp(() {
    controller = AppController();
    player = FakePlayer();
    controller.player = player;
    controller.playing = const VideoItem(
        id: 'dQw4w9WgXcQ',
        title: '测试视频标题',
        channel: 'Channel',
        url: 'https://www.youtube.com/watch?v=dQw4w9WgXcQ');
  });

  tearDown(() => player.close());

  Future<void> pump(WidgetTester tester) async {
    tester.view.physicalSize = const Size(960, 540);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.red, Brightness.light),
      home: Scaffold(
          body: ColoredBox(
              color: Colors.black,
              child: PlayerControls(player: player, state: null, controller: controller))),
    ));
    await tester.pump();
  }

  testWidgets('shows the title, time and the bottom bar', (tester) async {
    await pump(tester);
    expect(find.text('测试视频标题'), findsOneWidget);
    expect(find.text('1:00 / 10:00'), findsOneWidget);
    expect(find.text('1X'), findsOneWidget, reason: 'Speed');
    expect(find.text('1080P'), findsOneWidget, reason: 'Quality');
    expect(find.byIcon(AppIcons.cornersOut), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets(
      "a phone's small player has play in its one-row bar, as phone video apps do, and nothing in the middle",
      (tester) async {
    debugTouchFirst = true;
    addTearDown(() => debugTouchFirst = null);
    tester.view.physicalSize = const Size(412, 232);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.red, Brightness.light),
      home: Scaffold(
          body: ColoredBox(
              color: Colors.black,
              child: PlayerControls(player: player, state: null, controller: controller))),
    ));
    await tester.pump();
    expect(byTooltip('Previous video'), findsNothing);
    final time = tester.getCenter(find.text('1:00 / 10:00'));
    final play = tester.getCenter(find.byType(AnimatedIcon).hitTestable().first);
    expect((play.dy - time.dy).abs(), lessThan(4), reason: 'Play sits in the same row as the time');
    expect(play.dx, lessThan(time.dx));
    expect(tester.getCenter(find.byType(VideoProgressBar)).dy, closeTo(time.dy, 8));
    expect(tester.takeException(), isNull);
  });

  for (final size in [const Size(932, 430), const Size(800, 360), const Size(1280, 720)]) {
    testWidgets('subtitles rise above the whole bottom bar at $size', (tester) async {
      debugTouchFirst = size.width < 1000;
      addTearDown(() => debugTouchFirst = null);
      tester.view.physicalSize = size;
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpWidget(MaterialApp(
        theme: buildAppTheme(Colors.red, Brightness.light),
        home: Scaffold(
            body: ColoredBox(
                color: Colors.black,
                child: PlayerControls(player: player, state: null, controller: controller))),
      ));
      await tester.pumpAndSettle();
      final bar = tester.getRect(find.byType(VideoProgressBar));
      expect(controller.subtitleLift, greaterThan(0));
      // mpv's subtitle bottom, raised by the lift, is above the seek bar.
      final subtitleBottom = size.height * (1 - controller.subtitleLift / 100);
      expect(subtitleBottom, lessThanOrEqualTo(bar.top + 1));
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('the handle on the edge opens the learning drawer', (tester) async {
    await pump(tester);
    await tester.tap(find.byType(LearningDrawerHandle));
    await tester.pumpAndSettle();
    expect(find.byType(LearningDrawer), findsOneWidget);
    expect(find.text('Study this video'), findsOneWidget);
    expect(find.text('Loop this line', skipOffstage: false), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('turning learning mode off takes the handle off the edge at once', (tester) async {
    await pump(tester);
    expect(find.byIcon(AppIcons.graduationCap), findsOneWidget);
    await controller.savePreferences(controller.preferences.copyWith(learningMode: false));
    await tester.pump();
    expect(find.byIcon(AppIcons.graduationCap), findsNothing);
    await controller.savePreferences(controller.preferences.copyWith(learningMode: true));
    await tester.pump();
    expect(find.byIcon(AppIcons.graduationCap), findsOneWidget);
    await tester.pump(const Duration(seconds: 10));
  });

  testWidgets('a locked study shows what the learning pack puts there, and line tools stay',
      (tester) async {
    studyUnlocked = (_) => false;
    studyLockedView = (context, c) => const Text('buy it');
    addTearDown(() {
      studyUnlocked = null;
      studyLockedView = null;
    });
    await pump(tester);
    await tester.tap(find.byType(LearningDrawerHandle));
    await tester.pumpAndSettle();
    expect(find.text('buy it'), findsOneWidget);
    expect(find.text('Start studying'), findsNothing);
    expect(find.text('Loop this line', skipOffstage: false), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('the top bar: back and home, then the switches', (tester) async {
    await pump(tester);
    for (final tip in ['Back', 'Home', 'Cast', 'Picture in picture', 'More settings']) {
      expect(byTooltip(tip), findsOneWidget, reason: tip);
    }
    expect(tester.takeException(), isNull);
  });

  testWidgets('the picture-in-picture buttons play, seek and show the way back', (tester) async {
    tester.view.physicalSize = const Size(498, 280);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.red, Brightness.light),
      home: Scaffold(
          body: ColoredBox(
              color: Colors.black, child: PipControls(controller: controller, player: player))),
    ));
    await tester.pump();
    expect(find.text('测试视频标题'), findsOneWidget);
    expect(byTooltip('Leave picture in picture'), findsOneWidget);
    expect(byTooltip('Home'), findsNothing);
    await tester.tap(byTooltip('Play (Space)'));
    await tester.pump();
    expect(player.state.playing, isTrue);
    await tester.tap(find.byIcon(AppIcons.pauseCircle));
    await tester.pump();
    expect(player.state.playing, isFalse);
    expect(tester.takeException(), isNull);
  });

  testWidgets('the subtitle panel puts the first and second subtitle side by side', (tester) async {
    // In simplified Chinese, so the interface's language and Windows'
    // (English here) are two.
    setLanguage(AppLanguage.zhHans);
    addTearDown(() => setLanguage(AppLanguage.en));
    controller.details = const VideoDetails(title: '测试视频标题', channel: '频道', subtitles: [
      SubtitleOption(
          language: 'en', name: 'English', url: 'https://yt.example/api/timedtext?v=1&lang=en'),
      SubtitleOption(
          language: 'ja',
          name: '',
          url: 'https://yt.example/api/timedtext?v=1&lang=ja',
          kind: SubtitleKind.automatic),
      SubtitleOption(
          language: 'fr',
          name: '',
          url: 'https://yt.example/api/timedtext?v=1&lang=en&tlang=fr',
          kind: SubtitleKind.translated),
    ]);
    controller.settings = controller.settings.copyWith(subtitleLanguage: SubtitleLanguage.zh);
    tester.view.physicalSize = const Size(1280, 720);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.red, Brightness.light),
      home: Scaffold(
          body: ColoredBox(
              color: Colors.black,
              child: PlayerControls(player: player, state: null, controller: controller))),
    ));
    await tester.pump();
    await tester.tap(byTooltip('字幕'));
    await tester.pumpAndSettle();
    expect(find.text('第一字幕'), findsOneWidget);
    expect(find.text('第二字幕（上方）'), findsOneWidget);
    // The automatic Japanese is the video's own language, first on each
    // side; then the interface's language and Windows' (English here),
    // the video's own English subtitle standing for it.
    expect(find.text('原语言：日语（自动生成）'), findsNWidgets(2));
    expect(find.text('界面语言：中文（简体）（YouTube 翻译）'), findsNWidgets(2));
    expect(find.textContaining('系统语言：'), findsNWidgets(2));
    expect(find.text('视频自带'), findsNothing);
    expect(find.text('自动生成'), findsNothing);
    // YouTube's translations wait behind a button on each side.
    expect(find.textContaining('法语'), findsNothing);
    await tester.tap(find.textContaining('更多语言').first);
    await tester.pump();
    expect(find.text('YouTube 自动翻译'), findsNWidgets(2));
    expect(find.byIcon(AppIcons.check), findsNWidgets(2), reason: 'both sides start off');
    await tester.tap(byTooltip('关闭'));
    await tester.pumpAndSettle();
    expect(find.text('第一字幕'), findsNothing);
    expect(tester.takeException(), isNull);
  });

  testWidgets(
      'a phone held sideways shows the subtitle list, without the learning switches, '
      'and the search survives the keyboard', (tester) async {
    debugTouchFirst = true;
    Device.debugMobile = true;
    addTearDown(() {
      debugTouchFirst = null;
      Device.debugMobile = null;
    });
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
    tester.view.physicalSize = const Size(932, 430);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.red, Brightness.light),
      home: Scaffold(
          body: ColoredBox(
              color: Colors.black,
              child: PlayerControls(player: player, state: null, controller: controller))),
    ));
    await tester.pump();
    await tester.tap(byTooltip('Subtitles'));
    await tester.pumpAndSettle();
    expect(find.text('Close').hitTestable(), findsOneWidget, reason: 'the list has room');
    expect(tester.getSize(find.byType(ListView).last).height, greaterThan(200));
    for (final learning in ['Language learning', 'Pause after each line', 'Blur the translation']) {
      expect(find.text(learning), findsNothing, reason: learning);
    }
    await tester.enterText(find.byType(TextField), 'fr');
    await tester.pump();
    // The keyboard takes half the height away.
    tester.view.viewInsets = const FakeViewPadding(bottom: 215);
    addTearDown(tester.view.resetViewInsets);
    await tester.pumpAndSettle();
    expect(find.widgetWithText(TextField, 'fr'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('字幕列表 opens from 更多设置 and asks for a subtitle first', (tester) async {
    await pump(tester);
    await tester.tap(byTooltip('More settings'));
    await tester.pumpAndSettle();
    await tester.scrollUntilVisible(find.text('Subtitle list'), 200,
        scrollable: find.byType(Scrollable).last);
    await tester.ensureVisible(find.text('Subtitle list'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Subtitle list'));
    await tester.pumpAndSettle();
    expect(find.text('Turn on a subtitle first'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('the speed menu uses the speeds from settings', (tester) async {
    await pump(tester);
    await tester.tap(find.text('1X'));
    await tester.pumpAndSettle();
    for (final speed in ['0.5X', '0.75X', '1.25X', '1.5X', '1.75X', '2X', '3X']) {
      expect(find.text(speed), findsOneWidget);
    }
    await tester.tap(find.text('1.5X'));
    await tester.pumpAndSettle();
    expect(player.state.rate, 1.5);
    expect(find.text('1.5X'), findsOneWidget);
  });

  testWidgets('the fit choice in 更多设置 changes the picture fit', (tester) async {
    await pump(tester);
    await tester.tap(byTooltip('More settings'));
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.text('16:9'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('16:9'));
    await tester.pumpAndSettle();
    expect(videoFit.value, VideoFit.ratio16x9);
    videoFit.value = VideoFit.contain;
  });

  testWidgets('clicking the progress bar seeks', (tester) async {
    await pump(tester);
    final bar = tester.getRect(find.byType(VideoProgressBar));
    await tester.tapAt(Offset(bar.left + bar.width / 2, bar.center.dy));
    await tester.pump();
    expect(player.seeks.single.inSeconds, closeTo(300, 2));
  });

  testWidgets('a mouse click on the picture pauses and another plays again', (tester) async {
    await pump(tester);
    final before = player.state.playing;
    final center = tester.getCenter(find.byType(PlayerControls));
    await tester.tapAt(center, kind: PointerDeviceKind.mouse);
    await tester.pump(const Duration(milliseconds: 400));
    expect(player.state.playing, !before);
    await tester.tapAt(center, kind: PointerDeviceKind.mouse);
    await tester.pump(const Duration(milliseconds: 400));
    expect(player.state.playing, before);
  });

  testWidgets(
      'a control reached with the keyboard has focus and a name, Enter activates it and Space still plays or pauses',
      (tester) async {
    final semantics = tester.ensureSemantics();
    await pump(tester);
    expect(find.bySemanticsLabel('Play (Space)'), findsWidgets);
    final ring =
        find.descendant(of: byTooltip('Play (Space)'), matching: find.byType(AnimatedContainer));
    expect(ring, findsOneWidget);
    var focused = false;
    for (var i = 0; i < 40 && !focused; i++) {
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.pump();
      focused = Focus.of(tester.element(ring)).hasFocus;
    }
    expect(focused, isTrue);
    expect((tester.widget<AnimatedContainer>(ring).decoration! as BoxDecoration).border, isNotNull);
    final before = player.state.playing;
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pump();
    expect(player.state.playing, !before);
    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    await tester.pump();
    expect(player.state.playing, before);
    semantics.dispose();
  });

  testWidgets(
      'a TV remote plays with OK, seeks with left and right and walks the bar with the arrows',
      (tester) async {
    Device.tv = true;
    addTearDown(() => Device.tv = false);
    await pump(tester);
    final player0 = FocusManager.instance.primaryFocus;
    final before = player.state.playing;
    await tester.sendKeyEvent(LogicalKeyboardKey.select);
    await tester.pump();
    expect(player.state.playing, !before);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pump();
    expect(find.textContaining('Forward'), findsOneWidget);
    expect(FocusManager.instance.primaryFocus, player0);
    // Down brings the remote onto the bar's first button, at its bottom left.
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await tester.pump();
    final first = FocusManager.instance.primaryFocus!;
    expect(first, isNot(player0));
    expect(first.rect.bottom, greaterThan(400));
    expect(first.rect.left, lessThan(200));
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pump();
    final second = FocusManager.instance.primaryFocus!;
    expect(second, isNot(first));
    expect(second.rect.left, greaterThan(first.rect.left));
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowLeft);
    await tester.pump();
    expect(FocusManager.instance.primaryFocus, first);
    await tester.pump(const Duration(seconds: 10));
  });

  testWidgets('a TV shows the title large and one row of round buttons named on focus',
      (tester) async {
    Device.tv = true;
    addTearDown(() => Device.tv = false);
    await pump(tester);
    final title = tester.getSize(find.text('测试视频标题'));
    expect(title.height, greaterThanOrEqualTo(24));
    // The remote has its own volume and Back keys, and a TV has no window.
    expect(byTooltip('Mute (M)'), findsNothing);
    expect(byTooltip('Back'), findsNothing);
    expect(find.byIcon(AppIcons.cornersOut), findsNothing);
    final buttons = find.byWidgetPredicate((w) => w.runtimeType.toString() == '_TvButton');
    expect(buttons, findsAtLeastNWidgets(4));
    for (final button in buttons.evaluate()) {
      final size = tester.getSize(find.descendant(
          of: find.byWidget(button.widget), matching: find.byType(AnimatedContainer)));
      expect(size.shortestSide, greaterThanOrEqualTo(56));
    }
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await tester.pump(const Duration(milliseconds: 300));
    final pause = find.text(player.state.playing ? 'Pause' : 'Play');
    expect(
        tester
            .widget<AnimatedOpacity>(
                find.ancestor(of: pause, matching: find.byType(AnimatedOpacity)))
            .opacity,
        1);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pump(const Duration(milliseconds: 300));
    expect(
        tester
            .widget<AnimatedOpacity>(
                find.ancestor(of: pause, matching: find.byType(AnimatedOpacity)))
            .opacity,
        0);
    expect(tester.takeException(), isNull);
    await tester.pump(const Duration(seconds: 10));
  });

  testWidgets('Space still pauses when the picture, not a button, has focus', (tester) async {
    await pump(tester);
    await tester.tap(find.byType(PlayerControls), warnIfMissed: false);
    await tester.pump(const Duration(milliseconds: 400));
    final before = player.state.playing;
    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    await tester.pump();
    expect(player.state.playing, !before);
  });

  testWidgets('the volume slider opens when its button is tapped', (tester) async {
    await pump(tester);
    expect(find.byType(Slider), findsNothing);
    await tester.tap(byTooltip('Mute (M)'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.byType(Slider), findsOneWidget);
    await tester.pump(const Duration(seconds: 5));
  });

  testWidgets('keys seek by the configured step and show feedback', (tester) async {
    await controller.savePreferences(controller.preferences.copyWith(seekSeconds: 7));
    await pump(tester);
    await tester.tap(find.byType(PlayerControls), warnIfMissed: false);
    await tester.pump(const Duration(milliseconds: 400));
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pump();
    expect(find.text('Forward 7 s'), findsOneWidget);
    await tester.pump(const Duration(seconds: 1));
    // Then it fades out.
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.text('Forward 7 s'), findsNothing);
  });

  testWidgets('the more panel applies choices and stays open', (tester) async {
    await pump(tester);
    await tester.tap(byTooltip('More settings'));
    await tester.pumpAndSettle();
    final panel =
        find.descendant(of: find.byType(ListView), matching: find.byType(Scrollable)).first;
    for (final item in [
      'Keep window on top',
      'Listen only',
      'SponsorBlock',
      'Playback info',
      'Mirror',
      'Quality',
      'Aspect ratio'
    ]) {
      expect(find.text(item), findsWidgets, reason: item);
    }
    await tester.scrollUntilVisible(find.text('30 min'), 60, scrollable: panel);
    await tester.pumpAndSettle();
    await tester.tap(find.text('30 min'));
    await tester.pumpAndSettle();
    expect(controller.sleepAt, isNotNull);
    // Still open, with the time left in the label.
    expect(find.textContaining('pauses in'), findsOneWidget);
    await tester.ensureVisible(find.text('Off'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Off'));
    await tester.pumpAndSettle();
    expect(controller.sleepAt, isNull);
    for (final item in [
      'Playback strategy',
      'Disabled video codecs',
      'Subtitles',
      'Screenshot (S)',
      'Reload video',
      'Keyboard shortcuts'
    ]) {
      await tester.scrollUntilVisible(find.text(item), 60, scrollable: panel);
      expect(find.text(item), findsWidgets, reason: item);
    }
    await tester.tap(byTooltip('Close'));
    await tester.pumpAndSettle();
    expect(find.text('Playback strategy'), findsNothing);
    expect(tester.takeException(), isNull);
  });

  testWidgets('by default the wheel over the video changes nothing', (tester) async {
    await pump(tester);
    expect(controller.preferences.wheelGesture, WheelGesture.off);
    player.state = player.state.copyWith(volume: 50);
    final controls = tester.getRect(find.byType(PlayerControls));
    for (final position in [
      controls.centerRight - const Offset(100, 0),
      controls.centerLeft + const Offset(100, 0)
    ]) {
      tester.binding.handlePointerEvent(
          PointerScrollEvent(position: position, scrollDelta: const Offset(0, -100)));
      await tester.pump();
    }
    expect(player.state.volume, 50);
    expect(controller.brightness, 0);
    await tester.pump(const Duration(seconds: 2));
    expect(tester.takeException(), isNull);
  });

  testWidgets('the wheel does what the setting says', (tester) async {
    await controller
        .savePreferences(controller.preferences.copyWith(wheelGesture: WheelGesture.volume));
    await pump(tester);
    player.state = player.state.copyWith(volume: 50);
    final controls = tester.getRect(find.byType(PlayerControls));
    tester.binding.handlePointerEvent(PointerScrollEvent(
        position: controls.centerLeft + const Offset(100, 0), scrollDelta: const Offset(0, -100)));
    await tester.pump();
    expect(player.state.volume, greaterThan(50), reason: 'volume on either side');
    expect(controller.brightness, 0);
    await controller
        .savePreferences(controller.preferences.copyWith(wheelGesture: WheelGesture.brightness));
    await tester.pump();
    tester.binding.handlePointerEvent(PointerScrollEvent(
        timeStamp: const Duration(seconds: 1),
        position: controls.centerRight - const Offset(100, 0),
        scrollDelta: const Offset(0, -100)));
    await tester.pump();
    expect(controller.brightness, 5, reason: 'brightness on either side');
    await tester.pump(const Duration(seconds: 2));
    expect(tester.takeException(), isNull);
  });

  testWidgets('split, the wheel sets brightness on the left and volume on the right',
      (tester) async {
    await controller
        .savePreferences(controller.preferences.copyWith(wheelGesture: WheelGesture.split));
    await pump(tester);
    player.state = player.state.copyWith(volume: 50);
    final controls = tester.getRect(find.byType(PlayerControls));
    tester.binding.handlePointerEvent(PointerScrollEvent(
        position: controls.centerRight - const Offset(100, 0), scrollDelta: const Offset(0, -100)));
    await tester.pump();
    expect(player.state.volume, greaterThan(50));
    tester.binding.handlePointerEvent(PointerScrollEvent(
        timeStamp: const Duration(seconds: 1),
        position: controls.centerLeft + const Offset(100, 0),
        scrollDelta: const Offset(0, -100)));
    await tester.pump();
    expect(controller.brightness, 5);
    await tester.pump(const Duration(seconds: 2));
    expect(tester.takeException(), isNull);
  });

  testWidgets('Ctrl + wheel steps the speed instead of the volume', (tester) async {
    await pump(tester);
    player.state = player.state.copyWith(volume: 50, rate: 1);
    final controls = tester.getRect(find.byType(PlayerControls));
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    tester.binding.handlePointerEvent(PointerScrollEvent(
        position: controls.centerRight - const Offset(100, 0), scrollDelta: const Offset(0, -100)));
    await tester.pump();
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    expect(player.state.rate, greaterThan(1));
    expect(player.state.volume, 50);
    await tester.pump(const Duration(seconds: 2));
    expect(tester.takeException(), isNull);
  });

  testWidgets('a long press held while the video changes gives the next one its speed back',
      (tester) async {
    await pump(tester);
    player.state = player.state.copyWith(playing: true, rate: 1);
    final gesture = await tester
        .startGesture(tester.getRect(find.byType(PlayerControls)).center + const Offset(150, 0));
    await tester.pump(const Duration(milliseconds: 700));
    expect(player.state.rate, 2);
    controller.playing = const VideoItem(
        id: 'jNQXAC9IVRw',
        title: 'Next',
        channel: 'Channel',
        url: 'https://www.youtube.com/watch?v=jNQXAC9IVRw');
    controller.notifyListeners();
    await tester.pump();
    expect(player.state.rate, 1);
    await gesture.up();
    await tester.pump(const Duration(seconds: 4));
    expect(player.state.rate, 1);
  });

  testWidgets('the lights button toggles 关灯', (tester) async {
    await pump(tester);
    lightsOff.value = false;
    await tester.tap(find.byType(PlayerControls), warnIfMissed: false);
    await tester.pump();
    await tester.tap(byTooltip('Lights off (B)'));
    await tester.pump();
    expect(lightsOff.value, isTrue);
    expect(byTooltip('Lights on (B)'), findsOneWidget);
    lightsOff.value = false;
    await tester.pump(const Duration(seconds: 4));
  });

  testWidgets('a touch shows the lock, and locked taps do nothing', (tester) async {
    await pump(tester);
    await tester.tap(find.byType(PlayerControls), warnIfMissed: false);
    await tester.pump();
    final playing = player.state.playing;
    await tester.tap(byTooltip('Lock'));
    await tester.pump();
    expect(byTooltip('Unlock'), findsOneWidget);
    expect(byTooltip('More settings'), findsNothing);
    await tester.tapAt(tester.getRect(find.byType(PlayerControls)).center + const Offset(150, 0));
    await tester.pump(const Duration(milliseconds: 400));
    expect(player.state.playing, playing);
    await tester.tap(byTooltip('Unlock'));
    await tester.pump();
    expect(byTooltip('More settings'), findsOneWidget);
    await tester.pump(const Duration(seconds: 10));
    expect(tester.takeException(), isNull);
  });

  testWidgets(
      'a finger: a tap shows or hides the controls, a double tap anywhere pauses, a sideways slide seeks',
      (tester) async {
    await pump(tester);
    final rect = tester.getRect(find.byType(PlayerControls));
    final playing = player.state.playing;
    await tester.tapAt(rect.center);
    await tester.pump(const Duration(milliseconds: 400));
    expect(player.state.playing, playing, reason: 'one tap leaves playback alone');
    Future<void> doubleTap(Offset at) async {
      await tester.tapAt(at);
      await tester.pump(const Duration(milliseconds: 50));
      await tester.tapAt(at);
      await tester.pump(const Duration(milliseconds: 400));
    }

    await doubleTap(rect.centerRight - const Offset(60, 0));
    expect(player.state.playing, !playing, reason: 'a double tap at the side pauses too');
    final seeks = player.seeks.length;
    final finger = await tester.startGesture(rect.center);
    for (var i = 0; i < 10; i++) {
      await finger.moveBy(Offset(rect.width / 40, 0));
      await tester.pump(const Duration(milliseconds: 16));
    }
    await finger.up();
    await tester.pump(const Duration(milliseconds: 100));
    expect(player.seeks.length, seeks + 1);
    expect(player.seeks.last, greaterThan(const Duration(minutes: 1, seconds: 30)),
        reason: 'a quarter of the width is about 45 s of the 3 minutes it spans');
    await tester.pump(const Duration(seconds: 10));
    expect(tester.takeException(), isNull);
  });

  test('A-B loop: A, then B, then off; B before A swaps them', () async {
    player.state = player.state.copyWith(position: const Duration(seconds: 30));
    await controller.markLoop();
    expect(controller.loopA, const Duration(seconds: 30));
    expect(controller.loopB, isNull);
    player.state = player.state.copyWith(position: const Duration(seconds: 10));
    await controller.markLoop();
    expect((controller.loopA, controller.loopB),
        (const Duration(seconds: 10), const Duration(seconds: 30)));
    expect(player.seeks.last, const Duration(seconds: 10));
    await controller.markLoop();
    expect((controller.loopA, controller.loopB), (null, null));
  });

  Future<void> pumpPhone(WidgetTester tester) async {
    debugTouchFirst = true;
    addTearDown(() => debugTouchFirst = null);
    tester.view.physicalSize = const Size(412, 232);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.red, Brightness.light),
      home: Scaffold(
          body: ColoredBox(
              color: Colors.black,
              child: PlayerControls(player: player, state: null, controller: controller))),
    ));
    await tester.pump();
  }

  testWidgets(
      "a phone's small player changes brightness and volume with a swipe, as fullscreen does",
      (tester) async {
    expect(controller.preferences.smallPlayerSwipe, SmallPlayerSwipe.adjust);
    await pumpPhone(tester);
    player.state = player.state.copyWith(volume: 50);
    final controls = tester.getRect(find.byType(PlayerControls));
    await tester.dragFrom(controls.centerRight - const Offset(120, 0), const Offset(0, -80));
    await tester.pump();
    expect(player.state.volume, greaterThan(50), reason: 'right half: volume');
    await tester.dragFrom(controls.centerLeft + const Offset(120, 0), const Offset(0, -80));
    await tester.pump();
    expect(controller.brightness, greaterThan(0), reason: 'left half: brightness');
    await tester.pump(const Duration(seconds: 2));
    expect(tester.takeException(), isNull);
  });

  for (final mode in [SmallPlayerSwipe.screen, SmallPlayerSwipe.off]) {
    testWidgets(
        "set to ${mode.name}, a swipe on a phone's small player leaves volume and brightness",
        (tester) async {
      await controller.savePreferences(controller.preferences.copyWith(smallPlayerSwipe: mode));
      await pumpPhone(tester);
      player.state = player.state.copyWith(volume: 50);
      final controls = tester.getRect(find.byType(PlayerControls));
      await tester.dragFrom(controls.centerRight - const Offset(120, 0), const Offset(0, -80));
      await tester.dragFrom(controls.centerLeft + const Offset(120, 0), const Offset(0, -80));
      await tester.pump();
      expect(player.state.volume, 50);
      expect(controller.brightness, 0);
      await tester.pump(const Duration(seconds: 2));
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets("spreading two fingers on a phone's small player fills it", (tester) async {
    await pumpPhone(tester);
    videoFit.value = VideoFit.contain;
    addTearDown(() => videoFit.value = VideoFit.contain);
    final center = tester.getCenter(find.byType(PlayerControls));
    final a = await tester.startGesture(center - const Offset(20, 0), pointer: 1);
    final b = await tester.startGesture(center + const Offset(20, 0), pointer: 2);
    await tester.pump();
    for (var i = 1; i <= 5; i++) {
      await a.moveTo(center - Offset(20.0 + 16 * i, 0));
      await b.moveTo(center + Offset(20.0 + 16 * i, 0));
      await tester.pump();
    }
    await a.up();
    await b.up();
    await tester.pump(const Duration(seconds: 2));
    expect(videoFit.value, VideoFit.cover);
    expect(tester.takeException(), isNull);
  });

  testWidgets('the touch gesture help names each gesture and the small player setting',
      (tester) async {
    await controller.savePreferences(
        controller.preferences.copyWith(smallPlayerSwipe: SmallPlayerSwipe.screen));
    tester.view.physicalSize = const Size(412, 900);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.red, Brightness.light),
      home: Builder(
          builder: (context) => TextButton(
              onPressed: () => showGestureHelp(context, controller.preferences),
              child: const Text('open'))),
    ));
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    expect(find.text('Touch gestures on the video'), findsOneWidget);
    expect(find.text('Swipe up or down outside fullscreen'), findsOneWidget);
    expect(find.text('Up for fullscreen, down to leave the video'), findsOneWidget);
    expect(find.text('Left half brightness, right half volume'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('the mouse and touch help shows the wheel and click settings and touch screen swipes',
      (tester) async {
    await controller
        .savePreferences(controller.preferences.copyWith(wheelGesture: WheelGesture.split));
    tester.view.physicalSize = const Size(900, 1000);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.red, Brightness.light),
      home: Builder(
          builder: (context) => TextButton(
              onPressed: () => showMouseHelp(context, controller.preferences),
              child: const Text('open'))),
    ));
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    expect(find.text('Mouse and touch on the video'), findsOneWidget);
    expect(find.text('Double-click the video'), findsOneWidget);
    expect(find.text('On a touch screen'), findsOneWidget);
    expect(find.text('Swipe up or down'), findsOneWidget);
    expect(find.text('Left half brightness, right half volume'), findsNWidgets(2),
        reason: 'the wheel setting and the touch screen swipe');
    expect(tester.takeException(), isNull);
  });
}
