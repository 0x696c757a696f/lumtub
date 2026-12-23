import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

/// The local pictures a README shows: the `src` of every `<img>` and the
/// address of every Markdown picture that is a path in this repository.
Iterable<String> _pictures(String text) sync* {
  final patterns = [
    RegExp(r'<img[^>]*\ssrc="([^"]+)"'),
    RegExp(r'!\[[^\]]*\]\(([^)\s]+)\)'),
  ];
  for (final pattern in patterns) {
    for (final match in pattern.allMatches(text)) {
      final address = match.group(1)!;
      if (!address.contains('://')) yield address;
    }
  }
}

void main() {
  for (final name in ['README.md', 'README.zh-Hans.md']) {
    test('every picture of $name is in the repository', () {
      final pictures = _pictures(File(name).readAsStringSync()).toSet();
      expect(pictures, isNotEmpty);
      final missing = [
        for (final picture in pictures)
          if (!File(picture).existsSync()) picture,
      ];
      expect(missing, isEmpty);
    });
  }

  test('both READMEs show the same framed pictures', () {
    Set<String> framed(String name, String language) => {
          for (final picture in _pictures(File(name).readAsStringSync()))
            if (picture.startsWith('docs/screenshots/framed/'))
              picture.replaceFirst('-$language.webp', ''),
        };
    expect(framed('README.md', 'en'), isNotEmpty);
    expect(framed('README.zh-Hans.md', 'zh'), framed('README.md', 'en'));
  });
}
