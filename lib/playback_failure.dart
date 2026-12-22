import 'l10n/l10n.dart';
import 'native_core.dart';

/// Why a video could not be resolved or played, read from yt-dlp's and
/// libmpv's messages, so each cause is handled its own way instead of all
/// being retried alike.
enum FailureKind {
  /// Members-only: only the channel's members can watch it.
  membersOnly,

  /// Private, removed, region- or age-restricted: retrying
  /// cannot help.
  unavailable,

  /// A live stream or premiere that has not started yet: it plays once it
  /// begins, so Lumtub tries again by itself.
  upcoming,

  /// HTTP 429: more requests only extend the limit.
  rateLimited,

  /// "Sign in to confirm you're not a bot": YouTube distrusts this IP.
  botCheck,

  /// yt-dlp could not solve YouTube's JavaScript challenge; usually an
  /// outdated yt-dlp.
  challenge,

  /// HTTP 403 on a stream: the address expired or lacks a PO Token.
  forbidden,

  /// yt-dlp found no stream the format rules allow (every codec of the
  /// video is disabled, or none is left at the chosen height): retrying with
  /// the same rules cannot help and the rules are never lifted.
  noFormat,

  /// Timeouts, resets, DNS: worth reconnecting.
  network,

  /// Post-quantum encryption is set to Require and the stream's server
  /// does not offer it (YouTube's video servers don't yet): only the
  /// setting can help.
  postQuantum,
  unknown,
}

class PlaybackFailure {
  const PlaybackFailure(this.kind, this.detail,
      {this.tried = const [], this.disabled = '', this.signedIn = false});

  final FailureKind kind;

  /// The Piped or Invidious servers that were tried after YouTube said 429.
  final List<String> tried;

  /// Names of the codecs the user disabled, for [FailureKind.noFormat].
  final String disabled;

  /// For [FailureKind.membersOnly]: yt-dlp asked with the cookie sign-in.
  final bool signedIn;

  /// The message it was read from.
  final String detail;

  /// [failure] when post-quantum encryption is required: a connection that
  /// failed is then put down to the setting, the cause worth showing.
  static PlaybackFailure underRequiredQuantum(PlaybackFailure failure) => switch (failure.kind) {
        FailureKind.network ||
        FailureKind.forbidden ||
        FailureKind.unknown =>
          PlaybackFailure(FailureKind.postQuantum, failure.detail, tried: failure.tried),
        _ => failure,
      };

  /// The first cause any of [messages] names, most specific first, read by
  /// lumtub_core (crates/lumtub-extractor/src/failure.rs): subtitle errors are
  /// left out, libmpv's bare "Failed to open" counts after the lines that
  /// say why, and the detail is the line naming the cause.
  static PlaybackFailure classify(Iterable<String> messages) {
    final list = messages.toList();
    final answer = NativeCore.instance?.failure({'ask': 'classify', 'messages': list});
    final kind = FailureKind.values.where((k) => k.name == answer?['kind']).firstOrNull;
    if (kind == null) {
      final first = list.where((m) => m.trim().isNotEmpty).firstOrNull;
      return PlaybackFailure(FailureKind.unknown, first?.trim() ?? '');
    }
    return PlaybackFailure(kind, '${answer?['detail'] ?? ''}');
  }

  /// Whether reopening the video, or resolving it another way, can help.
  bool get retryable =>
      kind == FailureKind.network || kind == FailureKind.forbidden || kind == FailureKind.unknown;

  /// What the watch page shows: the cause and what to do about it.
  String get message {
    final reason = switch (kind) {
      FailureKind.membersOnly => signedIn
          ? tr(
              "This video is for the channel's members only, and the account signed in under Browser sign-in isn't a member")
          : tr(
              "This video is for the channel's members only. If you're a member, sign in under Settings › YouTube account › Browser sign-in to play it"),
      FailureKind.unavailable =>
        tr("This video can't be watched (private, deleted, or region or age restricted)"),
      FailureKind.upcoming =>
        tr("This stream hasn't started yet. It will play as soon as it begins"),
      FailureKind.rateLimited => tried.isEmpty
          ? tr(
              'YouTube is rate-limiting requests (429). Preloading is paused for 10 minutes. Try playing again in a few minutes, or switch proxy nodes.')
          : tr(
              'YouTube is temporarily rate-limiting requests (429), and {0} also failed. Preloading is paused for 10 minutes. Try again in a few minutes or switch proxy node.',
              [tried.join(tr(', '))]),
      FailureKind.botCheck => tr(
          'YouTube requires a "not a robot" check, meaning the current IP is flagged. Try another proxy node, or choose Piped or Invidious in Settings › Playback › Playback source'),
      FailureKind.challenge => tr(
          "Couldn't solve YouTube's JavaScript challenge, usually because yt-dlp is outdated. Checking for component updates now; restart Lumtub after updating."),
      FailureKind.forbidden => tr(
          'YouTube rejected the video URL (403). Re-parsing still failed. Try another proxy node, or choose Piped or Invidious in Settings › Playback › Playback source'),
      FailureKind.noFormat => disabled.isEmpty
          ? tr('No playable video stream.')
          : tr(
              'No playable video stream matches the format rules (disabled: {0}). You can change this under Settings → Video settings.',
              [disabled]),
      FailureKind.network => tr("Couldn't connect. Check your network or proxy."),
      FailureKind.postQuantum => tr(
          "Post-quantum encryption is set to Require, and YouTube's video servers don't offer it yet, so Lumtub refused to connect. Set Settings › Network › Post-quantum encryption to Prefer to play videos"),
      FailureKind.unknown => isBareOpenFailure(detail)
          ? tr(
              "The player couldn't open the video stream, and gave no reason. Settings › Network › Network check shows which part is blocked.")
          : '',
    };
    if (kind == FailureKind.upcoming) return reason;
    // The servers named in the 429 message are said here for the others.
    final servers = tried.isEmpty || kind == FailureKind.rateLimited
        ? ''
        : tr(' (also tried {0})', [tried.join(tr(', '))]);
    final shown = detail.length > 300 ? '${detail.substring(0, 300)}…' : detail;
    if (reason.isEmpty) return '$shown$servers';
    return shown.isEmpty ? '$reason$servers' : '$reason$servers\n$shown';
  }
}

/// Whether [message] is libmpv saying only that it could not open the
/// video, without an address or a cause.
bool isBareOpenFailure(String message) =>
    NativeCore.instance?.messageIs(MessageTest.bareOpen, message) ?? false;

/// Whether an mpv error is about a subtitle track (YouTube's timedtext),
/// which never stops the video itself.
bool isSubtitleError(String message) =>
    NativeCore.instance?.messageIs(MessageTest.subtitle, message) ?? false;

/// FFmpeg's bare HTTP diagnostics do not identify the failed request.
/// Only the later URL-bearing error can attribute it to media or subtitles.
bool isUnattributedHttpError(String message) =>
    NativeCore.instance?.messageIs(MessageTest.unattributedHttp, message) ?? false;
