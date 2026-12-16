import 'dart:async';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/cast/airplay.dart';
import 'package:lumtub/cast/cast_device.dart';
import 'package:lumtub/cast/chromecast.dart';
import 'package:lumtub/ui/cast_ui.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('the cast dialog lists speakers as audio only and saves the Audio only choice',
      (tester) async {
    tester.view.physicalSize = const Size(1000, 1200);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final controller = AppController()..ready = true;
    final found = StreamController<CastDevice>();
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: Builder(
            builder: (context) => TextButton(
                onPressed: () => showCastDialog(context, controller, search: () => found.stream),
                child: const Text('open'))),
      ),
    ));
    await tester.tap(find.text('open'));
    await tester.pump();
    found
      ..add(
          ChromecastDevice(id: 'tv', name: 'Living room TV', address: InternetAddress.loopbackIPv4))
      ..add(ChromecastDevice(
          id: 'spk',
          name: 'Kitchen speaker',
          address: InternetAddress.loopbackIPv4,
          audioOnly: true));
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('Chromecast'), findsOneWidget);
    expect(find.text('Chromecast · Audio only'), findsOneWidget);
    // The switch is off at first, and turning it on is kept.
    final toggle = find.byType(SwitchListTile);
    expect(tester.widget<SwitchListTile>(toggle).value, isFalse);
    expect(controller.preferences.castAudioOnly, isFalse);
    await tester.tap(toggle);
    await tester.pump();
    expect(controller.preferences.castAudioOnly, isTrue);
    expect(tester.widget<SwitchListTile>(toggle).value, isTrue);
    unawaited(found.close());
    await tester.pumpAndSettle();
  });

  testWidgets('AirPlay speakers are ticked to play together', (tester) async {
    tester.view.physicalSize = const Size(1000, 1200);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final controller = AppController()..ready = true;
    final found = StreamController<CastDevice>();
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: Builder(
            builder: (context) => TextButton(
                onPressed: () => showCastDialog(context, controller, search: () => found.stream),
                child: const Text('open'))),
      ),
    ));
    await tester.tap(find.text('open'));
    await tester.pump();
    AirPlayDevice airPlay(String id, String name, {required bool speaker}) => AirPlayDevice(
        id: id,
        name: name,
        address: InternetAddress.loopbackIPv4,
        port: 7000,
        features: (speaker ? 0 : 1) | 1 << 9 | 1 << 48,
        audioOnly: speaker);
    found
      ..add(airPlay('tv', 'Apple TV', speaker: false))
      ..add(airPlay('k', 'Kitchen', speaker: true))
      ..add(airPlay('b', 'Bedroom', speaker: true));
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('AirPlay · Audio only'), findsNWidgets(2));
    // Each speaker has a box to tick; the TV keeps its format menu.
    final boxes = find.byType(Checkbox);
    expect(boxes, findsNWidgets(2));
    expect(find.byTooltip('Cast format'), findsOneWidget);
    expect(find.text('Play on 2 speakers'), findsNothing);
    await tester.tap(boxes.first);
    await tester.pump();
    expect(tester.widget<Checkbox>(boxes.first).value, isTrue);
    expect(find.textContaining('Play on'), findsNothing, reason: 'one speaker plays by a tap');
    await tester.tap(boxes.last);
    await tester.pump();
    expect(find.text('Play on 2 speakers'), findsOneWidget);
    await tester.tap(boxes.first);
    await tester.pump();
    expect(find.text('Play on 2 speakers'), findsNothing);
    unawaited(found.close());
    await tester.pumpAndSettle();
  });
}
