import 'dart:io';

import 'package:flutter/gestures.dart' show kDoubleTapTimeout;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/appearance_settings.dart';
import 'package:lumtub/l10n/l10n.dart';
import 'package:lumtub/skins/jsonc.dart';
import 'package:lumtub/skins/skin.dart';
import 'package:lumtub/ui/skin_chrome.dart';
import 'package:lumtub/ui/theme.dart';
import 'package:lumtub/ui/window_chrome.dart';
import 'package:lumtub/window_frame.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  setUpAll(loadTranslations);
  setUp(() {
    WindowFrame.debugSupported = true;
    WindowChrome.menus.value = ({required bool appMenu}) => [
          SkinMenu('&File', [SkinMenuEntry('Quit', () {})]),
        ];
  });
  tearDown(() {
    WindowFrame.debugSupported = null;
    WindowChrome.menus.value = null;
  });

  final skin = Skin.parse(decodeJsonc(File('skins/desktop/skin.jsonc').readAsStringSync()),
      folder: 'skins/desktop', builtIn: true);

  Future<AppController> pump(WidgetTester tester, AppearanceSettings appearance) async {
    final controller = AppController(appearance: appearance);
    addTearDown(controller.dispose);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.red, Brightness.light, skin: skin),
      builder: (context, child) =>
          WindowChrome(controller: controller, title: 'Lumtub', child: child!),
      home: const SizedBox.expand(key: ValueKey('page')),
    ));
    await tester.pump();
    return controller;
  }

  testWidgets('every skin draws a title bar and a menu bar, so the settings apply to all',
      (tester) async {
    for (final dir in Directory('skins').listSync().whereType<Directory>()) {
      final file = File('${dir.path}/skin.jsonc');
      if (!file.existsSync() || dir.path.endsWith('template')) continue;
      final s = Skin.parse(decodeJsonc(file.readAsStringSync()), folder: dir.path, builtIn: true);
      expect(s.titleBar, isNotNull, reason: dir.path);
      expect(s.menuBar, isNotNull, reason: dir.path);
    }
  });

  testWidgets('the menu bar shows by default', (tester) async {
    await pump(tester, const AppearanceSettings(skin: 'desktop'));
    expect(find.byType(SkinMenuBarView), findsOneWidget);
    expect(find.byType(SkinTitleBarView), findsOneWidget);
  });

  testWidgets('hidden, Alt alone shows it for a moment and a click elsewhere hides it',
      (tester) async {
    await pump(tester, const AppearanceSettings(skin: 'desktop', hideMenuBar: true));
    expect(find.byType(SkinMenuBarView), findsNothing);
    expect(find.byType(SkinTitleBarView), findsOneWidget);

    await tester.sendKeyEvent(LogicalKeyboardKey.altLeft);
    await tester.pump();
    expect(find.byType(SkinMenuBarView), findsOneWidget);

    await tester.tapAt(tester.getCenter(find.byKey(const ValueKey('page'))));
    await tester.pump();
    expect(find.byType(SkinMenuBarView), findsNothing);

    // Alt as part of a shortcut does not show it.
    await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
    await tester.pump();
    expect(find.byType(SkinMenuBarView), findsNothing);

    await tester.sendKeyEvent(LogicalKeyboardKey.altLeft);
    await tester.pump();
    expect(find.byType(SkinMenuBarView), findsOneWidget);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    expect(find.byType(SkinMenuBarView), findsNothing);
  });

  testWidgets('hidden, a button in the title bar shows it for the mouse too', (tester) async {
    await pump(tester, const AppearanceSettings(skin: 'desktop', hideMenuBar: true));
    final button = find.byTooltip('Show the menu bar');
    expect(button, findsOneWidget);
    await tester.tap(button);
    // Off Windows the bar also waits to see whether a tap is a double tap.
    await tester.pump(kDoubleTapTimeout);
    expect(find.byType(SkinMenuBarView), findsOneWidget);
    // Shown, the bar needs no button.
    expect(button, findsNothing);
  });

  testWidgets('with the menu bar shown there is no button for it', (tester) async {
    await pump(tester, const AppearanceSettings(skin: 'desktop'));
    expect(find.byTooltip('Show the menu bar'), findsNothing);
  });

  testWidgets('with both bars hidden the title bar stays, so the window keeps its buttons',
      (tester) async {
    await pump(
        tester, const AppearanceSettings(skin: 'desktop', hideMenuBar: true, hideTitleBar: true));
    expect(find.byType(SkinMenuBarView), findsNothing);
    expect(find.byType(SkinTitleBarView), findsOneWidget);
  });

  testWidgets('the system title bar takes both away', (tester) async {
    await pump(tester, const AppearanceSettings(skin: 'desktop', systemTitleBar: true));
    expect(find.byType(SkinMenuBarView), findsNothing);
    expect(find.byType(SkinTitleBarView), findsNothing);
  });

  group('legacy look (no skin)', () {
    Future<void> pumpLegacy(WidgetTester tester, AppearanceSettings appearance,
        {Brightness brightness = Brightness.light}) async {
      final controller = AppController(appearance: appearance);
      addTearDown(controller.dispose);
      await tester.pumpWidget(MaterialApp(
        theme: buildAppTheme(Colors.red, brightness),
        builder: (context, child) =>
            WindowChrome(controller: controller, title: 'Lumtub', child: child!),
        home: const SizedBox.expand(key: ValueKey('page')),
      ));
      await tester.pump();
    }

    testWidgets('keeps the system frame by default', (tester) async {
      await pumpLegacy(tester, const AppearanceSettings(skin: ''));
      expect(find.byType(SkinTitleBarView), findsNothing);
      expect(find.byType(SkinMenuBarView), findsNothing);
    });

    testWidgets('hiding the title bar puts the window buttons in a menu bar of its own',
        (tester) async {
      for (final brightness in Brightness.values) {
        await pumpLegacy(tester, const AppearanceSettings(skin: '', hideTitleBar: true),
            brightness: brightness);
        expect(find.byType(SkinTitleBarView), findsOneWidget);
        // A Mac keeps the menus in the system's menu bar and the window
        // buttons in the title bar.
        if (Platform.isMacOS) {
          expect(find.byType(SkinMenuBarView), findsNothing);
          continue;
        }
        final menus = tester.widget<SkinMenuBarView>(find.byType(SkinMenuBarView));
        expect(menus.embedded, isTrue);
        expect(find.text('File'), findsOneWidget);
      }
    });

    test('its bars read on the theme it is drawn in', () {
      for (final brightness in Brightness.values) {
        final bars = legacyBars(buildAppTheme(Colors.red, brightness));
        expect(bars.titleBar, isNotNull);
        expect(bars.menuBar, isNotNull);
        expect(bars.warnings, isEmpty);
        expect(identical(bars, legacyBars(buildAppTheme(Colors.red, brightness))), isTrue);
      }
    });
  });
}
