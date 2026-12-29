import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

void main() {
  // Lumtub 0.3 and later are made with NSH, 0.2 up to 0.2.96 with Flutter:
  // every text that tells users which version to get names both.
  const pages = [
    'README.md',
    'README.zh-Hans.md',
    'skins/README.md',
    'website/src/text.rs',
    'website/src/text/de.rs',
    'website/src/text/es.rs',
    'website/src/text/fr.rs',
    'website/src/text/it.rs',
  ];
  for (final page in pages) {
    test('$page names both generations', () {
      final text = File(page).readAsStringSync();
      for (final word in ['NSH', 'Flutter', '0.2.96']) {
        expect(text, contains(word), reason: word);
      }
    });
  }

  test('the last Flutter release is linked by its tag', () {
    const tag = 'releases/tag/v0.2.96-b973ee8';
    expect(File('README.md').readAsStringSync(), contains(tag));
    expect(File('README.zh-Hans.md').readAsStringSync(), contains(tag));
    expect(File('website/src/links.rs').readAsStringSync(), contains(tag));
  });
}
