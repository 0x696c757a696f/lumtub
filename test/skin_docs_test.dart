import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/skins/skin_ids.dart';

void main() {
  final schemes = colorSchemeSkinIds.toSet();
  final skins = [
    for (final id in builtInSkinIds)
      if (!schemes.contains(id)) id
  ];

  test('the skin guide lists every built-in skin once', () {
    final whole = File('skins/README.md').readAsStringSync();
    final guide = whole.substring(whole.indexOf('\n## Built-in skins'));
    final rows = [
      for (final match in RegExp(r'^\| `([a-z0-9-]+)` \|', multiLine: true).allMatches(guide))
        match.group(1)!
    ];
    expect(rows, skins);
    for (final id in schemes) {
      expect(guide, contains('`$id`'), reason: id);
    }
  });

  test('every built-in skin is packed with the app', () {
    final pubspec = File('pubspec.yaml').readAsStringSync();
    for (final id in builtInSkinIds) {
      expect(pubspec, contains('- skins/$id/'), reason: id);
      expect(File('skins/$id/skin.jsonc').existsSync(), isTrue, reason: id);
    }
  });

  test('the counts on the front pages are the real ones', () {
    final count = skins.length;
    final palettes = schemes.length;
    expect(File('README.md').readAsStringSync(), contains('$count built in'));
    expect(File('docs/cards/cards.json').readAsStringSync(), contains('$count skins,'));
    final site = File('website/src/text.rs').readAsStringSync();
    expect(site, contains('$count skins and $palettes color schemes'));
    for (final language in ['de', 'es', 'fr', 'it']) {
      final text = File('website/src/text/$language.rs').readAsStringSync();
      expect(text, matches(RegExp('title: "$count\\b.*\\b$palettes\\b')), reason: language);
    }
  });
}
