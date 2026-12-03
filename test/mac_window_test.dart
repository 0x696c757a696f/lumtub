import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/skins/jsonc.dart';
import 'package:lumtub/skins/skin.dart';
import 'package:lumtub/ui/mac_menu_bar.dart';
import 'package:lumtub/ui/skin_chrome.dart';

void main() {
  test('only the skins that copy a Windows desktop keep their own window buttons on macOS', () {
    Skin.formFactor = 'desktop';
    final own = <String>{};
    for (final dir in Directory('skins').listSync().whereType<Directory>()) {
      final file = File('${dir.path}/skin.jsonc');
      if (!file.existsSync()) continue;
      final skin =
          Skin.parse(decodeJsonc(file.readAsStringSync()), folder: dir.path, builtIn: true);
      for (final brightness in Brightness.values) {
        final bar = skin.forBrightness(brightness).titleBar;
        if (bar?.ownButtonsOnMac ?? false) {
          own.add(dir.uri.pathSegments.lastWhere((s) => s.isNotEmpty));
        }
      }
    }
    expect(own, {'aero', 'desktop', 'messenger', 'sixteen'});
  });

  test('menu names lose the & that marks a Windows access key', () {
    expect(macMenuLabel('&File'), 'File');
    expect(macMenuLabel('P&revious video'), 'Previous video');
    expect(macMenuLabel('Tom && Jerry'), 'Tom & Jerry');
  });

  test('the menus go to the system again only when what it shows changes', () {
    var compact = false;
    List<SkinMenu> menus() => [
          SkinMenu('View', [
            SkinMenuEntry('Compact mode', () => compact = !compact, checked: compact),
            const SkinMenuEntry.divider(),
            const SkinMenuEntry('Back', null,
                shortcut: SingleActivator(LogicalKeyboardKey.bracketLeft, meta: true)),
          ]),
        ];
    final before = macMenuShape(menus());
    expect(macMenuShape(menus()), before);
    compact = true;
    expect(macMenuShape(menus()), isNot(before));
  });
}
