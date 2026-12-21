import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/ui/video_box.dart';

void main() {
  const item = VideoItem(
      id: 'abcdefghijk',
      title: 'A video',
      channel: 'A channel',
      url: 'https://www.youtube.com/watch?v=abcdefghijk');

  Future<AppController> pump(WidgetTester tester) async {
    final controller = AppController()..playing = item;
    await tester.pumpWidget(Directionality(
        textDirection: TextDirection.ltr, child: NoPictureStill(controller: controller)));
    return controller;
  }

  testWidgets('the thumbnail stands in for the picture while the video opens', (tester) async {
    final controller = await pump(tester);
    expect(find.byType(Image), findsNothing);

    controller.openingPicture.value = item.id;
    await tester.pump();
    expect(find.byType(Image), findsOneWidget);

    controller.openingPicture.value = null;
    await tester.pump();
    expect(find.byType(Image), findsNothing);
  });

  testWidgets('another video opening shows no thumbnail here', (tester) async {
    final controller = await pump(tester);
    controller.openingPicture.value = 'zzzzzzzzzzz';
    await tester.pump();
    expect(find.byType(Image), findsNothing);
  });

  testWidgets('sound alone keeps the thumbnail after opening', (tester) async {
    final controller = await pump(tester);
    controller.noPictureOf.value = item.id;
    await tester.pump();
    expect(find.byType(Image), findsOneWidget);
  });
}
