import 'dart:io';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/subtitle_overlap_check.dart';

/// Pictures libmpv 0.42 drew of a main subtitle from YouTube's automatic
/// captions (each cue repeats the line before) under a yellow second one.
void main() {
  Future<(Uint8List, int)> rgba(String name) async {
    final codec =
        await ui.instantiateImageCodec(File('test/fixtures/libass/$name.png').readAsBytesSync());
    final image = (await codec.getNextFrame()).image;
    final data = await image.toByteData();
    return (data!.buffer.asUint8List(), image.width);
  }

  Future<({int secondBottom, int mainTop, int sharedRows, bool apart})> check(String name) async {
    final (shown, width) = await rgba(name);
    final (plain, _) = await rgba('without');
    return subtitleOverlap(shown, plain, width, second: 0xFFFF00);
  }

  testWidgets('the raw track under the copy that made room for one line overlaps', (tester) async {
    final result = (await tester.runAsync(() => check('overlapping-with')))!;
    expect(result.apart, isFalse);
    expect(result.sharedRows, greaterThan(0));
  });

  testWidgets("the main subtitle's copy sits under the second one", (tester) async {
    final result = (await tester.runAsync(() => check('apart-with')))!;
    expect(result.apart, isTrue, reason: '$result');
  });

  test('a picture without either subtitle is not apart', () {
    final blank = Uint8List(4 * 10 * 10);
    expect(subtitleOverlap(blank, blank, 10, second: 0xFFFF00).apart, isFalse);
  });
}
