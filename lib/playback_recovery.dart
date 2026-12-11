import 'dart:async';

/// Decides when a video that stopped because of the network is reopened at
/// the same position, and when to give up and show the error.
class PlaybackRecovery {
  PlaybackRecovery(
      {this.maxAttempts = 3, this.window = const Duration(minutes: 2), DateTime Function()? clock})
      : _clock = clock ?? DateTime.now;

  final int maxAttempts;
  final Duration window;
  final DateTime Function() _clock;
  final _attempts = <DateTime>[];
  Duration? _position;
  DateTime? _observedAt;
  DateTime? _advancedAt;
  Duration _progress = Duration.zero;

  bool get awaitingProgress => _position != null;
  bool get stalled => awaitingProgress && _clock().difference(_advancedAt!) >= stallTimeout;

  /// How long buffering may stall during playback before reconnecting.
  static const stallTimeout = Duration(seconds: 20);

  /// Whether another attempt is allowed now; records it if so. Attempts
  /// older than [window] no longer count, so a long video can recover from
  /// several separate outages.
  bool tryAttempt({Duration position = Duration.zero}) {
    final now = _clock();
    _attempts.removeWhere((time) => now.difference(time) > window);
    if (_attempts.length >= maxAttempts) return false;
    _attempts.add(now);
    _position = position;
    _observedAt = now;
    _advancedAt = now;
    _progress = Duration.zero;
    return true;
  }

  /// Opening or seeking to the resume point is not playback. Count only
  /// decoded, advancing playback; a seek starts the observation again.
  bool observeProgress(Duration position,
      {required bool playing, required bool buffering, required bool decoded, double rate = 1}) {
    final previous = _position;
    if (previous == null) return false;
    final now = _clock();
    final elapsed = now.difference(_observedAt!);
    final advance = position - previous;
    _position = position;
    _observedAt = now;
    final maximumAdvance = Duration(microseconds: (elapsed.inMicroseconds * rate).round()) +
        const Duration(milliseconds: 500);
    if (!playing || buffering || !decoded || advance < Duration.zero || advance > maximumAdvance) {
      _progress = Duration.zero;
      return false;
    }
    if (advance == Duration.zero) return false;
    _advancedAt = now;
    _progress += advance;
    if (_progress < const Duration(seconds: 10)) return false;
    reset();
    return true;
  }

  void cancelPending() {
    _position = null;
    _observedAt = null;
    _advancedAt = null;
    _progress = Duration.zero;
  }

  void reset() {
    _attempts.clear();
    cancelPending();
  }

  /// mpv reaches the end of a stream it can no longer read as if the video
  /// had finished; a real ending is within a few seconds of the duration.
  static bool endedEarly(Duration position, Duration duration) =>
      duration > const Duration(seconds: 30) &&
      position > Duration.zero &&
      position < duration - const Duration(seconds: 5);

  static final _network = RegExp(
    r'http|tcp|tls|ssl|network|connection|connect|timed? ?out|failed to open|unreachable|host|403|404|410|5\d\d|stream ended',
    caseSensitive: false,
  );

  /// Errors from reading the stream, as opposed to a broken subtitle or
  /// filter, which leave the video playing.
  static bool isNetworkError(String message) =>
      !message.toLowerCase().contains('sub') && _network.hasMatch(message);

  // DXGI_ERROR_DEVICE_REMOVED, _HUNG and _RESET.
  static final _deviceLost = RegExp(r'\b887a000[567]\b', caseSensitive: false);

  /// Whether an mpv log line says the graphics device went away, as after
  /// a driver reset: hardware-decoded frames can no longer reach the
  /// picture, which then flickers or freezes until the output is made again.
  /// VideoToolbox's decoder session was invalidated (kVTInvalidSessionErr),
  /// as iOS does to an app's sessions while it is in the background.
  static bool decoderSessionLost(String text) =>
      text.contains('invalid session') || text.contains('-12903');

  /// Android released the MediaCodec instance under mpv: the system took
  /// it back for another app or a newer instance, as some phones do after a
  /// full screen change or a long background. Every call on it fails from
  /// then on; a new decoder fixes it, opening the stream again does not.
  static bool mediaCodecReleased(String text) =>
      text.contains('IllegalStateException') &&
      (text.contains('Released state') ||
          text.contains('Pending dequeue output buffer request cancelled'));

  static bool graphicsLost(String text) =>
      text.contains('Mapping hardware decoded surface failed') || _deviceLost.hasMatch(text);
}

/// Frames the decoder failed on: three within 10 s say the video data
/// broke. Only the last three are kept, so a flood of errors costs O(1) a
/// line, and errors older than 10 s never count: a flood a minute ago must
/// not open the next video again as soon as it logs anything.
class DecodeErrors {
  DecodeErrors({DateTime Function()? clock}) : _clock = clock ?? DateTime.now;

  final DateTime Function() _clock;
  final _at = <DateTime>[];

  static const window = Duration(seconds: 10);

  /// Counts one failed frame.
  void add() {
    if (_at.length >= 3) _at.removeAt(0);
    _at.add(_clock());
  }

  /// Whether three frames failed within the last 10 s.
  bool get broken {
    final now = _clock();
    _at.removeWhere((at) => now.difference(at) > window);
    return _at.length >= 3;
  }

  void clear() => _at.clear();
}

/// Where to reopen a video after its stream failed. mpv that can no longer
/// read a stream may jump to its end before it reports the video finished;
/// the place before that jump is where the viewer was.
class ResumePoint {
  ResumePoint({DateTime Function()? clock}) : _clock = clock ?? DateTime.now;

  final DateTime Function() _clock;
  Duration _position = Duration.zero;
  DateTime? _observedAt;
  Duration? _beforeJump;
  DateTime? _jumpedAt;

  /// How long after a jump a failure is still taken to have caused it.
  static const window = Duration(seconds: 15);

  /// The last position seen, jump or not.
  Duration get current => _position;

  /// Where playback was before a recent jump forward, else [current].
  Duration get beforeFailure {
    final jumpedAt = _jumpedAt;
    if (jumpedAt == null || _clock().difference(jumpedAt) > window) return _position;
    return _beforeJump!;
  }

  void start(Duration position) {
    _position = position;
    _observedAt = null;
    _beforeJump = null;
    _jumpedAt = null;
  }

  void observe(Duration position, {double rate = 1}) {
    final now = _clock();
    final observedAt = _observedAt;
    if (observedAt != null) {
      final elapsed = now.difference(observedAt);
      final allowed = Duration(microseconds: (elapsed.inMicroseconds * rate).round()) +
          const Duration(seconds: 2);
      final jumpedAt = _jumpedAt;
      final recentJump = jumpedAt != null && now.difference(jumpedAt) <= window;
      // A seek by the viewer looks the same; within [window] the earliest
      // place counts, so a failure soon after a seek resumes before it.
      if (position - _position > allowed && !recentJump) {
        _beforeJump = _position;
        _jumpedAt = now;
      }
    }
    _position = position;
    _observedAt = now;
  }
}

/// Says once per video when its playback has settled: frames decoded and
/// advancing for [needed] without buffering, with [ahead] already buffered
/// or the rest of the video in. Work that would compete with the start of
/// playback, such as resolving the next video, waits for it.
class SettledPlayback {
  SettledPlayback(
      {this.needed = const Duration(seconds: 5), this.ahead = const Duration(seconds: 10)});

  final Duration needed;
  final Duration ahead;
  bool _waiting = false;
  Duration? _position;
  Duration _progress = Duration.zero;

  /// Starts watching a video that is opening.
  void start() {
    _waiting = true;
    _position = null;
    _progress = Duration.zero;
  }

  /// Nothing is played any more, so nothing settles.
  void stop() => _waiting = false;

  /// Whether playback settled with this position; true only once.
  bool observe(Duration position,
      {required bool playing,
      required bool buffering,
      required bool decoded,
      required Duration buffered,
      Duration duration = Duration.zero}) {
    if (!_waiting) return false;
    final previous = _position;
    _position = position;
    if (previous == null) return false;
    final advance = position - previous;
    // A seek or a stall starts the count again.
    if (!playing ||
        buffering ||
        !decoded ||
        advance < Duration.zero ||
        advance > const Duration(seconds: 2)) {
      _progress = Duration.zero;
      return false;
    }
    _progress += advance;
    if (_progress < needed) return false;
    final toEnd = duration > Duration.zero && buffered >= duration - const Duration(seconds: 1);
    if (buffered - position < ahead && !toEnd) return false;
    _waiting = false;
    return true;
  }
}

/// The first of [futures] to succeed; fails, with the last failure, only
/// once all of them failed. Unlike [Future.any], a quick failure does not
/// win over a success still on its way.
Future<T> firstSuccess<T>(List<Future<T>> futures) {
  final done = Completer<T>();
  var failed = 0;
  for (final future in futures) {
    unawaited(future.then((value) {
      if (!done.isCompleted) done.complete(value);
    }, onError: (Object error, StackTrace stack) {
      if (++failed == futures.length && !done.isCompleted) done.completeError(error, stack);
    }));
  }
  return done.future;
}

/// Tells when a video plays again after a long pause, so it is opened
/// afresh where it stopped: by then YouTube's stream addresses, or the
/// connections to them, may be gone, and libmpv can keep playing the sound
/// it holds while the picture stays still.
class LongPause {
  LongPause({this.after = const Duration(minutes: 30), DateTime Function()? clock})
      : _clock = clock ?? DateTime.now;

  final Duration after;
  final DateTime Function() _clock;
  DateTime? _pausedAt;
  int? _pausedFile;

  /// Notes that the player of [file] (the open file's serial) [playing] or
  /// paused; true when it plays again after at least [after] paused in the
  /// same file.
  bool observe({required bool playing, required int file}) {
    if (!playing) {
      if (_pausedFile != file) {
        _pausedAt = _clock();
        _pausedFile = file;
      }
      return false;
    }
    final at = _pausedAt, same = _pausedFile == file;
    _pausedAt = null;
    _pausedFile = null;
    return at != null && same && _clock().difference(at) >= after;
  }
}
