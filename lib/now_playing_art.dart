import 'dart:async';
import 'dart:io';

import 'package:http/http.dart' as http;

import 'app_log.dart';
import 'bounded_get.dart';

/// The playing video's picture for the system's media controls (Windows,
/// macOS, Linux, Android), fetched by the app's own client, which checks
/// certificates as every other request does (the authority list, pins,
/// Certificate Transparency, the restriction), and kept in a file the
/// system reads: the system's own HTTPS would follow none of that.
abstract final class NowPlayingArt {
  /// A thumbnail is well under this; anything larger is not shown.
  static const limit = 8 << 20;

  /// The file holding [address]'s picture for the video [id], under
  /// [cache]; null when it could not be had. Pictures of other videos are
  /// deleted.
  static Future<File?> fetch(http.Client client, Directory cache, String id, String address,
      {Duration timeout = const Duration(seconds: 4)}) async {
    final url = Uri.tryParse(address);
    if (url == null || url.scheme != 'https') return null;
    final sep = Platform.pathSeparator;
    final folder = Directory('${cache.path}${sep}now-playing');
    final name = id.replaceAll(RegExp(r'[^A-Za-z0-9_-]'), '_');
    final file = File('${folder.path}$sep$name.img');
    try {
      await folder.create(recursive: true);
      await for (final old in folder.list()) {
        if (old is! File || old.path == file.path) continue;
        // Windows keeps the picture shown open: deleted at a later turn.
        await old.delete().then((_) {}, onError: (Object _) {});
      }
      if (await file.exists()) return file;
      final (status, bytes) = await getBounded(client, url, limit: limit).timeout(timeout);
      if (status != 200 || bytes.isEmpty) return null;
      final next = File('${file.path}.new');
      await next.writeAsBytes(bytes, flush: true);
      await next.rename(file.path);
      return file;
    } catch (e) {
      logDebug(() => 'No picture for the media controls: $e');
      return null;
    }
  }
}
