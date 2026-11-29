import 'subtitle_cues.dart';

/// Plays silent stretches faster. While subtitles are shown, the stretches
/// between their lines are what is skipped: no one speaks there, even with
/// music playing, which a loudness threshold hears as sound. Without
/// subtitles, loudness decides: libmpv has no skip-silence of its own, so
/// an ffmpeg `silencedetect` filter is added to the audio chain and mpv's
/// `af-metadata` for it is read; the speed goes up while it reports
/// silence and returns to the viewer's at its end.
class SilenceSkipper {
  SilenceSkipper({this.boost = 4.0});

  /// The label of the filter in mpv's audio chain.
  static const label = 'lumtub_silence';

  /// The mpv property holding what the filter last reported.
  static const property = 'af-metadata/$label';

  /// What `af add` takes: quieter than -30 dB for half a second is silence.
  static const filter = '@$label:lavfi=[silencedetect=n=-30dB:d=0.5]';

  /// The speed during silence.
  final double boost;

  /// Whether silence is being skipped.
  bool enabled = false;

  /// The speed the viewer chose, which silence returns to.
  double userRate = 1.0;

  /// A stretch between lines shorter than this is played as it is.
  static const shortestGap = Duration(milliseconds: 1500);

  /// After a line ends, this much more at the viewer's speed, for its last
  /// sound.
  static const afterLine = Duration(milliseconds: 250);

  /// How long, at the viewer's speed, before a line the speed comes back.
  /// It is counted at the raised speed, as positions come only so often.
  static const beforeLine = Duration(milliseconds: 400);

  bool _boosted = false;

  /// Whether subtitle lines decide now rather than loudness.
  bool _byLines = false;

  /// Whether the speed is raised for silence now.
  bool get boosted => _boosted;

  /// Starts skipping, with [rate] as the viewer's speed.
  void enable(double rate) {
    enabled = true;
    userRate = rate;
    _boosted = false;
    _byLines = false;
  }

  /// Stops skipping; the speed to go back to when it was raised, else null.
  double? disable() {
    final back = _boosted ? userRate : null;
    enabled = false;
    _boosted = false;
    return back;
  }

  /// A new video starts at speed [rate], not in silence.
  void reset(double rate) {
    userRate = rate;
    _boosted = false;
    _byLines = false;
  }

  /// Whether [text], mpv's `af-metadata` for the filter, says silence
  /// started (true), ended (false) or says neither (null). The text is
  /// matched by its keys, so JSON or mpv's plain listing both read.
  static bool? silenceIn(String text) {
    if (text.contains('silence_end')) return false;
    if (text.contains('silence_start')) return true;
    return null;
  }

  /// [text] from the filter: the speed to set, or null to leave it.
  /// Ignored while subtitle lines decide.
  double? onMetadata(String text) {
    if (!enabled || _byLines) return null;
    switch (silenceIn(text)) {
      case true:
        if (_boosted || userRate >= boost) return null;
        _boosted = true;
        return boost;
      case false:
        if (!_boosted) return null;
        _boosted = false;
        return userRate;
      case null:
        return null;
    }
  }

  /// Playback is at [position] with subtitle [lines] (none when no
  /// subtitle is shown): the speed to set, or null to leave it.
  double? onLines(List<SubtitleCue> lines, Duration position) {
    if (!enabled) return null;
    if (lines.isEmpty) {
      if (!_byLines) return null;
      // The subtitle was turned off: loudness decides from here.
      _byLines = false;
      if (!_boosted) return null;
      _boosted = false;
      return userRate;
    }
    _byLines = true;
    final quiet = userRate < boost && between(lines, position, boost: boost);
    if (quiet == _boosted) return null;
    _boosted = quiet;
    return quiet ? boost : userRate;
  }

  /// Whether [position] is well between two of [lines] (or before the first
  /// or after the last), in a stretch of at least [shortestGap] with no
  /// line on screen, at [boost] times the speed.
  static bool between(List<SubtitleCue> lines, Duration position, {double boost = 1}) {
    if (lines.isEmpty) return false;
    final i = cueIndexAt(lines, position);
    // The latest end of the lines started by now: lines may overlap.
    var spoken = Duration.zero;
    for (var j = i; j >= 0 && j > i - 8; j--) {
      if (lines[j].end > spoken) spoken = lines[j].end;
    }
    final next = i + 1 < lines.length ? lines[i + 1].start : null;
    if (next != null && next - spoken < shortestGap) return false;
    final from = i < 0 ? Duration.zero : spoken + afterLine;
    if (position < from) return false;
    return next == null || position < next - beforeLine * boost;
  }

  /// mpv reports speed [rate]. True when the viewer chose it, so it is
  /// theirs to keep; false when it is only what this class set.
  bool observeRate(double rate) {
    if (!enabled) {
      userRate = rate;
      return true;
    }
    if (rate == boost) return false;
    if (_boosted) {
      if (rate == userRate) return false;
      _boosted = false;
    }
    userRate = rate;
    return true;
  }
}
