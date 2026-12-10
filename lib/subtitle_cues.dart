import 'dart:convert';

import 'native_core.dart';

/// One line of a subtitle track with its time span.
typedef SubtitleCue = ({Duration start, Duration end, String text});

final _timing =
    RegExp(r'^\s*((?:\d+:)?\d{1,2}:\d{2}[.,]\d{1,3})\s+-->\s+((?:\d+:)?\d{1,2}:\d{2}[.,]\d{1,3})');
final _tag = RegExp(r'<[^>]*>|\{\\[^}]*\}');

/// The cues of a WebVTT or SRT file, in time order, each on one line.
/// Automatic captions repeat the line before as the first line of the next
/// cue; only new lines stay. Other formats give none. The native core
/// parses when it is there.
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
  return dartSubtitleCues(text);
}

/// [parseSubtitleCues] without the native core.
List<SubtitleCue> dartSubtitleCues(String text) {
  final cues = <SubtitleCue>[];
  String? previous;
  for (final block
      in text.replaceAll('\r\n', '\n').replaceAll('\r', '\n').split(RegExp(r'\n{2,}'))) {
    final lines = block.split('\n');
    final at = lines.indexWhere(_timing.hasMatch);
    if (at < 0) continue;
    final match = _timing.firstMatch(lines[at])!;
    var body = [
      for (final line in lines.skip(at + 1))
        if (_unescape(line.replaceAll(_tag, '')).trim() case final clean when clean.isNotEmpty)
          clean,
    ];
    final start = _time(match[1]!), end = _time(match[2]!);
    if (body.isNotEmpty && body.first == previous) {
      body = body.sublist(1);
      // Roll-up captions scroll the last line up on its own for a moment
      // before the next one comes in: it stays shown, with no gap in which
      // both subtitles blink out.
      if (body.isEmpty) {
        final last = cues.lastOrNull;
        if (last != null && start <= last.end && end > last.end) {
          cues.last = (start: last.start, end: end, text: last.text);
        }
        continue;
      }
    }
    if (body.isEmpty) continue;
    previous = body.last;
    cues.add((start: start, end: end, text: body.join(' ')));
  }
  cues.sort((a, b) => a.start.compareTo(b.start));
  return cues;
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

Duration _time(String text) {
  final parts = text.replaceAll(',', '.').split(':');
  final seconds = double.parse(parts.last);
  final minutes = int.parse(parts[parts.length - 2]);
  final hours = parts.length > 2 ? int.parse(parts[0]) : 0;
  return Duration(milliseconds: ((hours * 3600 + minutes * 60) * 1000 + seconds * 1000).round());
}

String _unescape(String text) => text
    .replaceAll('&nbsp;', ' ')
    .replaceAll('&lt;', '<')
    .replaceAll('&gt;', '>')
    .replaceAll('&amp;', '&');

/// A line of the main subtitle with what the second subtitle says while it
/// is spoken.
typedef PairedCue = ({SubtitleCue cue, String? second});

/// [main]'s cues with the [second] cues spoken with them. Where one second
/// line spans several main lines, as a translation joined into whole
/// sentences does, those main lines become one row, so each row reads as a
/// sentence beside its translation.
List<PairedCue> pairSubtitleCues(List<SubtitleCue> main, List<SubtitleCue> given) {
  if (given.isEmpty) return [for (final cue in main) (cue: cue, second: null)];
  // A sentence too short to share out shows whole on each of its lines:
  // those lines are one second line, so the sentence gets one row.
  final second = <SubtitleCue>[];
  for (final cue in given) {
    final last = second.lastOrNull;
    if (last != null &&
        last.text == cue.text &&
        cue.start - last.end <= const Duration(seconds: 1)) {
      second.last =
          (start: last.start, end: cue.end > last.end ? cue.end : last.end, text: last.text);
    } else {
      second.add(cue);
    }
  }
  final joinNext = List.filled(main.length, false);
  var from = 0;
  for (final other in second) {
    while (from < main.length && main[from].end <= other.start) {
      from++;
    }
    int? first, last;
    for (var i = from; i < main.length && main[i].start < other.end; i++) {
      final overlap = _overlap(main[i], other);
      // A brush at either end does not tie a main line to this one.
      if (overlap >= const Duration(milliseconds: 300) &&
          overlap * 10 >= (main[i].end - main[i].start) * 3) {
        first ??= i;
        last = i;
      }
    }
    if (first != null) {
      for (var i = first; i < last!; i++) {
        joinNext[i] = true;
      }
    }
  }
  final rows = <SubtitleCue>[];
  for (var i = 0; i < main.length; i++) {
    var row = main[i];
    // Overlapping lines could chain on; a row stays a sentence long.
    while (joinNext[i] && i + 1 < main.length && main[i + 1].end - row.start <= _longestRow) {
      i++;
      row = (start: row.start, end: main[i].end, text: joinCueText(row.text, main[i].text));
    }
    rows.add(row);
  }
  final out = <PairedCue>[];
  from = 0;
  final taken = List.filled(second.length, false);
  for (final cue in rows) {
    while (from < second.length && second[from].end <= cue.start) {
      from++;
    }
    final lines = <String>[];
    for (var j = from; j < second.length && second[j].start < cue.end; j++) {
      if (taken[j]) continue;
      final other = second[j];
      final overlap = _overlap(cue, other);
      // A second line belongs where most of it is spoken.
      if (overlap * 2 >= other.end - other.start || overlap >= const Duration(seconds: 1)) {
        lines.add(other.text);
        taken[j] = true;
      }
    }
    out.add((cue: cue, second: lines.isEmpty ? null : lines.reduce(joinCueText)));
  }
  // YouTube's translation of automatic captions often leaves a line empty
  // and puts its words in the next one: that line joins the next row.
  final joined = <PairedCue>[];
  for (var i = 0; i < out.length; i++) {
    var row = out[i];
    while (row.second == null &&
        i + 1 < out.length &&
        out[i + 1].second != null &&
        out[i + 1].cue.start - row.cue.end <= const Duration(seconds: 1) &&
        out[i + 1].cue.end - row.cue.start <= _longestRow) {
      i++;
      row = (
        cue: (
          start: row.cue.start,
          end: out[i].cue.end,
          text: joinCueText(row.cue.text, out[i].cue.text)
        ),
        second: out[i].second
      );
    }
    joined.add(row);
  }
  return joined;
}

const _longestRow = Duration(seconds: 30);

Duration _overlap(SubtitleCue a, SubtitleCue b) {
  final end = a.end < b.end ? a.end : b.end;
  final start = a.start > b.start ? a.start : b.start;
  return end > start ? end - start : Duration.zero;
}

/// [a] and [b] as one line: with a space between words, none between
/// Chinese or Japanese characters.
String joinCueText(String a, String b) {
  if (a.isEmpty || b.isEmpty) return a + b;
  return _wide.hasMatch(a[a.length - 1]) || _wide.hasMatch(b[0]) ? '$a$b' : '$a $b';
}

final _wide = RegExp(r'[　-ヿ㐀-鿿豈-﫿＀-￯]');

/// [rows] as a CSV file: start, end, the line and what the second subtitle
/// says with it, one row each, times as `h:mm:ss.mmm`. Starts with a byte
/// order mark, so spreadsheet programs read it as UTF-8.
String pairedCuesCsv(List<PairedCue> rows) {
  String time(Duration d) =>
      '${d.inHours}:${(d.inMinutes % 60).toString().padLeft(2, '0')}:${(d.inSeconds % 60).toString().padLeft(2, '0')}.${(d.inMilliseconds % 1000).toString().padLeft(3, '0')}';
  String field(String text) {
    final clean = text.replaceAll('\r\n', '\n');
    return RegExp(r'[",\n\r]').hasMatch(clean) || clean != clean.trim()
        ? '"${clean.replaceAll('"', '""')}"'
        : clean;
  }

  final out = StringBuffer('﻿start,end,text,translation\r\n');
  for (final row in rows) {
    out.write([time(row.cue.start), time(row.cue.end), field(row.cue.text), field(row.second ?? '')]
        .join(','));
    out.write('\r\n');
  }
  return out.toString();
}

/// [rows] joined into whole sentences for reading, as automatic captions
/// cut a sentence into many short lines: a row ends at the end of a
/// sentence once it has some length, at a pause, or when it grows past
/// about 320 letters (a Chinese or Japanese character counting three) or
/// 20 seconds. The second subtitle's words of each
/// row are joined the same way. One pass over the rows.
List<PairedCue> sentenceRows(List<PairedCue> rows) {
  const enough = 60, most = 320;
  const longest = Duration(seconds: 20), pause = Duration(milliseconds: 1500);
  final out = <PairedCue>[];
  SubtitleCue? cue;
  String? second;
  void flush() {
    if (cue != null) out.add((cue: cue!, second: second));
    cue = null;
    second = null;
  }

  for (final (i, row) in rows.indexed) {
    final now = cue;
    cue = now == null
        ? row.cue
        : (start: now.start, end: row.cue.end, text: joinCueText(now.text, row.cue.text));
    if (row.second case final words?) second = second == null ? words : joinCueText(second!, words);
    final text = cue!.text;
    final next = i + 1 < rows.length ? rows[i + 1].cue : null;
    // A Chinese or Japanese character says about as much as three letters.
    final size = text.length + 2 * _wide.allMatches(text).length;
    final ended = _sentenceEnd.hasMatch(text) && size >= enough;
    final paused = next == null || next.start - row.cue.end >= pause;
    if (ended || paused || size >= most || cue!.end - cue!.start >= longest) flush();
  }
  flush();
  return out;
}

final _sentenceEnd = RegExp(r'[.!?。！？…؟।][)"”’」』）]*$');
