import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/skins/skin.dart';
import 'package:lumtub/ui/skin_paint.dart';
import 'package:material_ui/material_ui.dart';

Future<ByteData> _paint(SkinPaint layer, Size size) async {
  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder);
  canvas.drawRect(Offset.zero & size, Paint()..color = Colors.black);
  paintSkinLayer(canvas, Offset.zero & size, layer);
  final image = await recorder.endRecording().toImage(size.width.round(), size.height.round());
  return (await image.toByteData())!;
}

/// [layer] drawn mark by mark while its tile is being made, then from the
/// tile; both must look the same.
Future<ByteData> _draw(SkinPaint layer, Size size) async {
  trimSkinPaintCaches();
  final drawn = await _paint(layer, size);
  await skinTilesSettled();
  final tiled = await _paint(layer, size);
  for (var y = 0; y < size.height; y += 4) {
    for (var x = 2; x < size.width - 2; x += 4) {
      final i = (y * size.width.round() + x) * 4;
      expect(tiled.getUint8(i), closeTo(drawn.getUint8(i), 60), reason: 'at $x, $y');
    }
  }
  return tiled;
}

int _bright(ByteData data, int width, int x, int y) => data.getUint8((y * width + x) * 4);

void main() {
  testWidgets('tiled patterns put their marks where drawn ones were', (tester) async {
    await tester.runAsync(() async {
      const size = Size(64, 64);
      // Lines 8 apart, 2 thick: rows 0–1, 8–9 … lit, the rows between dark.
      final lines = await _draw(
          const PatternPaint('lines', Colors.white, spacing: 8, size: 2, angle: 0), size);
      for (final y in [0, 8, 16, 40, 56]) {
        expect(_bright(lines, 64, 20, y), greaterThan(200), reason: 'line at $y');
      }
      for (final y in [4, 12, 30, 61]) {
        expect(_bright(lines, 64, 20, y), lessThan(40), reason: 'gap at $y');
      }
      // A grid: lit along both sets of lines, dark in the cells.
      final grid = await _draw(
          const PatternPaint('grid', Colors.white, spacing: 16, size: 2, angle: 0), size);
      expect(_bright(grid, 64, 32, 7), greaterThan(200));
      expect(_bright(grid, 64, 7, 48), greaterThan(200));
      expect(_bright(grid, 64, 8, 8), lessThan(40));
      // Dots: lit round each point, dark between them.
      final dots = await _draw(
          const PatternPaint('dots', Colors.white, spacing: 8, size: 2, angle: 0), size);
      expect(_bright(dots, 64, 16, 16), greaterThan(100));
      expect(_bright(dots, 64, 20, 20), lessThan(40));
    });
  });

  testWidgets('a surface drawn before its tile is made is drawn again with it', (tester) async {
    trimSkinPaintCaches();
    final skin = Skin.parse({'lumtubSkin': 1, 'id': 'dotted'}, folder: '.', builtIn: true);
    final surface = SkinSurface.parse({
      'fill': [
        '#000000',
        {
          'pattern': {'type': 'dots', 'color': '#ffffff', 'spacing': 5, 'size': 1}
        }
      ]
    }, skin)!;
    final made = skinTilesMade.value, recorded = SurfacePainter.recordings;
    await tester.pumpWidget(Center(
        child: SizedBox.square(
            dimension: 100, child: DecoratedBox(decoration: SurfaceDecoration(surface)))));
    expect(SurfacePainter.recordings, recorded + 1);
    await tester.runAsync(skinTilesSettled);
    expect(skinTilesMade.value, made + 1);
    await tester.pump();
    expect(SurfacePainter.recordings, recorded + 2, reason: 'drawn again with the tile');
    final drawn = skinTilesDrawn;
    tester.renderObject(find.byType(DecoratedBox)).markNeedsPaint();
    await tester.pump();
    expect(SurfacePainter.recordings, recorded + 2, reason: 'the recording with the tile is kept');
    expect(skinTilesDrawn, drawn);
  });

  test('a grain shader is only handed out once its tile is made', () async {
    trimSkinPaintCaches();
    const grain = Color(0x40FFFFFF);
    expect(noiseShader(grain, spacing: 3, size: 1), isNull);
    await skinTilesSettled();
    expect(noiseShader(grain, spacing: 3, size: 1), isNotNull);
  });

  test('every pattern type paints without error, rotated too', () {
    for (final type in PatternPaint.types) {
      for (final angle in [0.0, 30.0]) {
        final recorder = ui.PictureRecorder();
        paintSkinLayer(Canvas(recorder), const Rect.fromLTWH(3.5, 7.25, 250, 300),
            PatternPaint(type, const Color(0x80FFFFFF), spacing: 2, size: 1, angle: angle));
        recorder.endRecording().dispose();
      }
    }
  });
}
