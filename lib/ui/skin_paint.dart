import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui
    show
        Codec,
        Image,
        ImmutableBuffer,
        Picture,
        PictureRecorder,
        TargetImageSize,
        TargetImageSizeCallback;
import 'dart:ui' show PointMode;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../appearance_settings.dart';
import '../skins/skin.dart';
import 'frame_pressure.dart';
import 'glass_look.dart';
import 'skin_file_image.dart';
import 'skin_scenes.dart';
import 'theme.dart';

/// Paints one [SkinPaint] layer (not pictures, which [SkinLayers] shows as
/// widgets) into [rect].
void paintSkinLayer(Canvas canvas, Rect rect, SkinPaint layer) {
  switch (layer) {
    case SolidPaint(:final color):
      canvas.drawRect(rect, Paint()..color = color);
    case LinearPaint():
      canvas.drawRect(rect, Paint()..shader = layer.gradient.createShader(rect));
    case RadialPaint(:final center, :final radius, :final colors, :final stops):
      final c = Offset(rect.left + rect.width * center.dx, rect.top + rect.height * center.dy);
      final r = math.max(1.0, math.max(rect.width, rect.height) * radius);
      canvas.drawRect(
          rect,
          Paint()
            ..shader = RadialGradient(colors: colors, stops: stops)
                .createShader(Rect.fromCircle(center: c, radius: r)));
    case PatternPaint():
      _paintPattern(canvas, rect, layer);
    case ImagePaint():
      break;
  }
}

void _paintPattern(Canvas canvas, Rect rect, PatternPaint p, {Shader? fade}) {
  // A skin file may ask for a spacing too fine to draw: under a pixel the
  // loops below would never end, or draw millions of marks.
  final step = p.spacing.isFinite ? math.max(p.spacing, 1.0) : 4.0;
  // Regular patterns are one small tile drawn once and repeated, so a
  // card or bar costs a single rectangle however fine the pattern: drawn
  // mark by mark, a dotted card cost thousands of points on every frame.
  if (fade == null) {
    final tile = _patternTile(p, step);
    if (tile != null) {
      final scale = tile.extent / tile.image.width;
      final matrix = Matrix4.identity();
      if (p.angle != 0) {
        matrix
          ..translateByDouble(rect.center.dx, rect.center.dy, 0, 1)
          ..rotateZ(p.angle * math.pi / 180)
          ..translateByDouble(-rect.center.dx, -rect.center.dy, 0, 1);
      }
      matrix
        ..translateByDouble(rect.left, rect.top, 0, 1)
        ..scaleByDouble(scale, scale, 1, 1);
      canvas.drawRect(
          rect,
          Paint()
            ..shader = ImageShader(tile.image, TileMode.repeated, TileMode.repeated, matrix.storage,
                filterQuality: FilterQuality.medium));
      return;
    }
  }
  final paint = Paint()
    ..color = p.color
    ..isAntiAlias = false;
  if (fade != null) paint.shader = fade;
  final size = p.size;
  canvas.save();
  canvas.clipRect(rect);
  if (p.angle != 0) {
    canvas.translate(rect.center.dx, rect.center.dy);
    canvas.rotate(p.angle * math.pi / 180);
    canvas.translate(-rect.center.dx, -rect.center.dy);
  }
  // Rotated patterns cover the box's diagonal.
  final cover = p.angle == 0
      ? rect
      : Rect.fromCenter(
          center: rect.center, width: rect.longestSide * 1.5, height: rect.longestSide * 1.5);
  switch (p.type) {
    case 'lines' || 'scanlines':
      for (var y = cover.top; y < cover.bottom; y += step) {
        canvas.drawRect(Rect.fromLTWH(cover.left, y, cover.width, size), paint);
      }
    case 'grid':
      for (var y = cover.top; y < cover.bottom; y += step) {
        canvas.drawRect(Rect.fromLTWH(cover.left, y, cover.width, size), paint);
      }
      for (var x = cover.left; x < cover.right; x += step) {
        canvas.drawRect(Rect.fromLTWH(x, cover.top, size, cover.height), paint);
      }
    case 'dots':
      // At most about 100,000 dots, however fine the spacing.
      final dot = math.max(step, math.sqrt(cover.width * cover.height / 100000));
      final points = <Offset>[];
      for (var y = cover.top; y < cover.bottom; y += dot) {
        for (var x = cover.left; x < cover.right; x += dot) {
          points.add(Offset(x, y));
        }
      }
      canvas.drawPoints(PointMode.points, points, paint..strokeWidth = size);
    case 'stitch':
      // Dashed seams [spacing] in from the top and bottom, as on leather.
      final dash = math.max(2.0, size * 3);
      for (final y in [rect.top + step, rect.bottom - step - size]) {
        for (var x = rect.left + step; x < rect.right - step; x += dash * 2) {
          canvas.drawRect(Rect.fromLTWH(x, y, math.min(dash, rect.right - step - x), size), paint);
        }
      }
    case 'grain':
      // Uneven lines, as the grain of wood.
      final random = math.Random(7);
      for (var y = cover.top; y < cover.bottom; y += step * (0.5 + random.nextDouble())) {
        final alpha = 0.35 + random.nextDouble() * 0.65;
        canvas.drawRect(
            Rect.fromLTWH(cover.left, y, cover.width, size * (0.6 + random.nextDouble() * 0.8)),
            Paint()
              ..color = p.color.withValues(alpha: p.color.a * alpha)
              ..shader = fade);
      }
    case 'noise':
      // Fine grain, as of sand or paper: one small tile drawn once and
      // repeated, so a card costs a single rectangle.
      if (noiseShader(p.color, spacing: step, size: size) case final grain?) {
        canvas.drawRect(cover, Paint()..shader = grain);
      }
    case 'checker':
      final path = Path();
      var row = 0;
      for (var y = cover.top; y < cover.bottom; y += step, row++) {
        for (var x = cover.left + (row.isOdd ? step : 0); x < cover.right; x += step * 2) {
          path.addRect(Rect.fromLTWH(x, y, step, step));
        }
      }
      canvas.drawPath(path, paint);
  }
  canvas.restore();
}

/// Pattern tiles drawn so far, by what they look like, the latest used
/// last. The Skins page shows every built-in skin at once, about a hundred
/// different tiles: with room for fewer, each repaint of the page (a card
/// lifting under the pointer) drew every tile again as a new GPU picture,
/// faster than they were freed, until the graphics memory ran out and the
/// app was ended. So the cache holds what is in use, by size, and only
/// the least recently used tile leaves it.
final _patternTiles = <(String, Color, double, double), ({ui.Image image, double extent})>{};
int _patternTileBytes = 0;

/// How many pattern and grain tiles have been drawn, for tests.
@visibleForTesting
int skinTilesDrawn = 0;

/// At most this much of tiles kept ([_patternTiles]); a tile is at most
/// 512 × 512 pixels, most are under 128 × 128.
const _patternTileBudget = 32 << 20;

/// [cache]'s entry for [key], moved to the end as the latest used.
V? _used<K, V>(Map<K, V> cache, K key) {
  final value = cache.remove(key);
  if (value != null) cache[key] = value;
  return value;
}

/// How many device pixels a tile has for each logical one, so marks stay
/// crisp on high-density screens.
const _tileScale = 2.0;

/// One repeating tile of [p] with marks [step] apart, a whole number of
/// periods wide and high ([extent] logical pixels); null for patterns that
/// do not repeat (stitch, grain) or are drawn their own way (noise), and
/// while the tile is still being made ([_make]).
({ui.Image image, double extent})? _patternTile(PatternPaint p, double step) {
  final period = switch (p.type) {
    'lines' || 'scanlines' || 'grid' || 'dots' => step,
    'checker' => step * 2,
    _ => null,
  };
  if (period == null) return null;
  final key = (p.type, p.color, step, p.size);
  final cached = _used(_patternTiles, key);
  if (cached != null) return cached;
  if (_making.containsKey(key)) {
    _tilesMissing++;
    return null;
  }
  // At least 32 pixels across, so the tile is not repeated too often,
  // and at most 256; a spacing wider than that has few marks to draw.
  const most = 256.0;
  if (period > most) return null;
  final extent = period * math.min(math.max(1, (32 / period).ceil()), (most / period).floor());
  final pixels = (extent * _tileScale).round();
  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder, Rect.fromLTWH(0, 0, pixels.toDouble(), pixels.toDouble()))
    ..scale(pixels / extent);
  final paint = Paint()
    ..color = p.color
    ..isAntiAlias = false;
  final size = p.size;
  switch (p.type) {
    case 'lines' || 'scanlines':
      for (var y = 0.0; y < extent; y += step) {
        canvas.drawRect(Rect.fromLTWH(0, y, extent, size), paint);
      }
    case 'grid':
      for (var y = 0.0; y < extent; y += step) {
        canvas.drawRect(Rect.fromLTWH(0, y, extent, size), paint);
      }
      for (var x = 0.0; x < extent; x += step) {
        canvas.drawRect(Rect.fromLTWH(x, 0, size, extent), paint);
      }
    case 'dots':
      // A dot is centred on its point, so the ones on the tile's far edges
      // are drawn too: each holds the half the near edge cuts off.
      final points = <double>[];
      for (var y = 0.0; y <= extent + 0.001; y += step) {
        for (var x = 0.0; x <= extent + 0.001; x += step) {
          points
            ..add(x)
            ..add(y);
        }
      }
      canvas.drawRawPoints(
          PointMode.points, Float32List.fromList(points), paint..strokeWidth = size);
    case 'checker':
      final path = Path();
      var row = 0;
      for (var y = 0.0; y < extent; y += step, row++) {
        for (var x = row.isOdd ? step : 0.0; x < extent; x += step * 2) {
          path.addRect(Rect.fromLTWH(x, y, step, step));
        }
      }
      canvas.drawPath(path, paint);
  }
  _make(key, recorder.endRecording(), pixels, (image) {
    final bytes = pixels * pixels * 4;
    while (_patternTiles.isNotEmpty && _patternTileBytes + bytes > _patternTileBudget) {
      final oldest = _patternTiles.remove(_patternTiles.keys.first)!;
      _patternTileBytes -= oldest.image.width * oldest.image.height * 4;
    }
    _patternTileBytes += bytes;
    _patternTiles[key] = (image: image, extent: extent);
  });
  return null;
}

/// Tiles being made, by their cache key.
final _making = <Object, Future<void>>{};

/// How many times a tile was asked for before it was made, so whoever
/// records what it drew ([SurfacePainter], [ScenePainter]) can tell the
/// recording lacks one and must not be kept.
int _tilesMissing = 0;
int get skinTilesMissing => _tilesMissing;

/// Counted up each time a tile has been made, so what was drawn without it
/// is drawn again.
final skinTilesMade = ValueNotifier<int>(0);

/// Makes [picture] into a [pixels] square image off the UI thread and hands
/// it to [keep]. An image made with [ui.Picture.toImageSync] is only made
/// when it is first drawn, and an [ImageShader] holding one made it on the
/// UI thread (comparing two shaders asks each for its image) while the
/// raster thread used the same graphics cache: on Windows that freed
/// textures under the raster thread and ended the app (flutter/flutter#195888).
void _make(Object key, ui.Picture picture, int pixels, void Function(ui.Image) keep) {
  _tilesMissing++;
  if (_making.containsKey(key)) {
    picture.dispose();
    return;
  }
  skinTilesDrawn++;
  _making[key] = _image(key, picture, pixels, keep);
}

Future<void> _image(
    Object key, ui.Picture picture, int pixels, void Function(ui.Image) keep) async {
  try {
    keep(await picture.toImage(pixels, pixels));
    skinTilesMade.value++;
  } on Object catch (error) {
    debugPrint('A skin tile could not be made: $error');
  } finally {
    picture.dispose();
    _making.removeWhere((k, _) => k == key);
  }
}

/// Waits for the tiles being made, for tests.
@visibleForTesting
Future<void> skinTilesSettled() => Future.wait(_making.values.toList());

/// Grain tiles drawn so far, the latest used last; like [_patternTiles],
/// room for every skin on the Skins page (256 KiB each).
final _noiseTiles = <(Color, double, double), ImageShader>{};
const _noiseTileCount = 96;

/// A repeating tile of grains of [color], about [spacing] apart and [size]
/// across, each a little lighter or stronger than the next. Drawn at twice
/// the size and scaled down, so grains stay crisp on high-density screens.
/// Null while the tile is being made ([_make]).
ImageShader? noiseShader(Color color, {required double spacing, required double size}) {
  if (!spacing.isFinite || spacing < 1) spacing = 1;
  final key = (color, spacing, size);
  final cached = _used(_noiseTiles, key);
  if (cached != null) return cached;
  if (_making.containsKey(key)) {
    _tilesMissing++;
    return null;
  }
  const tile = 128.0;
  const scale = 2.0;
  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder)..scale(scale);
  final random = math.Random(11);
  final count = (tile * tile / (spacing * spacing)).round().clamp(1, 20000);
  // Four strengths, one call each.
  final buckets = List.generate(4, (_) => <double>[]);
  for (var i = 0; i < count; i++) {
    buckets[random.nextInt(4)].addAll([random.nextDouble() * tile, random.nextDouble() * tile]);
  }
  for (var b = 0; b < buckets.length; b++) {
    canvas.drawRawPoints(
        PointMode.points,
        Float32List.fromList(buckets[b]),
        Paint()
          ..color = color.withValues(alpha: color.a * (0.25 + b * 0.25))
          ..strokeWidth = size
          ..strokeCap = StrokeCap.round);
  }
  _make(key, recorder.endRecording(), (tile * scale).round(), (image) {
    if (_noiseTiles.length >= _noiseTileCount) _noiseTiles.remove(_noiseTiles.keys.first);
    _noiseTiles[key] = ImageShader(image, TileMode.repeated, TileMode.repeated,
        (Matrix4.identity()..scaleByDouble(1 / scale, 1 / scale, 1, 1)).storage,
        filterQuality: FilterQuality.medium);
  });
  return null;
}

/// Lets go of every kept pattern and grain tile and recorded surface, after
/// the Skins page (which keeps those of every skin) has closed. Nothing is
/// disposed here: a picture still on screen holds what it uses until it is
/// drawn again.
void trimSkinPaintCaches() {
  _patternTiles.clear();
  _patternTileBytes = 0;
  _noiseTiles.clear();
  SurfacePainter._trim();
}

/// A box drawn as a [SkinSurface]: shadow, glow, fill, shine, bevel and
/// border, inside [radius] unless the surface sets its own.
/// How clear the glass of a glass skin is drawn, 0.3 to 1: its own look at 1.
abstract final class SkinGlass {
  static double opacity = 1;
  static const min = 0.3;

  /// How much of a skin's page colour stays over the backdrop under the
  /// pages ([Skin.veil]): all of it down to the clearest glass the skin
  /// keeps readable ([Skin.glassMin]), less below that.
  static double thinning(Skin skin) =>
      skin.glass && opacity < skin.glassMin ? opacity / skin.glassMin : 1;
}

class SurfaceDecoration extends Decoration {
  /// [surface] in [context]'s 护眼暖色.
  /// Seeing the desktop, the bars round the pages are drawn at the
  /// glass's alpha ([GlassLook]) instead of a glass skin's own clarity.
  factory SurfaceDecoration.of(BuildContext context, SkinSurface surface, {double radius = 0}) {
    final glass = surface.frame ? context.glass : null;
    return SurfaceDecoration(surface,
        radius: radius,
        warmth: context.pictureWarmth,
        clarity: glass?.alpha ?? (surface.glass ? SkinGlass.opacity : 1),
        plain: lowResourceMode || FramePressure.on);
  }

  const SurfaceDecoration(this.surface,
      {this.radius = 0, this.warmth, this.clarity = 1, this.plain = false});
  final SkinSurface surface;
  final double radius;

  /// 护眼暖色's tint, multiplied into everything drawn.
  final Color? warmth;

  /// How much of the fill is drawn: below 1 the backdrop shows through.
  final double clarity;

  /// 低占用模式, or frames running late ([FramePressure]): the fill's
  /// patterns and grain are left out, its colours kept.
  final bool plain;

  double get _radius => surface.radius ?? radius;

  @override
  EdgeInsetsGeometry get padding => EdgeInsets.all(surface.bevel != null
      ? surface.bevel!.width * (surface.bevel!.innerLight != null ? 2 : 1)
      : 0);

  @override
  Path getClipPath(Rect rect, TextDirection textDirection) =>
      Path()..addRRect(RRect.fromRectAndRadius(rect, Radius.circular(_radius)));

  @override
  bool hitTest(Size size, Offset position, {TextDirection? textDirection}) => true;

  @override
  BoxPainter createBoxPainter([VoidCallback? onChanged]) => SurfacePainter(this, onChanged);

  @override
  bool operator ==(Object other) =>
      other is SurfaceDecoration &&
      identical(other.surface, surface) &&
      other.radius == radius &&
      other.warmth == warmth &&
      other.clarity == clarity &&
      other.plain == plain;

  @override
  int get hashCode => Object.hash(identityHashCode(surface), radius, warmth, clarity, plain);
}

/// Paints a [SurfaceDecoration], from a recording kept for its look and size.
class SurfacePainter extends BoxPainter {
  SurfacePainter(this.decoration, [super.onChanged]);
  final SurfaceDecoration decoration;

  /// Listening for a tile the last recording lacked, to paint again.
  bool _waiting = false;

  /// Surfaces drawn so far, by look and size, most recent last. A page
  /// shows many boxes alike (a grid of cards, a row of buttons): each is
  /// recorded once and then placed as a whole, instead of its shadows,
  /// gradients and edges being recorded again for every card on every
  /// paint, which cost a card half a millisecond. The Skins page alone
  /// shows about six hundred (every skin's bars, card and buttons, light
  /// and dark), so they are kept by size, with room for them all: kept by
  /// number, 48 of them, every repaint of the page recorded each again.
  static final _drawn = <(SurfaceDecoration, Size), ui.Picture>{};
  static int _drawnBytes = 0;
  static const _keptBytes = 16 << 20;

  static void _trim() {
    _drawn.clear();
    _drawnBytes = 0;
  }

  /// How many surfaces have been recorded, for tests.
  @visibleForTesting
  static int recordings = 0;

  @override
  void paint(Canvas canvas, Offset offset, ImageConfiguration configuration) {
    final size = configuration.size;
    if (size == null || size.isEmpty) return;
    final key = (decoration, size);
    var picture = _drawn.remove(key);
    if (picture == null) {
      recordings++;
      final missing = _tilesMissing;
      final recorder = ui.PictureRecorder();
      _paint(Canvas(recorder), Offset.zero & size);
      picture = recorder.endRecording();
      if (_tilesMissing != missing) {
        // Drawn without a tile still being made: not kept, and drawn
        // again once the tile is there.
        if (!_waiting && onChanged != null) {
          _waiting = true;
          skinTilesMade.addListener(_tileMade);
        }
      } else {
        final bytes = picture.approximateBytesUsed;
        while (_drawn.isNotEmpty && _drawnBytes + bytes > _keptBytes) {
          _drawnBytes -= _drawn.remove(_drawn.keys.first)!.approximateBytesUsed;
        }
        _drawnBytes += bytes;
        _drawn[key] = picture;
      }
    } else {
      _drawn[key] = picture;
    }
    canvas.save();
    canvas.translate(offset.dx, offset.dy);
    canvas.drawPicture(picture);
    canvas.restore();
  }

  void _tileMade() {
    _stopWaiting();
    onChanged?.call();
  }

  void _stopWaiting() {
    if (!_waiting) return;
    _waiting = false;
    skinTilesMade.removeListener(_tileMade);
  }

  @override
  void dispose() {
    _stopWaiting();
    super.dispose();
  }

  void _paint(Canvas canvas, Rect rect) {
    if (decoration.warmth case final tint?) {
      canvas.saveLayer(
          rect.inflate(24), Paint()..colorFilter = ColorFilter.mode(tint, BlendMode.modulate));
      paintSurface(canvas, rect, decoration.surface, decoration._radius,
          clarity: decoration.clarity, plain: decoration.plain);
      canvas.restore();
    } else {
      paintSurface(canvas, rect, decoration.surface, decoration._radius,
          clarity: decoration.clarity, plain: decoration.plain);
    }
  }
}

/// Paints [s] into [rect] with corners of [radius]; [plain] leaves out
/// the fill's patterns and grain.
void paintSurface(Canvas canvas, Rect rect, SkinSurface s, double radius,
    {double clarity = 1, bool plain = false}) {
  final rrect = RRect.fromRectAndRadius(rect, Radius.circular(radius));
  for (final shadow in s.shadows) {
    canvas.drawRRect(rrect.shift(shadow.offset).inflate(shadow.spreadRadius), shadow.toPaint());
  }
  if (s.glow case final glow?) {
    canvas.drawRRect(
        rrect.inflate(1),
        Paint()
          ..color = glow
          ..maskFilter = const MaskFilter.blur(BlurStyle.outer, 10));
  }
  // Clearer glass: the fill, shine and bevel drawn at [clarity]; the edges
  // stay as they are so the pane keeps its shape.
  if (clarity < 1) {
    canvas.saveLayer(rect, Paint()..color = Color.fromRGBO(0, 0, 0, clarity));
  } else {
    canvas.save();
  }
  if (radius > 0) canvas.clipRRect(rrect);
  for (final layer in s.fill) {
    if (plain && layer is PatternPaint) continue;
    paintSkinLayer(canvas, rect, layer);
  }
  if (s.gloss > 0) {
    // The shine of gel: a white wash over the top half, brightest at the top.
    // Rounded gel keeps the shine off its curved sides; a square bar is lit
    // edge to edge, or its ends look a different colour.
    final inset = radius <= 0 ? 0.0 : math.min(rect.width * 0.04, radius);
    final shine = Rect.fromLTRB(
        rect.left + inset, rect.top + 1, rect.right - inset, rect.top + rect.height * 0.5);
    final r = math.min(radius, shine.height);
    canvas.drawRRect(
      RRect.fromRectAndCorners(shine,
          topLeft: Radius.circular(r),
          topRight: Radius.circular(r),
          bottomLeft: Radius.circular(r * 0.5),
          bottomRight: Radius.circular(r * 0.5)),
      Paint()
        ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Colors.white.withValues(alpha: 0.9 * s.gloss),
            Colors.white.withValues(alpha: 0.12 * s.gloss)
          ],
        ).createShader(shine),
    );
  }
  if (s.bevel case final b?) _paintBevel(canvas, rect, b);
  canvas.restore();
  if (s.border case final color?) {
    final w = s.borderWidth;
    final paint = Paint()..color = color;
    final sides = s.borderSides;
    if (sides == null) {
      canvas.drawRRect(
          rrect.deflate(w / 2),
          Paint()
            ..color = color
            ..style = PaintingStyle.stroke
            ..strokeWidth = w);
    } else {
      if (sides.contains('top')) {
        canvas.drawRect(Rect.fromLTWH(rect.left, rect.top, rect.width, w), paint);
      }
      if (sides.contains('bottom')) {
        canvas.drawRect(Rect.fromLTWH(rect.left, rect.bottom - w, rect.width, w), paint);
      }
      if (sides.contains('left')) {
        canvas.drawRect(Rect.fromLTWH(rect.left, rect.top, w, rect.height), paint);
      }
      if (sides.contains('right')) {
        canvas.drawRect(Rect.fromLTWH(rect.right - w, rect.top, w, rect.height), paint);
      }
    }
  }
}

void _paintBevel(Canvas canvas, Rect rect, SkinBevel b) {
  void edge(Rect r, double w, Color topLeft, Color bottomRight) {
    final light = Paint()
      ..color = topLeft
      ..isAntiAlias = false;
    final dark = Paint()
      ..color = bottomRight
      ..isAntiAlias = false;
    canvas.drawRect(Rect.fromLTWH(r.left, r.top, r.width, w), light);
    canvas.drawRect(Rect.fromLTWH(r.left, r.top, w, r.height), light);
    canvas.drawRect(Rect.fromLTWH(r.left, r.bottom - w, r.width, w), dark);
    canvas.drawRect(Rect.fromLTWH(r.right - w, r.top, w, r.height), dark);
  }

  final w = b.width;
  final (outerLight, outerDark) = b.sunk ? (b.dark, b.light) : (b.light, b.dark);
  edge(rect, w, outerLight, outerDark);
  if (b.innerLight != null && b.innerDark != null) {
    final (innerLight, innerDark) =
        b.sunk ? (b.innerDark!, b.innerLight!) : (b.innerLight!, b.innerDark!);
    edge(rect.deflate(w), w, innerLight, innerDark);
  }
}

/// [SkinPaint] layers filling their box, pictures included.
class SkinLayers extends StatelessWidget {
  const SkinLayers(this.layers, {super.key});
  final List<SkinPaint> layers;

  @override
  Widget build(BuildContext context) => Stack(fit: StackFit.expand, children: [
        for (final layer in layers)
          if (layer is ImagePaint)
            // The image's own opacity, not an Opacity layer: no offscreen
            // pass for a picture the size of the window.
            LayoutBuilder(
                builder: (context, constraints) => Image(
                      image:
                          _decodedFor(layer, constraints, MediaQuery.devicePixelRatioOf(context)),
                      opacity: layer.opacity < 1 ? AlwaysStoppedAnimation(layer.opacity) : null,
                      // A new size keeps the old picture up until it is decoded,
                      // rather than leaving the window bare for a frame.
                      gaplessPlayback: true,
                      fit: switch (layer.fit) {
                        'contain' => BoxFit.contain,
                        'fill' => BoxFit.fill,
                        'tile' => BoxFit.none,
                        _ => BoxFit.cover,
                      },
                      repeat: layer.fit == 'tile' ? ImageRepeat.repeat : ImageRepeat.noRepeat,
                      alignment: layer.fit == 'tile' ? Alignment.topLeft : layer.focus,
                      errorBuilder: (_, __, ___) => const SizedBox.shrink(),
                    ))
          else
            CustomPaint(painter: _LayerPainter(layer)),
      ]);
}

/// A picture is decoded no bigger than the box shows it (in steps of 256
/// pixels, so resizing the window does not decode it again each time); a
/// photo straight from a camera would otherwise sit in memory at full
/// size. Tiles keep their own size.
ImageProvider _decodedFor(ImagePaint layer, BoxConstraints constraints, double pixelRatio) {
  final provider =
      layer.builtIn ? AssetImage(layer.path) as ImageProvider : skinFileImage(layer.path);
  if (layer.fit == 'tile' || !constraints.hasBoundedWidth || !constraints.hasBoundedHeight) {
    return provider;
  }
  int step(double length) => math.max(256, (length * pixelRatio / 256).ceil() * 256);
  return BoxDecodedImage(provider,
      width: step(constraints.maxWidth),
      height: step(constraints.maxHeight),
      cover: layer.fit != 'contain');
}

/// [image] decoded at the size it is drawn in a [width] × [height] box:
/// covering it (or filling it) when [cover], else fitting inside; never
/// larger than the picture itself.
class BoxDecodedImage extends ImageProvider<BoxDecodedKey> {
  const BoxDecodedImage(this.image,
      {required this.width, required this.height, required this.cover});
  final ImageProvider<Object> image;
  final int width;
  final int height;
  final bool cover;

  /// The decoded size of a [pictureWidth] × [pictureHeight] picture.
  static (int, int) sizeFor(int pictureWidth, int pictureHeight,
      {required int width, required int height, required bool cover}) {
    final across = width / pictureWidth, down = height / pictureHeight;
    final scale = math.min(1.0, cover ? math.max(across, down) : math.min(across, down));
    return (
      math.max(1, (pictureWidth * scale).round()),
      math.max(1, (pictureHeight * scale).round())
    );
  }

  // Answered at once when the picture's own key is, so a rebuild finds it
  // in the cache in the same frame and nothing flashes.
  @override
  Future<BoxDecodedKey> obtainKey(ImageConfiguration configuration) {
    BoxDecodedKey keyOf(Object inner) => BoxDecodedKey(inner, width, height, cover);
    final inner = image.obtainKey(configuration);
    if (inner is SynchronousFuture<Object>) {
      Object? found;
      unawaited(inner.then((key) => found = key));
      return SynchronousFuture(keyOf(found!));
    }
    return inner.then(keyOf);
  }

  // Equal providers: a rebuild with the same picture and size is not a
  // new picture to load.
  @override
  bool operator ==(Object other) =>
      other is BoxDecodedImage &&
      other.image == image &&
      other.width == width &&
      other.height == height &&
      other.cover == cover;

  @override
  int get hashCode => Object.hash(image, width, height, cover);

  @override
  ImageStreamCompleter loadImage(BoxDecodedKey key, ImageDecoderCallback decode) {
    Future<ui.Codec> sized(ui.ImmutableBuffer buffer,
            {ui.TargetImageSizeCallback? getTargetSize}) =>
        decode(buffer, getTargetSize: (pictureWidth, pictureHeight) {
          final (w, h) =
              sizeFor(pictureWidth, pictureHeight, width: width, height: height, cover: cover);
          return ui.TargetImageSize(width: w, height: h);
        });
    return image.loadImage(key.inner, sized);
  }
}

class BoxDecodedKey {
  const BoxDecodedKey(this.inner, this.width, this.height, this.cover);
  final Object inner;
  final int width;
  final int height;
  final bool cover;

  @override
  bool operator ==(Object other) =>
      other is BoxDecodedKey &&
      other.inner == inner &&
      other.width == width &&
      other.height == height &&
      other.cover == cover;

  @override
  int get hashCode => Object.hash(inner, width, height, cover);
}

class _LayerPainter extends CustomPainter {
  _LayerPainter(this.layer) : super(repaint: skinTilesMade);
  final SkinPaint layer;

  @override
  void paint(Canvas canvas, Size size) => paintSkinLayer(canvas, Offset.zero & size, layer);

  @override
  bool shouldRepaint(_LayerPainter old) => !identical(old.layer, layer);
}

/// The window's background and ornaments under [child], and those meant
/// to lie over everything above it.
/// Under 低占用模式 ([plain]) the ornaments are left out. 护眼暖色 tints
/// it all like the video.
class SkinBackdrop extends StatelessWidget {
  const SkinBackdrop(
      {super.key,
      required this.skin,
      required this.child,
      this.plain = false,
      this.pictures = true});
  final Skin skin;
  final Widget child;
  final bool plain;

  /// Whether the skin's background pictures, landscape and ornaments are
  /// drawn; without them only its page colour is.
  final bool pictures;

  @override
  Widget build(BuildContext context) {
    // Seeing the desktop, the window is glass in the skin's colours: its
    // pictures and ornaments would cover what shows through.
    final glass = context.glass;
    if (glass != null) {
      return Stack(
          fit: StackFit.expand, children: [GlassBackdrop(look: glass, plain: plain), child]);
    }
    final decorations = plain || !pictures ? const <SkinDecoration>[] : skin.decorations;
    final below = decorations.where((d) => !d.above).toList();
    final above = decorations.where((d) => d.above).toList();
    final warmth = context.pictureWarmth;
    Widget warm(Widget child) => warmth == null
        ? child
        : ColorFiltered(colorFilter: ColorFilter.mode(warmth, BlendMode.modulate), child: child);
    return Stack(fit: StackFit.expand, children: [
      RepaintBoundary(
          child: warm(_Kept(
              child: Stack(fit: StackFit.expand, children: [
        // Pure black in dark mode replaces the page of a skin that follows
        // the theme mode, as it does Lumtub's own.
        ColoredBox(
            color: skin.followsThemeMode && Theme.of(context).colorScheme.surface == Colors.black
                ? Colors.black
                : skin.colors.page),
        // Low resource mode keeps the colours and leaves out pictures,
        // which cost memory to decode.
        if (skin.background.isNotEmpty && pictures)
          SkinLayers(plain
              ? skin.background.where((layer) => layer is! ImagePaint).toList()
              : skin.background),
        if (below.isNotEmpty) CustomPaint(painter: SkinDecorationPainter(below)),
      ])))),
      child,
      if (above.isNotEmpty)
        IgnorePointer(
            child: RepaintBoundary(
                child: warm(_Kept(child: CustomPaint(painter: SkinDecorationPainter(above)))))),
    ]);
  }
}

/// Asks the engine to keep [child], the window's still background, as one
/// picture. Flutter draws the whole window again for every video frame
/// (60 times a second for a 60 fps video), and without the hint a skin's
/// page colour, picture, gradients and ornaments are each drawn over the
/// whole window every time; a weak GPU playing 60 fps video then has no
/// time left for the rest. Kept, they are one picture drawn once.
class _Kept extends StatelessWidget {
  const _Kept({required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) =>
      CustomPaint(painter: const _Nothing(), isComplex: true, child: child);
}

class _Nothing extends CustomPainter {
  const _Nothing();

  @override
  void paint(Canvas canvas, Size size) {}

  @override
  bool shouldRepaint(_Nothing old) => false;
}

/// A box drawn as [surface] (or nothing when null) round [child].
class SkinBox extends StatelessWidget {
  const SkinBox(
      {super.key, required this.surface, required this.child, this.radius = 0, this.padding});
  final SkinSurface? surface;
  final double radius;
  final EdgeInsetsGeometry? padding;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final s = surface;
    if (s == null) return padding == null ? child : Padding(padding: padding!, child: child);
    return DecoratedBox(
      decoration: SurfaceDecoration.of(context, s, radius: radius),
      child: padding == null ? child : Padding(padding: padding!, child: child),
    );
  }
}

class SkinDecorationPainter extends CustomPainter {
  // A scene stretched while the window was resized is drawn again at its
  // exact size once the resize rests.
  // Patterns and grain drawn before their tiles were made are drawn again
  // with them.
  SkinDecorationPainter(this.decorations)
      : super(repaint: Listenable.merge([ScenePainter.settled, skinTilesMade]));
  final List<SkinDecoration> decorations;

  /// How many times ornaments have been painted, for tests.
  @visibleForTesting
  static int paints = 0;

  @override
  void paint(Canvas canvas, Size size) {
    paints++;
    final rect = Offset.zero & size;
    for (final d in decorations) {
      switch (d) {
        case BubblesDecoration():
          _bubbles(canvas, size, d);
        case SparklesDecoration():
          _sparkles(canvas, size, d);
        case PerspectiveGridDecoration():
          _perspectiveGrid(canvas, size, d);
        case BeamDecoration():
          _beam(canvas, size, d);
        case WavesDecoration():
          _waves(canvas, size, d);
        case SceneDecoration(:final scene, :final night, :final seed):
          ScenePainter(SkinScene.byName(scene)!, night: night, seed: seed).paint(canvas, size);
        case PatternDecoration(:final paint, :final fade):
          final shader = switch (fade) {
            'top' => LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [paint.color.withValues(alpha: 0), paint.color]).createShader(rect),
            'bottom' => LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [paint.color, paint.color.withValues(alpha: 0)]).createShader(rect),
            _ => null,
          };
          _paintPattern(canvas, rect, paint, fade: shader);
      }
    }
  }

  void _bubbles(Canvas canvas, Size size, BubblesDecoration d) {
    final random = math.Random(d.seed);
    for (var i = 0; i < d.count; i++) {
      // Bubbles keep to the edges, where the content is thinnest.
      final edge = random.nextBool();
      // The left edge holds the side rail's labels, so bubbles there sit
      // just to its right.
      final x = edge
          ? (random.nextBool()
              ? 0.08 + random.nextDouble() * 0.08
              : 0.88 + random.nextDouble() * 0.12)
          : 0.08 + random.nextDouble() * 0.92;
      final y = edge
          ? random.nextDouble()
          : (random.nextBool() ? random.nextDouble() * 0.15 : 0.85 + random.nextDouble() * 0.15);
      final r = 8 + random.nextDouble() * 40;
      final c = Offset(x * size.width, y * size.height);
      final circle = Rect.fromCircle(center: c, radius: r);
      canvas.drawCircle(
          c,
          r,
          Paint()
            ..shader = RadialGradient(
              colors: [Colors.transparent, d.tint, Colors.white.withValues(alpha: 0.75)],
              stops: const [0.58, 0.82, 1],
            ).createShader(circle));
      canvas.drawCircle(
          c + Offset(-r * 0.35, -r * 0.4),
          r * 0.18,
          Paint()
            ..shader = RadialGradient(colors: [
              Colors.white.withValues(alpha: 0.95),
              Colors.white.withValues(alpha: 0)
            ]).createShader(
                Rect.fromCircle(center: c + Offset(-r * 0.35, -r * 0.4), radius: r * 0.18)));
    }
  }

  void _sparkles(Canvas canvas, Size size, SparklesDecoration d) {
    final random = math.Random(d.seed);
    for (var i = 0; i < d.count; i++) {
      final c = Offset(random.nextDouble() * size.width, random.nextDouble() * size.height * 0.6);
      final r = 4 + random.nextDouble() * 7;
      final path = Path()
        ..moveTo(c.dx, c.dy - r)
        ..quadraticBezierTo(c.dx, c.dy, c.dx + r, c.dy)
        ..quadraticBezierTo(c.dx, c.dy, c.dx, c.dy + r)
        ..quadraticBezierTo(c.dx, c.dy, c.dx - r, c.dy)
        ..quadraticBezierTo(c.dx, c.dy, c.dx, c.dy - r)
        ..close();
      if (d.glow case final glow?) {
        canvas.drawPath(
            path,
            Paint()
              ..color = glow
              ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 5));
      }
      canvas.drawPath(path, Paint()..color = d.color);
    }
  }

  void _perspectiveGrid(Canvas canvas, Size size, PerspectiveGridDecoration d) {
    final horizon = size.height * d.horizon;
    final floor = Rect.fromLTRB(0, horizon, size.width, size.height);
    final paint = Paint()
      ..strokeWidth = 1
      ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [d.color.withValues(alpha: 0), d.color]).createShader(floor);
    final vanish = Offset(size.width / 2, horizon);
    final spacing = d.spacing.isFinite ? math.max(d.spacing, 4.0) : 48.0;
    final lines = (size.width / spacing).ceil() * 3;
    for (var i = -lines; i <= lines; i++) {
      canvas.drawLine(vanish, Offset(size.width / 2 + i * spacing * 2, size.height), paint);
    }
    // Rows close up towards the horizon.
    for (var t = 1.0; t > 0.02; t *= 0.78) {
      final y = horizon + (size.height - horizon) * t;
      canvas.drawLine(Offset(0, y), Offset(size.width, y), paint);
    }
  }

  void _waves(Canvas canvas, Size size, WavesDecoration d) {
    final random = math.Random(d.seed);
    for (var i = 0; i < d.count; i++) {
      final base = size.height * d.position + (random.nextDouble() - 0.5) * size.height * 0.2;
      final amplitude = size.height * (0.04 + random.nextDouble() * 0.06);
      final thickness = size.height * (0.05 + random.nextDouble() * 0.08);
      final phase = random.nextDouble() * math.pi * 2;
      final turns = 0.6 + random.nextDouble() * 0.8;
      double y(double x, double shift) =>
          base + shift + math.sin(x / size.width * math.pi * 2 * turns + phase) * amplitude;
      const steps = 48;
      final top = Path()..moveTo(0, y(0, 0));
      final ribbon = Path()..moveTo(0, y(0, 0));
      for (var s = 1; s <= steps; s++) {
        final x = size.width * s / steps;
        top.lineTo(x, y(x, 0));
        ribbon.lineTo(x, y(x, 0));
      }
      for (var s = steps; s >= 0; s--) {
        final x = size.width * s / steps;
        ribbon.lineTo(
            x, y(x, thickness * (0.6 + 0.4 * math.cos(x / size.width * math.pi + phase))));
      }
      ribbon.close();
      final bounds = Rect.fromLTRB(0, base - amplitude, size.width, base + amplitude + thickness);
      canvas.drawPath(
          ribbon,
          Paint()
            ..shader = LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              colors: [d.color, d.color.withValues(alpha: 0)],
            ).createShader(bounds));
      canvas.drawPath(
          top,
          Paint()
            ..style = PaintingStyle.stroke
            ..strokeWidth = 1.5
            ..color = Colors.white.withValues(alpha: 0.7));
    }
  }

  void _beam(Canvas canvas, Size size, BeamDecoration d) {
    canvas.save();
    final center = Offset(size.width / 2, size.height * d.position);
    canvas.translate(center.dx, center.dy);
    canvas.rotate(d.angle * math.pi / 180);
    final band = Rect.fromCenter(
        center: Offset.zero, width: size.longestSide * 1.6, height: size.height * 0.4);
    canvas.drawRect(
        band,
        Paint()
          ..shader = LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [
              d.color.withValues(alpha: 0),
              d.color.withValues(alpha: d.color.a * 0.4),
              d.color,
              d.color.withValues(alpha: d.color.a * 0.4),
              d.color.withValues(alpha: 0)
            ],
            stops: const [0.3, 0.47, 0.5, 0.53, 0.7],
          ).createShader(band));
    canvas.restore();
  }

  // The lists are made again whenever the window's frame is built; the same
  // ornaments need no new paint of the whole window.
  @override
  bool shouldRepaint(SkinDecorationPainter old) => !listEquals(old.decorations, decorations);
}

/// A page's [bar] drawn on the skin's top bar, glass included, with its
/// text colour; Lumtub's own bar without a skin.
class SkinAppBar extends StatelessWidget implements PreferredSizeWidget {
  const SkinAppBar(this.bar, {super.key});
  final AppBar bar;

  @override
  Size get preferredSize => bar.preferredSize;

  @override
  Widget build(BuildContext context) {
    final skin = context.skin;
    final top = skin?.topBar;
    if (skin == null || top == null) return bar;
    final theme = Theme.of(context);
    return DecoratedBox(
      decoration: SurfaceDecoration.of(context, top),
      child: Theme(
        data: theme.copyWith(
            appBarTheme: theme.appBarTheme
                .copyWith(backgroundColor: Colors.transparent, foregroundColor: skin.topBarText)),
        // The bar's buttons repaint apart from the surface under them.
        child: RepaintBoundary(child: bar),
      ),
    );
  }
}
