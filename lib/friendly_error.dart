import 'dart:async';
import 'dart:io';

import 'package:http/http.dart' as http;

import 'app_log.dart';
import 'l10n/l10n.dart';
import 'native_core.dart';

/// An error with a sentence for people ([message]) and more for the log
/// ([detail]), such as what YouTube answered. [friendlyError] shows the
/// sentence and logs both, so the error is logged once, where it is shown.
class ExplainedError implements Exception {
  const ExplainedError(this.message, this.detail);
  final String message;
  final String detail;

  @override
  String toString() => '$message · $detail';
}

/// [error] as one sentence a person can act on, such as “连不上 YouTube，
/// 请检查网络或代理”, for the common network failures; anything else is its
/// own message without the exception's type name. The full error is logged.
String friendlyError(Object error) {
  final raw = '$error';
  logWarn('Shown as an error: $raw');
  // The text is read by lumtub_core (crates/lumtub-extractor/src/failure.rs);
  // what only the error's type says is passed along.
  final answer = NativeCore.instance?.failure({
    'ask': 'error',
    // An explained error already says what happened; its detail is for the
    // log, not for guessing the kind.
    'text': error is ExplainedError ? error.message : raw,
    'types': {
      'timeout': error is TimeoutException,
      'tls': error is HandshakeException || error is TlsException,
      'socket': error is SocketException,
    },
  });
  switch (answer?['kind']) {
    case 'timeout':
      return tr('The network timed out; check the network or proxy');
    case 'rateLimited':
      return tr('Too many requests; YouTube is limiting access for now, try again later');
    case 'notPinned':
      return tr(
          'A YouTube or Google server answered with a certificate not issued by Google; the connection may be intercepted. If your network inspects HTTPS on purpose, set Certificate authorities to System');
    case 'restrictedCa':
      return tr(
          'This site\'s certificate comes from a certificate authority you restricted (Restricted CA trust)');
    case 'notLogged':
      return tr(
          'This site\'s certificate is not publicly logged (Certificate Transparency); it may be forged. If your network inspects HTTPS on purpose, set Certificate authorities to System');
    case 'distrustedCa':
      return tr(
          'This site\'s certificate comes from a certificate authority Lumtub has stopped trusting');
    case 'tls':
      return tr('The secure connection failed; the proxy or a certificate may be the cause');
    case 'unreachable':
      return tr("Can't reach YouTube; check the network or proxy");
    case 'githubLimited':
      return tr(
          'GitHub is limiting update checks from this network for now (HTTP {0}); try again later or use another proxy',
          ['${answer?['status']}']);
    case 'forbidden':
      return tr('YouTube refused the request (403); try again later or use another proxy');
  }
  var message = switch (error) {
    ExplainedError(:final message) => message,
    http.ClientException(:final message) => message,
    // Dart writes this as "Bad state: …", which the pattern below misses.
    StateError(:final message) => message,
    _ => raw,
  };
  message = message.replaceFirst(RegExp(r'^(\w+(Exception|Error)):\s*'), '').trim();
  return message.isEmpty ? tr('Something went wrong; please try again') : message;
}

/// A file or folder failure as a sentence about the disk, such as
/// “磁盘已满”; other errors go through [friendlyError]. The full error is
/// logged.
String friendlyFileError(Object error) {
  if (error is! FileSystemException) return friendlyError(error);
  logWarn('Shown as an error: $error');
  final code = error.osError?.errorCode;
  final text = '${error.osError?.message ?? ''} ${error.message}'.toLowerCase();
  // Error numbers mean different things on Windows and elsewhere.
  final full = Platform.isWindows ? const {39, 112} : const {28};
  final denied = Platform.isWindows ? const {5} : const {1, 13, 30};
  if (text.contains('no space left') || text.contains('not enough space') || full.contains(code)) {
    return tr('The disk is full; free some space and try again');
  }
  if (text.contains('permission denied') ||
      text.contains('access is denied') ||
      text.contains('operation not permitted') ||
      text.contains('read-only') ||
      denied.contains(code)) {
    return tr('No permission to use that folder; choose another one');
  }
  if (text.contains('no such file') ||
      text.contains('cannot find the') ||
      text.contains('not found') ||
      code == 2 ||
      (Platform.isWindows && code == 3)) {
    return tr("The file or folder wasn't found");
  }
  return tr("Couldn't use the file or folder; check that it is available and try again");
}

/// What yt-dlp printed when a download failed, as one sentence a person can
/// act on; anything it doesn't recognise becomes a general failure, with the
/// original text only in the log.
String friendlyDownloadError(String raw) {
  logWarn('Download failed: $raw');
  // yt-dlp's text is read by lumtub_core (crates/lumtub-extractor/src/failure.rs).
  final kind = NativeCore.instance?.failure({'ask': 'download', 'text': raw})['kind'];
  return switch (kind) {
    'diskFull' => tr('The disk is full; free some space and try again'),
    'denied' => tr('No permission to use that folder; choose another one'),
    'ageRestricted' => tr('This video is age-restricted and cannot be downloaded'),
    'botCheck' => tr("YouTube wants to confirm you're not a bot; sign in or try another network"),
    'private' => tr('This video is private'),
    'membersOnly' => tr('This video is for channel members only'),
    'noFfmpeg' => tr('ffmpeg is needed for this download but was not found'),
    'noFormat' => tr("The chosen format isn't available for this video; pick another"),
    'region' => tr("This video isn't available in your region"),
    'unavailable' => tr("This video isn't available"),
    'rateLimited' => tr('Too many requests; YouTube is limiting access for now, try again later'),
    'forbidden' => tr('YouTube refused the request (403); try again later or use another proxy'),
    'unreachable' => tr("Can't reach YouTube; check the network or proxy"),
    _ => tr('The download failed; see the logs for details'),
  };
}
