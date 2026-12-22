// Hover preview thumbnails for the progress bar. YouTube publishes
// "storyboards": sprite sheets of small frames, which yt-dlp lists among the
// formats (format_note "storyboard", ids sb0..sb3, ext mhtml).

import 'dart:async';
import 'dart:math';
import 'dart:ui' as ui;

import 'package:http/http.dart' as http;

import 'thumbnail_cache.dart';

/// One sprite sheet: its address and how much of the video it covers.
class StoryboardSheet {
  const StoryboardSheet(this.url, this.duration);
  final String url;
  final Duration duration;
}

/// Where a frame is: the sheet, and its row and column inside that sheet.
class StoryboardTile {
  const StoryboardTile(this.sheet, this.row, this.column);
  final int sheet;
  final int row;
  final int column;
}

class Storyboard {
  Storyboard(
      {required this.width,
      required this.height,
      required this.rows,
      required this.columns,
      required this.sheets,
      required this.interval});

  /// Size of one frame in pixels.
  final int width;
  final int height;
  final int rows;
  final int columns;
  final List<StoryboardSheet> sheets;

  /// Time between two frames.
  final Duration interval;

  int get tilesPerSheet => rows * columns;

  /// The middle storyboard of yt-dlp's `formats`: the widest one up to
  /// [target] pixels (sharp enough for a 160 px preview, small enough to
  /// download quickly), else the smallest above it. Null without any.
  static Storyboard? from(Map<String, dynamic> info, {int target = 200}) {
    final formats = info['formats'];
    if (formats is! List) return null;
    final candidates = <Storyboard>[
      for (final f in formats.whereType<Map<String, Object?>>())
        if (f['format_note'] == 'storyboard' || '${f['format_id']}'.startsWith('sb'))
          if (_parse(f) case final board?) board,
    ];
    if (candidates.isEmpty) return null;
    candidates.sort((a, b) => a.width.compareTo(b.width));
    return candidates.lastWhere((c) => c.width <= target, orElse: () => candidates.first);
  }

  /// The storyboard the core picked (crates/lumtub-player/src/resolved.rs):
  /// times in µs, sheets as [address, length].
  static Storyboard? fromCore(Map<String, dynamic> board) {
    try {
      return Storyboard(
        width: board['width'] as int,
        height: board['height'] as int,
        rows: board['rows'] as int,
        columns: board['columns'] as int,
        interval: Duration(microseconds: board['interval'] as int),
        sheets: [
          for (final s in (board['sheets'] as List<Object?>).cast<List<Object?>>())
            StoryboardSheet(s[0]! as String, Duration(microseconds: s[1]! as int))
        ],
      );
    } on TypeError {
      return null;
    }
  }

  static Storyboard? _parse(Map<String, Object?> f) {
    final width = f['width'], height = f['height'], rows = f['rows'], columns = f['columns'];
    if (width is! num || height is! num || rows is! num || columns is! num) return null;
    if (width <= 0 || height <= 0 || rows <= 0 || columns <= 0) return null;
    final fragments = f['fragments'];
    if (fragments is! List) return null;
    final sheets = <StoryboardSheet>[
      for (final fragment in fragments.whereType<Map<String, Object?>>())
        if (fragment case {'url': final String url, 'duration': final num duration}
            when duration > 0)
          StoryboardSheet(url, Duration(microseconds: (duration * 1e6).round())),
    ];
    if (sheets.isEmpty) return null;
    // yt-dlp's fps is frames per second; without it every sheet but the
    // last holds rows * columns frames.
    final fps = f['fps'];
    final perSheet = (rows * columns).toInt();
    final seconds =
        fps is num && fps > 0 ? 1 / fps : sheets.first.duration.inMicroseconds / 1e6 / perSheet;
    return Storyboard(
      width: width.toInt(),
      height: height.toInt(),
      rows: rows.toInt(),
      columns: columns.toInt(),
      sheets: sheets,
      interval: Duration(microseconds: max(1, (seconds * 1e6).round())),
    );
  }

  /// The frame shown at [time]; the first or last one outside the video.
  StoryboardTile tileAt(Duration time) {
    if (sheets.isEmpty) return const StoryboardTile(0, 0, 0);
    // The first sheet ending after [time], else the last: found by halves,
    // as this runs on every pointer move over the seek bar.
    var i = 0, last = sheets.length - 1;
    while (i < last) {
      final mid = (i + last) >> 1;
      if (time < _ends[mid]) {
        last = mid;
      } else {
        i = mid + 1;
      }
    }
    final start = i == 0 ? Duration.zero : _ends[i - 1];
    final index = ((time - start).inMicroseconds / interval.inMicroseconds).floor();
    // The last sheet is shorter than a full one.
    final count = min(tilesPerSheet,
        max(1, (sheets[i].duration.inMicroseconds / interval.inMicroseconds).ceil()));
    final tile = index.clamp(0, count - 1);
    return StoryboardTile(i, tile ~/ columns, tile % columns);
  }

  /// Where each sheet ends.
  late final List<Duration> _ends = () {
    var end = Duration.zero;
    return [for (final sheet in sheets) end += sheet.duration];
  }();
}

/// Downloads sprite sheets on demand and keeps the latest few decoded.
class StoryboardSheets {
  StoryboardSheets(this._http, {this.keep = 6});

  final http.Client _http;
  final int keep;
  final _images = <String, Future<ui.Image?>>{};

  /// The decoded sheet at [url]; null when it could not be fetched.
  Future<ui.Image?> sheet(String url) {
    final cached = _images.remove(url);
    if (cached != null) return _images[url] = cached;
    final future = _load(url);
    _images[url] = future;
    while (_images.length > keep) {
      // Not disposed: a preview may still be drawing it, and the garbage
      // collector frees it once nothing does.
      unawaited(_images.remove(_images.keys.first));
    }
    // A failure is not kept, so hovering again tries again.
    unawaited(future.then((image) {
      if (image == null && identical(_images[url], future)) unawaited(_images.remove(url));
    }));
    return future;
  }

  Future<ui.Image?> _load(String url) async {
    try {
      // In turn with thumbnails and under their size cap, read as it
      // arrives rather than buffered whole.
      final (status, body) = await CachedThumbnail.download(_http, Uri.parse(url))
          .timeout(const Duration(seconds: 15));
      if (status != 200 || body == null || body.isEmpty) return null;
      final codec = await ui.instantiateImageCodec(body);
      final frame = await codec.getNextFrame();
      codec.dispose();
      return frame.image;
    } catch (_) {
      return null;
    }
  }

  void clear() => _images.clear();
}
