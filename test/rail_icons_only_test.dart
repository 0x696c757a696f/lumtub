import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/appearance_settings.dart';
import 'package:lumtub/l10n/l10n.dart';
import 'package:lumtub/main.dart';
import 'package:lumtub/skins/jsonc.dart';
import 'package:lumtub/skins/skin.dart';
import 'package:lumtub/ui/app_icons.dart';
import 'package:lumtub/ui/skin_chrome.dart';
import 'package:material_ui/material_ui.dart';

import 'tooltip_finder.dart';

void main() {
  setUpAll(loadTranslations);

  testWidgets('the rail can show its icons alone, narrower, the names as tooltips', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    const appearance = AppearanceSettings(skin: '', motion: MotionPreference.full, textScale: 1.5);
    final controller = AppController(appearance: appearance);
    await tester.pumpWidget(LumtubApp(controller: controller));
    await tester.pump();
    final rail = find.byType(NavigationRail);
    final named = tester.getSize(rail).width;
    expect(find.descendant(of: rail, matching: find.text('Subscriptions')), findsOneWidget);

    controller
      ..appearance = appearance.copyWith(railIconsOnly: true)
      ..notifyListeners();
    await tester.pump(const Duration(seconds: 1));
    final bare = tester.getSize(rail).width;
    expect(bare, lessThan(named));
    expect(tester.widget<NavigationRail>(rail).labelType, NavigationRailLabelType.none);
    expect(find.descendant(of: rail, matching: byTooltip('Subscriptions')), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('a skin rail can show its icons alone too', (tester) async {
    final skin = Skin.parse(decodeJsonc(File('skins/desktop/skin.jsonc').readAsStringSync()),
        folder: 'skins/desktop', builtIn: true);
    Future<double> width(bool iconsOnly) async {
      await tester.pumpWidget(MaterialApp(
          home: Scaffold(
              body: Row(children: [
        SkinRail(
            skin: skin,
            iconsOnly: iconsOnly,
            destinations: [(AppIcons.house, AppIcons.houseFill, 'Home')],
            selected: 0,
            onSelected: (_) {}),
      ]))));
      return tester.getSize(find.byType(SkinRail)).width;
    }

    final named = await width(false);
    expect(find.text('Home'), findsOneWidget);
    final bare = await width(true);
    expect(bare, lessThan(named));
    expect(find.text('Home'), findsNothing);
    expect(byTooltip('Home'), findsOneWidget);
    final semantics = tester.ensureSemantics();
    expect(find.bySemanticsLabel('Home'), findsOneWidget);
    semantics.dispose();
  });
}
