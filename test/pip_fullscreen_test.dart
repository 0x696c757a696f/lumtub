import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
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

/// Stands in for the watch page: its full screen exit reads the page's
/// context, as the real one does, so a call after the page is gone throws.
class _Page extends StatefulWidget {
  const _Page({required this.controller, required this.pip, required this.videoKey});
  final _FakeVideoController controller;
  final ValueNotifier<bool> pip;
  final GlobalKey<VideoState> videoKey;

  @override
  State<_Page> createState() => _PageState();
}

class _PageState extends State<_Page> {
  @override
  void initState() {
    super.initState();
    widget.pip.addListener(_pipChanged);
  }

  @override
  void dispose() {
    widget.pip.removeListener(_pipChanged);
    super.dispose();
  }

  void _pipChanged() {
    final state = widget.videoKey.currentState;
    if (widget.pip.value && state != null && state.isFullscreen()) state.dropFullscreen();
  }

  @override
  Widget build(BuildContext context) => Video(
        key: widget.videoKey,
        controller: widget.controller,
        controls: null,
        onEnterFullscreen: () async {},
        onExitFullscreen: () async {
          // Throws once the page is gone, like the watch page's own.
          View.of(context);
        },
      );
}

/// Every [Video], also the page's under an opaque full screen view.
final _videos = find.byType(Video, skipOffstage: false);

void main() {
  late FakePlayer player;
  late _FakeVideoController controller;
  late ValueNotifier<bool> pip;
  late GlobalKey<VideoState> videoKey;

  setUp(() {
    player = FakePlayer();
    controller = _FakeVideoController(player);
    pip = ValueNotifier(false);
    videoKey = GlobalKey<VideoState>();
  });

  tearDown(() async {
    pip.dispose();
    await player.close();
  });

  Widget app({bool drop = true}) => MaterialApp(
        home: ValueListenableBuilder<bool>(
          valueListenable: pip,
          // Picture in picture shows the video alone, without the page.
          builder: (context, on, _) => on
              ? const Text('pip', textDirection: TextDirection.ltr)
              : drop
                  ? _Page(controller: controller, pip: pip, videoKey: videoKey)
                  : Video(
                      key: videoKey,
                      controller: controller,
                      controls: null,
                      onEnterFullscreen: () async {},
                      onExitFullscreen: () async => throw StateError('page is gone'),
                    ),
        ),
      );

  BuildContext fullscreenContext(WidgetTester tester) =>
      tester.element(find.byType(Video, skipOffstage: false).last);

  testWidgets('picture in picture takes the full screen view away with the page', (tester) async {
    await tester.pumpWidget(app());
    await tester.pump();
    unawaited(videoKey.currentState!.enterFullscreen());
    await tester.pumpAndSettle();
    expect(_videos, findsNWidgets(2));

    pip.value = true;
    await tester.pumpAndSettle();
    expect(find.text('pip'), findsOneWidget);
    expect(_videos, findsNothing, reason: 'no full screen view left over the window');

    pip.value = false;
    await tester.pumpAndSettle();
    expect(_videos, findsOneWidget);
    expect(tester.takeException(), isNull);

    // The new page can go full screen and leave it again.
    unawaited(videoKey.currentState!.enterFullscreen());
    await tester.pumpAndSettle();
    expect(isFullscreen(fullscreenContext(tester)), isTrue);
    unawaited(videoKey.currentState!.exitFullscreen());
    await tester.pumpAndSettle();
    expect(_videos, findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('a full screen exit that throws still leaves full screen', (tester) async {
    final errors = <FlutterErrorDetails>[];
    final previous = FlutterError.onError;
    FlutterError.onError = errors.add;

    await tester.pumpWidget(app(drop: false));
    await tester.pump();
    unawaited(videoKey.currentState!.enterFullscreen());
    await tester.pumpAndSettle();
    expect(_videos, findsNWidgets(2));

    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    FlutterError.onError = previous;
    expect(_videos, findsOneWidget, reason: 'the navigator finished the pop');
    expect(errors.map((e) => '${e.exception}'), contains(contains('page is gone')));
  });

  testWidgets('two asks in a row open one full screen view', (tester) async {
    await tester.pumpWidget(app());
    await tester.pump();
    final state = videoKey.currentState!;
    unawaited(state.enterFullscreen());
    unawaited(state.enterFullscreen());
    await tester.pumpAndSettle();
    expect(_videos, findsNWidgets(2));
    unawaited(state.exitFullscreen());
    await tester.pumpAndSettle();
    expect(_videos, findsOneWidget);
  });
}
