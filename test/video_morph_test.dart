import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/ui/motion.dart';
import 'package:lumtub/ui/video_morph.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  tearDown(() => Motion.reduced = false);

  Widget stage() => const Directionality(
        textDirection: TextDirection.ltr,
        child: Align(
          alignment: Alignment.topLeft,
          child: Padding(
            padding: EdgeInsets.only(left: 100, top: 50),
            child: SizedBox(
                width: 640,
                height: 360,
                child: GrowFrom(child: ColoredBox(key: Key('player'), color: Colors.black))),
          ),
        ),
      );

  testWidgets('the player grows out of the card it was opened from', (tester) async {
    VideoStage.launchFrom(const Rect.fromLTWH(400, 300, 160, 90));
    await tester.pumpWidget(stage());
    await tester.pump();
    // Right after: over the card, at its size.
    final start = tester.getRect(find.byKey(const Key('player')));
    expect(start.left, closeTo(400, 1));
    expect(start.top, closeTo(300, 1));
    expect(start.width, closeTo(160, 1));
    await tester.pump(const Duration(milliseconds: 100));
    final mid = tester.getRect(find.byKey(const Key('player')));
    expect(mid.width, inExclusiveRange(160, 640));
    await tester.pumpAndSettle();
    expect(tester.getRect(find.byKey(const Key('player'))), const Rect.fromLTWH(100, 50, 640, 360));
  });

  testWidgets('a place noted long ago, or reduced motion, leaves the player in place',
      (tester) async {
    Motion.reduced = true;
    VideoStage.launchFrom(const Rect.fromLTWH(400, 300, 160, 90));
    await tester.pumpWidget(stage());
    await tester.pump();
    expect(tester.getRect(find.byKey(const Key('player'))), const Rect.fromLTWH(100, 50, 640, 360));
    expect(VideoStage.takeLaunch(), isNotNull);
  });

  testWidgets('the recorder tells where its child is drawn, and when it is gone', (tester) async {
    Rect? seen;
    await tester.pumpWidget(Directionality(
      textDirection: TextDirection.ltr,
      child: Align(
          alignment: Alignment.topLeft,
          child: StageRecorder(
              onRect: (r) => seen = r, child: const SizedBox(width: 30, height: 20))),
    ));
    expect(seen, const Rect.fromLTWH(0, 0, 30, 20));
    await tester.pumpWidget(const SizedBox());
    expect(seen, isNull);
  });
}
