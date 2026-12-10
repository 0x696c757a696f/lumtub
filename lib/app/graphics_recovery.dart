part of 'app_controller.dart';

/// Windows: the graphics device Flutter draws with was removed (a driver
/// update, a GPU reset, the GPU taken away). The engine has no way to draw
/// again on a new device, so the window stays empty until Lumtub starts
/// again. It starts again on its own instead, and the video that played
/// opens where it was.
///
/// The runner tells it (windows_shell.cpp, "graphicsLost"). What played is
/// kept in config/graphics_resume.json, read once by the next start.
extension GraphicsRecovery on AppController {
  static const _file = 'graphics_resume.json';

  /// A resume older than this is left alone: the start it was kept for did
  /// not happen.
  static const _fresh = Duration(minutes: 2);

  /// Restarts within [_fresh] of each other before Lumtub stops trying: a
  /// driver that keeps resetting would otherwise restart it forever.
  static const _mostRestarts = 2;

  File? _resumeFile() {
    final config = directories?.config;
    return config == null ? null : File('${config.path}${Platform.pathSeparator}$_file');
  }

  Future<void> recoverFromLostGraphics() async {
    if (_disposed || _graphicsRestarting) return;
    if (_graphicsRestarts >= _mostRestarts) {
      logError('The graphics device was removed again; leaving Lumtub as it is',
          'restarted $_graphicsRestarts times in a row');
      _notice(tr('The graphics driver keeps resetting; please restart Lumtub'));
      return;
    }
    _graphicsRestarting = true;
    final item = playing;
    final player = this.player;
    final position = player == null || player.state.position <= Duration.zero
        ? _lastPosition
        : player.state.position;
    logWarn('The graphics device Lumtub draws with was removed (a driver update or reset); '
        'starting again${item == null ? '' : ' at ${item.id}'}');
    final file = _resumeFile();
    if (file != null) {
      try {
        await file.writeAsString(jsonEncode({
          'at': DateTime.now().toUtc().toIso8601String(),
          'restarts': _graphicsRestarts + 1,
          if (item != null) 'video': item.toJson(),
          if (item != null && !item.isLive) 'position': position.inMilliseconds,
          if (item != null) 'playing': player?.state.playing ?? true,
        }));
      } on FileSystemException catch (e) {
        logWarn('Could not keep what played for the restart: $e');
      }
    }
    await restart();
  }

  /// At start, once ready: opens the video that played before a restart
  /// for a lost graphics device, where it was.
  Future<void> _resumeAfterLostGraphics() async {
    final file = _resumeFile();
    if (file == null || !await file.exists()) return;
    Map<String, dynamic>? kept;
    try {
      final decoded = jsonDecode(await file.readAsString());
      if (decoded is Map<String, dynamic>) kept = decoded;
    } on FormatException catch (e) {
      logWarn('The kept video of the last restart could not be read: $e');
    } on FileSystemException catch (e) {
      logWarn('The kept video of the last restart could not be read: $e');
    } finally {
      try {
        await file.delete();
      } on FileSystemException {
        // Read once either way: an old one is too old by the next start.
      }
    }
    final at = DateTime.tryParse(kept?['at'] as String? ?? '');
    if (kept == null || at == null || DateTime.now().toUtc().difference(at).abs() > _fresh) {
      return;
    }
    final restarts = kept['restarts'];
    _graphicsRestarts = restarts is int ? restarts.clamp(0, _mostRestarts) : 0;
    // Running well for a while: a later loss starts the count again.
    Timer(_fresh, () => _graphicsRestarts = 0);
    final video = kept['video'];
    if (video is! Map<String, dynamic> || _disposed) return;
    final VideoItem item;
    try {
      item = VideoItem.fromJson(video);
    } on Object catch (e) {
      logWarn('The kept video of the last restart could not be read: $e');
      return;
    }
    final position = kept['position'];
    final start = position is int && position > 0 ? Duration(milliseconds: position) : null;
    logInfo('Opening ${item.id} again after the graphics device was removed'
        '${start == null ? '' : ', at ${AppController._clock(start)}'}');
    await play(item, at: start);
    if (kept['playing'] == false) await player?.pause();
  }
}
