import 'dart:typed_data';

/// Where the two subtitles libmpv drew sit in a picture of the player,
/// told from the same frame drawn with them ([withSubtitles]) and without
/// ([without]), both RGBA, [width] pixels wide. Pixels that changed and
/// are near [second] (0xRRGGBB) are the second subtitle's letters; those
/// that changed to near [main] are the main one's. [apart] when both show
/// and every row of the second one is above every row of the main one.
({int secondBottom, int mainTop, int sharedRows, bool apart}) subtitleOverlap(
    Uint8List withSubtitles, Uint8List without, int width,
    {required int second, int main = 0xFFFFFF}) {
  final height = withSubtitles.length ~/ (4 * width);
  bool near(int i, int rgb) =>
      (withSubtitles[i] - (rgb >> 16 & 0xFF)).abs() < 40 &&
      (withSubtitles[i + 1] - (rgb >> 8 & 0xFF)).abs() < 40 &&
      (withSubtitles[i + 2] - (rgb & 0xFF)).abs() < 40;
  bool changed(int i) =>
      (withSubtitles[i] - without[i]).abs() +
          (withSubtitles[i + 1] - without[i + 1]).abs() +
          (withSubtitles[i + 2] - without[i + 2]).abs() >
      60;
  var secondBottom = -1, mainTop = -1, shared = 0;
  for (var y = 0; y < height; y++) {
    var secondHere = 0, mainHere = 0;
    for (var x = 0; x < width; x++) {
      final i = (y * width + x) * 4;
      if (!changed(i)) continue;
      if (near(i, second)) {
        secondHere++;
      } else if (near(i, main)) {
        mainHere++;
      }
    }
    // A few stray pixels of the outline's edge are not letters.
    final hasSecond = secondHere >= 3, hasMain = mainHere >= 3;
    if (hasSecond) secondBottom = y;
    if (hasMain && mainTop < 0) mainTop = y;
    if (hasSecond && hasMain) shared++;
  }
  return (
    secondBottom: secondBottom,
    mainTop: mainTop,
    sharedRows: shared,
    apart: secondBottom >= 0 && mainTop > secondBottom && shared == 0,
  );
}
