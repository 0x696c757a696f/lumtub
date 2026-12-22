import 'dart:convert';

import 'native_core.dart';

/// One line of a subtitle track with its time span.
typedef SubtitleCue = ({Duration start, Duration end, String text});

/// The cues of a WebVTT or SRT file, in time order, each on one line.
/// Automatic captions repeat the line before as the first line of the next
/// cue; only new lines stay. Other formats give none, as does an app
/// without its native core.
List<SubtitleCue> parseSubtitleCues(String text) {
  final core = NativeCore.instance;
  final json = core?.take(core.withText(text, core.subtitleCues));
  if (json != null) {
    return [
      for (final cue in jsonDecode(json) as List)
        if (cue case [final int start, final int end, final String line])
          (start: Duration(milliseconds: start), end: Duration(milliseconds: end), text: line),
    ];
  }
  return const [];
}

/// [cues] as an SRT file.
String toSrt(List<SubtitleCue> cues) {
  String stamp(Duration d) {
    String two(int n, [int width = 2]) => n.toString().padLeft(width, '0');
    return '${two(d.inHours)}:${two(d.inMinutes % 60)}:${two(d.inSeconds % 60)},${two(d.inMilliseconds % 1000, 3)}';
  }

  final out = StringBuffer();
  for (final (i, cue) in cues.indexed) {
    out
      ..writeln(i + 1)
      ..writeln('${stamp(cue.start)} --> ${stamp(cue.end)}')
      ..writeln(cue.text)
      ..writeln();
  }
  return out.toString();
}

/// The cue shown at [position], else the last one before it; -1 before the first.
int cueIndexAt(List<SubtitleCue> cues, Duration position) {
  var low = 0, high = cues.length - 1, found = -1;
  while (low <= high) {
    final mid = (low + high) >> 1;
    if (cues[mid].start <= position) {
      found = mid;
      low = mid + 1;
    } else {
      high = mid - 1;
    }
  }
  return found;
}

/// A line of the main subtitle with what the second subtitle says while it
/// is spoken.
typedef PairedCue = ({SubtitleCue cue, String? second});

/// [main]'s cues with the [second] cues spoken with them. Where one second
/// line spans several main lines, as a translation joined into whole
/// sentences does, those main lines become one row, so each row reads as a
/// sentence beside its translation. Both tracks go to the native core in
/// one call (crates/lumtub-subtitle/src/subtitle_rows.rs); without it every
/// line stands alone.
List<PairedCue> pairSubtitleCues(List<SubtitleCue> main, List<SubtitleCue> second) {
  if (second.isEmpty) return [for (final cue in main) (cue: cue, second: null)];
  final rows = _rows({'ask': 'pair', 'main': _cuesJson(main), 'second': _cuesJson(second)});
  return rows ?? [for (final cue in main) (cue: cue, second: null)];
}

/// [a] and [b] as one line: with a space between words, none between
/// Chinese or Japanese characters.
String joinCueText(String a, String b) =>
    _ask({'ask': 'join', 'a': a, 'b': b})?['text'] as String? ??
    (a.isEmpty || b.isEmpty ? a + b : '$a $b');

/// [rows] as a CSV file: start, end, the line and what the second subtitle
/// says with it, one row each, times as `h:mm:ss.mmm`. Starts with a byte
/// order mark, so spreadsheet programs read it as UTF-8. Empty without the
/// native core.
String pairedCuesCsv(List<PairedCue> rows) =>
    _ask({'ask': 'csv', 'rows': _rowsJson(rows)})?['csv'] as String? ?? '';

/// [rows] joined into whole sentences for reading, as automatic captions
/// cut a sentence into many short lines: a row ends at the end of a
/// sentence once it has some length, at a pause, or when it grows past
/// about 320 letters (a Chinese or Japanese character counting three) or
/// 20 seconds. The second subtitle's words of each row are joined the same
/// way. One pass over the rows in the native core; without it the rows
/// stay as they are.
List<PairedCue> sentenceRows(List<PairedCue> rows) =>
    _rows({'ask': 'sentences', 'rows': _rowsJson(rows)}) ?? rows;

List<List<Object>> _cuesJson(List<SubtitleCue> cues) => [
      for (final c in cues) [c.start.inMilliseconds, c.end.inMilliseconds, c.text]
    ];

List<List<Object?>> _rowsJson(List<PairedCue> rows) => [
      for (final r in rows)
        [r.cue.start.inMilliseconds, r.cue.end.inMilliseconds, r.cue.text, r.second]
    ];

Map<String, dynamic>? _ask(Map<String, Object?> request) {
  final answer = NativeCore.instance?.subtitleRows(request);
  return answer == null || answer.isEmpty ? null : answer;
}

List<PairedCue>? _rows(Map<String, Object?> request) {
  if (_ask(request)?['rows'] case final List<Object?> rows) {
    return [
      for (final row in rows)
        if (row case [final int start, final int end, final String text, final String? second])
          (
            cue: (
              start: Duration(milliseconds: start),
              end: Duration(milliseconds: end),
              text: text
            ),
            second: second
          ),
    ];
  }
  return null;
}
