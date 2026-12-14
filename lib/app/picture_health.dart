part of 'app_controller.dart';

/// Decoders, cropping and keeping the picture smooth: dropped frames, stalls and memory.
extension PictureHealth on AppController {
  /// Asks the GPU (on Android the media codecs) what it decodes in
  /// hardware, once per graphics adapter and driver: the automatic codecs
  /// follow the answer.
  Future<void> _measureDecoders() async {
    try {
      final Map<String, dynamic> probe;
      if (Platform.isAndroid) {
        final answer = await const MethodChannel('lumtub/windows_shell')
            .invokeMapMethod<String, dynamic>('hwDecoders');
        if (answer == null || _disposed) return;
        probe = answer;
      } else {
        final json = await Isolate.run(NativeCore.hwDecodersNow);
        if (json == null || _disposed) return;
        probe = jsonDecode(json) as Map<String, dynamic>;
      }
      final adapter = probe['adapter']?.toString() ?? '';
      if (adapter.isEmpty) return;
      int height(String key) => (probe[key] as num?)?.toInt() ?? 0;
      final results = {
        for (final key in ['h264', 'vp9', 'av1'])
          key: height(key) >= 1080
              ? DecoderStatus.hardware(
                  Platform.isWindows
                      ? 'd3d11va'
                      : Platform.isMacOS || Platform.isIOS
                          ? 'videotoolbox'
                          : Platform.isAndroid
                              ? 'mediacodec'
                              : adapter.contains('NVDEC')
                                  ? 'nvdec'
                                  : 'vaapi',
                  height: height(key))
              : const DecoderStatus.software(),
      };
      // Asked again at every start: a result saved earlier may have been
      // a one-off, such as a video decoded in software after the graphics
      // device was lost, and the automatic codecs would stay off for good.
      final same = adapter == settings.decoderAdapter &&
          results.entries.every((e) =>
              (settings.decoderResults[e.key]?.isHardware ?? false) == e.value.isHardware &&
              (settings.decoderResults[e.key]?.height ?? 0) == e.value.height);
      if (same) return;
      logInfo(
          'Hardware decoding on $adapter: H.264 ${height('h264')}p, VP9 ${height('vp9')}p, AV1 ${height('av1')}p');
      _update(() => decodeStates = results);
      settings = settings.copyWith(decoderResults: results, decoderAdapter: adapter);
      await _settingsStore?.save(settings);
    } catch (e) {
      logError('Could not ask the GPU what it decodes', e);
    }
  }

  /// One log line on what decides the picture's colours: how the frames
  /// are coded, the output, and the warm light (护眼暖色) over them. A
  /// picture reported as tinted can then be traced to its path.
  Future<void> _logColour(NativePlayer platform) async {
    Future<String> read(String property) async {
      try {
        final value = (await platform.getProperty(property)).trim();
        return value.isEmpty ? '?' : value;
      } catch (_) {
        return '?';
      }
    }

    final warmth = appearance.warmthAt(DateTime.now());
    final warm = warmth <= 0.001
        ? 'off'
        : '${warmth.toStringAsFixed(2)} '
            '(${_directOutput && await VideoController.directWarmthSupported() ? 'display lookup table' : 'Flutter overlay'})';
    logInfo('Colour: matrix ${await read('video-params/colormatrix')} '
        '${await read('video-params/colorlevels')}, '
        'primaries ${await read('video-params/primaries')}, '
        'transfer ${await read('video-params/gamma')}, '
        'pixels ${await read('video-params/hw-pixelformat')}/${await read('video-out-params/pixelformat')}, '
        'output ${await read('current-vo')}${_directOutput ? ' direct' : ''}, warm light $warm');
  }

  Future<void> inspectCurrentDecoder({Duration delay = Duration.zero}) async {
    final platform = player?.platform;
    if (platform is! NativePlayer) {
      _notice(tr("The current player can't read libmpv's decoding status."));
      return;
    }
    try {
      await Future<void>.delayed(delay);
      // video-codec is gone from newer libmpv builds, such as Android's:
      // there the codec's short name is read instead.
      var codec = '';
      for (final property in const ['video-codec', 'video-format', 'current-tracks/video/codec']) {
        try {
          codec = (await platform.getProperty(property)).trim().toLowerCase();
        } catch (_) {
          codec = '';
        }
        if (codec.isNotEmpty) break;
      }
      final hwdec = (await platform.getProperty('hwdec-current')).trim();
      final decoder = DecoderStatus.fromMpv(hwdec);
      final normalized = DecoderStatus.codecKey(codec);
      // Once a video: a decoder named -copy moves every frame through
      // system memory, which costs power on every platform.
      logInfo('Decoding ${codec.isEmpty ? 'unknown' : codec} with ${hwdec.isEmpty ? 'no' : hwdec}');
      unawaited(_logColour(platform));
      // mpv's auto-safe takes only mediacodec-copy on Android (zero-copy
      // is not on its whitelist), so both are where the output is chosen.
      // FFmpeg's "Both surface and native_window are NULL" with copy-back
      // is expected there: that decoder gets no surface on purpose.
      if (Platform.isAndroid && (hwdec == 'mediacodec' || hwdec == 'mediacodec-copy')) {
        await _chooseAndroidOutput(platform);
      } else if (Platform.isAndroid && (hwdec.isEmpty || hwdec == 'no')) {
        await _androidHardwareAgain(platform, normalized);
      } else if (Platform.isMacOS || Platform.isLinux || Platform.isWindows) {
        await _chooseLayerOutput(platform);
      }
      final range = await _readDynamicRange(platform);
      _update(() {
        dynamicRange = range;
        currentCodec = codec.isEmpty ? tr('Not verified yet') : codec;
        currentHwdec = decoder.label;
        if (normalized != null) decodeStates = {...decodeStates, normalized: decoder};
      });
      await _fitCrop(platform, hardware: decoder.kind == DecoderKind.hardware);
      // A tall picture decoded on the CPU gets the cheap scaling at once,
      // not after it has dropped frames; one decoded in hardware again
      // gets the normal scaling back.
      if (decoder.kind != DecoderKind.unverified) {
        await _lightenIfBusy(platform, null, software: decoder.kind == DecoderKind.software);
      }
      // Kept as what this PC can do only when it decoded in hardware, or
      // nothing measured it: one video in software, as after a lost
      // graphics device or with hardware decoding off, says nothing about
      // the GPU.
      final measured = normalized != null &&
          settings.decoderAdapter.isNotEmpty &&
          (settings.decoderResults[normalized]?.isHardware ?? false);
      if (normalized != null && !(measured && decoder.kind != DecoderKind.hardware)) {
        settings = settings.copyWith(decoderResults: {
          ...settings.decoderResults,
          normalized: decoder.keeping(settings.decoderResults[normalized])
        });
        unawaited(_settingsStore?.save(settings));
      }
      // A download older than its codec in the sidecar: only libmpv can
      // tell it is in a codec the playback rules disable.
      final item = playing;
      final fileCodec = VideoCodec.of(normalized);
      if (item != null && _openedLocal == item.id && !FormatPolicy.allows(settings, fileCodec)) {
        logWarn(
            'The download of ${item.id} is ${fileCodec!.label}, a codec the playback rules disable; playing online instead');
        _notice(tr(
            'The downloaded file is {0}, which the playback rules disable; streaming instead',
            [fileCodec.label]));
        unawaited(_open(item, _playSerial, start: player?.state.position, allowLocal: false));
      }
    } catch (_) {
      _update(() => currentHwdec = tr('Not verified yet'));
    }
  }

  /// Sets the `video-crop` for the picture now decoded. Set every time, as
  /// a crop kept from an earlier picture of another size is ignored.
  Future<void> _fitCrop(NativePlayer platform, {required bool hardware}) async {
    final width = int.tryParse(await platform.getProperty('video-params/w')) ?? 0;
    final height = int.tryParse(await platform.getProperty('video-params/h')) ?? 0;
    final crop = DecoderStatus.paddingCrop(width, height, hardware: hardware, fast: _fastScaling);
    await platform.setProperty('video-crop', crop);
    if (crop.isNotEmpty) {
      logDebug(
          () => 'Cropping $crop of ${width}x$height to keep the decoder padding off the picture');
    }
  }

  /// The picture changed size within a video (another quality): its crop
  /// is fitted again once the size has settled.
  void _refitCrop(Player player) {
    final platform = player.platform;
    if (_cropFitting || _decoderPending || platform is! NativePlayer) return;
    _cropFitting = true;
    unawaited(Future<void>.delayed(const Duration(milliseconds: 300), () async {
      _cropFitting = false;
      if (!identical(player, this.player)) return;
      final hardware = DecoderStatus.fromMpv(await platform.getProperty('hwdec-current')).kind ==
          DecoderKind.hardware;
      await _fitCrop(platform, hardware: hardware);
    }).catchError((Object _) {}));
  }

  /// Logs playback timing when frames are being dropped, at most once a
  /// minute, so the log shows why a video stutters.
  Future<void> _checkDrops() async {
    final platform = player?.platform;
    if (platform is! NativePlayer ||
        _tracking == null ||
        _fileSerial != _playSerial ||
        !(player?.state.playing ?? false)) {
      return;
    }
    await _logMemory(platform);
    await _logUpscaling(platform);
    try {
      final drops = int.tryParse(await platform.getProperty('frame-drop-count')) ?? 0;
      // libmpv counts again from 0 when the video is reloaded.
      final added = drops < _lastDrops ? drops : drops - _lastDrops;
      _lastDrops = drops;
      // Read every time, so the timings cover these 10 seconds; after a
      // pause they cover the pause too, and the line says how long.
      final statsFrom = _frameStatsAt;
      final frames = await _frameStats(platform);
      _frameStatsAt = DateTime.now();
      final seconds = statsFrom == null
          ? 10
          : (_frameStatsAt!.difference(statsFrom).inMilliseconds / 1000).round();
      await _watchPicture(platform, frames);
      await _followPower();
      if (DateTime.now().difference(_openedAt) >= const Duration(seconds: 20)) {
        await _lightenIfBusy(platform, frames);
        await _stepDownIfDropping(platform, added);
      }
      if (added < 20 || DateTime.now().difference(_lastDropLog) < const Duration(minutes: 1)) {
        // Smooth playback is logged too, once a minute, so a stutter can be
        // compared with how the same machine plays normally, next to the
        // window's own 'Frames:' line. On Windows: render = libmpv's
        // drawing, draw = that plus finish (glFinish, the wait for the GPU),
        // wait = a finished frame until Flutter took it, read = Flutter's
        // compositions, frames = drawn/taken (each taken frame is a new
        // shared handle Flutter opens again), direct = frames presented
        // under the window (draw and finish then time those).
        if (frames != null &&
            DateTime.now().difference(_lastFrameLog) >= const Duration(minutes: 1)) {
          _lastFrameLog = DateTime.now();
          logInfo('Video frames in $seconds s, $added dropped: $frames');
        }
        return;
      }
      _lastDropLog = DateTime.now();
      final values = <String>[];
      for (final name in [
        'avsync',
        'estimated-vf-fps',
        'container-fps',
        'display-fps',
        'vo-delayed-frame-count',
        'mistimed-frame-count',
        'decoder-frame-drop-count',
        'hwdec-current',
        'video-sync',
        'speed',
        'video-params/w',
        'video-params/h',
        'time-pos',
        'audio-pts',
        'audio-params/samplerate',
        'audio-out-params/samplerate',
        'current-ao',
        'vd-lavc-dr',
        'video-codec',
        'video-out-params/pixelformat'
      ]) {
        values.add('$name=${await platform.getProperty(name)}');
      }
      logDebug(() =>
          'Dropped $added frames in 10 s ($drops total): ${values.join(' ')}${frames == null ? '' : ' · frames $frames'}');
    } catch (e) {
      // Statistics are best effort; what they set off is logged.
      logWarn('Could not check the playback statistics: $e');
    }
  }

  /// Brings back a picture that stopped while the sound plays on: when no
  /// frame was drawn in 10 s, the decoder is restarted from here; when
  /// frames were drawn but none reached the screen, the texture is
  /// registered again. Only while the video is on screen, at most once a
  /// minute.
  Future<void> _watchPicture(NativePlayer platform, String? frames) async {
    final match = frames == null ? null : RegExp(r'frames=(\d+)/(\d+)').firstMatch(frames);
    final outputSize = _outputSize;
    if (match == null ||
        outputSize == null ||
        !outputSize.onScreen ||
        audioOnly ||
        _backgroundAudioOnly ||
        _windowHidden) {
      return;
    }
    if (DateTime.now().difference(_lastPictureFix) < const Duration(minutes: 1)) return;
    if ((player?.state.width ?? 0) == 0) {
      // A picture stream YouTube refused as the video opened leaves the
      // sound and subtitles playing over black, with no size: opened again
      // with new addresses once it has had time to start.
      final vid = await platform.getProperty('vid');
      if (vid.isEmpty ||
          vid == 'no' ||
          vid == 'false' ||
          DateTime.now().difference(_openedAt) < const Duration(seconds: 15)) {
        return;
      }
      if ((await platform.getProperty('video-out-params/w')).isNotEmpty) return;
      _lastPictureFix = DateTime.now();
      logWarn(
          'No picture while playing ($frames); the video stream did not open, reopening with new addresses');
      unawaited(_recover('The video stream did not open while the sound played'));
      return;
    }
    // A picture outside Flutter's texture (a direct surface or layer)
    // draws no texture frames, which is not a stall.
    if (_directOutput) return;
    final drawn = int.parse(match[1]!), shown = int.parse(match[2]!);
    if (drawn > 0 && shown > 0) return;
    _lastPictureFix = DateTime.now();
    // A video stream that broke off, or a restart that brought nothing
    // back, needs the video opened again at the same place.
    if (drawn == 0 && (_streamLostIn == _playSerial || _pictureRestartedIn == _playSerial)) {
      logWarn('Picture stalled while playing ($frames); the video stream is gone, reopening');
      _pictureRestartedIn = null;
      _streamLostIn = null;
      unawaited(_recover('The video stream stopped while the sound played on'));
      return;
    }
    logWarn(
        'Picture stalled while playing ($frames); ${drawn == 0 ? 'restarting the decoder' : 'registering the texture again'}');
    try {
      if (drawn == 0) {
        _pictureRestartedIn = _playSerial;
        await platform.command(['seek', '0', 'relative+exact']);
      } else {
        await outputSize.refresh();
      }
    } catch (e) {
      logWarn('Could not bring the picture back: $e');
    }
  }

  /// Whether mpv scales the cheap way: 低资源占用优先, or [_lightRendering].
  bool get _fastScaling =>
      _lightRendering != null ||
      (settings.strategyNow == PlaybackStrategy.lowResource &&
          !settings.customOptions.containsKey('scale'));

  /// With a strategy of its own for battery (用电池时的播放策略), mpv's
  /// options follow the plug: that strategy's when it comes out, the mains
  /// one when it goes back in. The playing video is then opened again where
  /// it is, as when the strategy is changed by hand, so its format, quality
  /// cap and decoder follow at once instead of from the next video.
  Future<void> _followPower() async {
    final player = this.player;
    if (player == null || settings.batteryStrategy == BatteryStrategy.same) {
      _strategyApplied = null;
      return;
    }
    final now = settings.strategyNow;
    final before = _strategyApplied;
    _strategyApplied = now;
    if (before == null || before == now) return;
    await PlayerOptionApplicator.apply(player, settings,
        previous: (_applied ?? settings)
            .copyWith(strategy: before, batteryStrategy: BatteryStrategy.same),
        held: playing != null ? _heldDecoder : null);
    _optionsApplied(player);
    _applied = settings;
    _refitCrop(player);
    logInfo(now == settings.strategy
        ? 'Plugged in again; playback strategy back to ${now.name}'
        : 'On battery; playback strategy ${now.name}');
    if (playing != null && _openedWith != now) _scheduleStrategyReopen();
  }

  /// In 智能自动, switches mpv to the cheapest scaling (as 低资源占用优先
  /// does) on battery or with battery saver, while a picture taller than
  /// 1080p (on a phone or tablet, from 1080p) is decoded on the CPU, and
  /// once drawing a frame takes most of its time: on a weak or busy GPU
  /// the filters cost dropped frames, the CPU decoding the picture needs
  /// all the time it can get, and at window size the difference is hard
  /// to see. 画质增强's shaders are left out then too. [software] is set when the decoder was just read: true for a
  /// CPU decoder, false for a hardware one.
  Future<void> _lightenIfBusy(NativePlayer platform, String? frames, {bool? software}) async {
    final player = this.player;
    if (player == null) return;
    final unplugged = _lightRendering == 'battery' && !Power.saving;
    if (unplugged || (_lightRendering == 'software' && software == false)) {
      _lightRendering = null;
      // Only the scaling goes back: the decoder and the audio filters
      // (silence skipping, volume balance) stay as they are.
      await PlayerOptionApplicator.apply(player, settings,
          previous: _applied ?? settings,
          lightened: true,
          held: playing != null ? _heldDecoder : null);
      _optionsApplied(player);
      _applied = settings;
      _refitCrop(player);
      logInfo(unplugged
          ? 'Plugged in again; scaling back to normal'
          : 'Decoding in hardware again; scaling back to normal');
      return;
    }
    // Filters the person turned on are kept.
    if (_lightRendering != null ||
        settings.strategyNow != PlaybackStrategy.auto ||
        settings.scale != const PlayerSettings().scale ||
        settings.deband ||
        settings.interpolation) {
      return;
    }
    String reason;
    final mobile = Platform.isIOS || Platform.isAndroid;
    final height =
        software ?? false ? int.tryParse(await platform.getProperty('video-params/h')) ?? 0 : 0;
    if (Power.saving) {
      reason = 'battery';
    } else if ((software ?? false) && (height > 1080 || (mobile && height >= 1080))) {
      reason = 'software';
    } else {
      final busy = frames == null
          ? null
          : drawBusy(frames, double.tryParse(await platform.getProperty('container-fps')) ?? 0);
      if (busy == null) return;
      reason = 'busy';
      logDebug(() => 'Frames take ${busy.toStringAsFixed(1)} ms to draw, most of their time');
    }
    _lightRendering = reason;
    final custom = settings.customOptions;
    for (final MapEntry(:key, :value) in PlayerOptionApplicator.fastRendering.entries) {
      if (custom.containsKey(key)) continue;
      try {
        await platform.setProperty(key, value);
      } catch (e) {
        logDebug(() => 'Could not set the mpv option $key: $e');
      }
    }
    _refitCrop(player);
    logInfo(switch (reason) {
      'battery' => 'On battery; scaling switched to the fast kind',
      'software' => 'Decoding ${height}p on the CPU; scaling switched to the fast kind',
      _ => 'Scaling switched to the fast kind',
    });
  }

  /// With automatic quality, a video that keeps dropping frames (a tenth
  /// of them for 30 seconds, after the cheap scaling above) is reopened one
  /// quality lower, such as 1080p60 at 720p60, and later videos of this run
  /// stay at most there. Choosing 自动 again lifts it.
  Future<void> _stepDownIfDropping(NativePlayer platform, int added) async {
    if (settings.maxHeight != 0 || settings.strategyNow == PlaybackStrategy.quality) return;
    final fps = double.tryParse(await platform.getProperty('container-fps')) ?? 0;
    _dropStreak = fps > 0 && added >= fps ? _dropStreak + 1 : 0;
    if (_dropStreak < 3) return;
    _dropStreak = 0;
    final height = int.tryParse(await platform.getProperty('video-params/h')) ?? 0;
    final lower = stepDownHeight(height, availableHeights);
    if (lower == null) return;
    _droppedCap = lower;
    logWarn(
        'Frames kept dropping at ${height}p${fps.round()}; automatic quality lowered to ${lower}p for this run');
    _notice(tr(
        'Frames kept dropping, so automatic quality is lowered to {0}p for this run (choose Auto again to undo)',
        ['$lower']));
    await reloadVideo();
  }

  Future<String?> _frameStats(NativePlayer platform) async {
    try {
      final stats = await AppController._videoChannel
          .invokeMethod<String>('VideoOutputManager.Stats', {'handle': '${await platform.handle}'});
      return stats == null || stats.isEmpty ? null : stats;
    } catch (_) {
      // An older plugin without timings.
      return null;
    }
  }

  /// Logs once a video whether 画质增强's shaders run: the passes libmpv
  /// drew the last frame with, and the picture's size against the
  /// player's, as the shaders only run on a picture scaled up.
  Future<void> _logUpscaling(NativePlayer platform) async {
    if (settings.upscaling == Upscaling.off || _upscaleLoggedIn == _playSerial) return;
    _upscaleLoggedIn = _playSerial;
    // An HDR picture shown as HDR goes from the decoder to the screen;
    // under the window on Linux and Windows mpv still draws it.
    if (_directOutput && !Platform.isLinux && !Platform.isWindows) {
      logInfo(
          'Picture enhancement ${settings.upscaling.name}: not running (direct output: MediaCodec draws the picture)');
      return;
    }
    try {
      final shaders = await platform.getProperty('glsl-shaders');
      final passes =
          shaderPasses(await platform.getProperty('vo-passes'), UpscaleShaders.descriptions);
      final size =
          '${await platform.getProperty('video-params/h')}p in a player ${await platform.getProperty('osd-height')} px tall';
      logInfo(passes.isNotEmpty
          ? 'Picture enhancement ${settings.upscaling.name}: ${passes.length} shader passes run ($size): ${passes.take(4).join(', ')}'
          : 'Picture enhancement ${settings.upscaling.name} not running ($size; ${_lightRendering != null ? 'fast scaling for $_lightRendering' : shaders.isEmpty ? 'no shaders loaded' : 'the picture is not scaled up enough'})');
    } catch (e) {
      logDebug(() => 'Could not read the shader passes: $e');
    }
  }

  /// Logs the app's memory and what libmpv's cache holds every five minutes
  /// while a video plays, and at once when the process grew by 256 MB
  /// since the last line (a 4K video, say), so the log shows where memory
  /// goes.
  Future<void> _logMemory(NativePlayer platform) async {
    final now = ProcessInfo.currentRss;
    if (DateTime.now().difference(_lastMemoryLog) < const Duration(minutes: 5) &&
        now < _lastMemoryLogged + (256 << 20)) {
      return;
    }
    _lastMemoryLog = DateTime.now();
    _lastMemoryLogged = now;
    try {
      String mb(Object? bytes) => bytes is num ? '${(bytes / (1 << 20)).round()} MB' : '?';
      final cache = jsonDecode(await platform.getProperty('demuxer-cache-state'));
      final ahead = cache is Map ? cache['fw-bytes'] : null;
      final total = cache is Map ? cache['total-bytes'] : null;
      final values = <String>[];
      for (final name in [
        'video-params/w',
        'video-params/h',
        'video-codec',
        'hwdec-current',
        'video-out-params/pixelformat'
      ]) {
        values.add('$name=${await platform.getProperty(name)}');
      }
      logInfo(
          'Memory: process ${mb(ProcessInfo.currentRss)} (peak ${mb(ProcessInfo.maxRss)}) · playback cache ${mb(total)} (ahead ${mb(ahead)}) · image cache ${mb(PaintingBinding.instance.imageCache.currentSizeBytes)} · ${values.join(' ')}');
    } catch (_) {
      // Statistics are best effort.
    }
  }

  Future<void> _readWindowsVideoInfo() async {
    final info = await WindowsVideoInfo.read();
    _update(() => windowsVideoInfo = info);
  }

  /// Reads optional Windows Media Foundation codec extensions only when the
  /// decoder-status settings section is opened. libmpv itself does not use
  /// these extensions.
  void refreshWindowsVideoInfo() => unawaited(_readWindowsVideoInfo());

  /// On Android, where nothing needs libmpv's renderer, the picture goes
  /// to a SurfaceView that MediaCodec decodes into: Android composites it
  /// itself (usually a hardware overlay, no GPU pass per frame), and shows
  /// an HDR picture as HDR. Flutter's view draws the subtitles then.
  ///
  /// - An HDR picture goes there where the screen shows that kind of HDR,
  ///   whatever the picture settings: they do not apply to it then.
  /// - A standard range one goes there when no picture setting, 画质增强,
  ///   deband, interpolation or own mpv option needs the renderer
  ///   ([PlayerOptionApplicator.needsRenderer]), on Android 10 and later:
  ///   before that, Flutter copies each of its frames through main memory
  ///   while such a view shows.
  ///
  /// Otherwise mpv draws it, and an HDR picture is decoded with copy-back
  /// while it plays. Zero-copy MediaCodec hands mpv RGB that the phone's
  /// driver converted from YUV (mpv's aimagereader interop), on some phones
  /// already mapped to standard range, which mpv then maps again as HDR:
  /// the picture comes out dark and red. Copied back, mpv converts the
  /// frames itself and maps them to the 8-bit texture. Standard range
  /// videos keep the settings' decoding (copy-back with auto-safe).
  /// The direct surface needs zero-copy MediaCodec, which this switches
  /// to while it shows. [_hdrDecodingBack] undoes all of it.
  /// Android shows HDR as HDR from Android 10 (Android TV from 9), where
  /// the HDR metadata reaches the screen without tunnelled decoding and
  /// SurfaceControl exists. Older systems tone-map in the renderer.
  Future<bool> _androidHdrSystem() async =>
      await VideoController.androidSdk() >= (Device.tv ? 28 : 29);

  Future<void> _chooseAndroidOutput(NativePlayer platform) async {
    if (_directOutput) return;
    final current = (await platform.getProperty('hwdec-current')).trim();
    final gamma = (await platform.getProperty('video-params/gamma')).trim();
    final hdr = DynamicRange.isHdrTransfer(gamma);
    final video = videoController;
    final warm = await _warmKeepsRenderer();
    if (video != null && !_directLeft) {
      final screen = hdr && await _androidHdrSystem()
          ? await VideoController.displayHdrTypes()
          : const <String>[];
      final hdrDirect = hdr && screen.contains(gamma);
      final direct = hdrDirect ||
          (!hdr &&
              !warm &&
              !PlayerOptionApplicator.needsRenderer(settings) &&
              await VideoController.androidSdk() >= 29);
      if (direct) {
        // MediaCodec decodes into the surface only without copy-back; set
        // first, so the decoder the surface reopens is the zero-copy one.
        final switched = current != 'mediacodec';
        if (switched) {
          _hdrCopyBack = true; // The settings' decoding comes back at the next video.
          await platform.setProperty('hwdec', 'mediacodec');
        }
        if (await video.showDirectSurface(true)) {
          if (switched) _hwdecBeforeDirect = current;
          _directOutput = true;
          _hdrNative = hdrDirect;
          logInfo(hdrDirect
              ? 'HDR ($gamma) on Android: MediaCodec decodes into the screen\'s surface, shown as HDR (screen shows ${screen.join(', ')})'
              : 'Android: MediaCodec decodes into the screen\'s surface; no GPU pass per frame');
          final player = this.player;
          if (player != null) _flutterDrawsSubtitles(player, platform);
          unawaited(_checkDirectOutput(platform));
          return;
        }
        logInfo('Android: no surface for MediaCodec came; mpv draws the picture');
        _directLeft = true;
        if (switched) await platform.setProperty('hwdec', current);
      }
    }
    if (hdr && current == 'mediacodec') await _hdrThroughMpv(platform, gamma);
  }

  /// On macOS an HDR picture goes to an AVSampleBufferDisplayLayer of its
  /// own (libmpv's avfoundation output) where a screen shows EDR, which
  /// macOS shows as HDR; picture settings do not apply to it then, as on
  /// Android. Mirroring, turning and zooming move it back to mpv's
  /// renderer ([_rendererFor]). Elsewhere mpv maps it to standard range.
  Future<void> _chooseLayerOutput(NativePlayer platform) async {
    final system = Platform.operatingSystem;
    final layer = Platform.isMacOS
        ? 'a system video layer'
        : Platform.isLinux
            ? 'a 10-bit Wayland subsurface'
            : 'an HDR10 swap chain under the window';
    if (_directLeft) return;
    final video = videoController;
    if (video == null) return;
    final gamma = (await platform.getProperty('video-params/gamma')).trim();
    if (_directOutput) {
      // macOS: the layer kept from the video before ([_hdrDecodingBack]).
      if (Platform.isMacOS && !_hdrNative && DynamicRange.isHdrTransfer(gamma)) {
        _hdrNative = await VideoController.edrHeadroom() > 1.01;
      }
      return;
    }
    if (!DynamicRange.isHdrTransfer(gamma)) {
      if (Platform.isWindows) await _chooseUnderWindow(video);
      if (Platform.isLinux) await _chooseLinuxUnder(video);
      if (Platform.isMacOS) await _chooseMacLayer(video);
      return;
    }
    if (Platform.isWindows && !await _windowsVisualWanted()) {
      _directLeft = true;
      logInfo('HDR ($gamma) on Windows: mpv maps it to standard range in Flutter\'s texture');
      return;
    }
    if (!PictureTransform.isDefaultNow) {
      _directLeft = true;
      return;
    }
    var headroom = await VideoController.edrHeadroom();
    // The HDR check on a build machine: its virtual screen is standard
    // range, but the path to it is what is checked.
    if (headroom <= 1.01 &&
        SmokeCheck.requested &&
        Platform.environment['LUMTUB_SMOKE_HDR_SCREEN'] == '1') {
      logInfo(
          'Smoke check: the screen counts as HDR (headroom ${headroom.toStringAsFixed(2)} reported)');
      headroom = 4;
    }
    if (headroom <= 1.01) {
      logInfo('HDR ($gamma) on $system: no screen shows HDR; mpv maps it to standard range');
      _directLeft = true;
      return;
    }
    if (await video.showDirectSurface(true)) {
      _directOutput = true;
      _hdrNative = true;
      logInfo('HDR ($gamma) on $system: shown in $layer as HDR '
          '(headroom ${headroom.toStringAsFixed(1)})');
    } else {
      _directLeft = true;
      logInfo('HDR ($gamma) on $system: $layer could not be made; mpv maps it to standard range');
    }
  }

  /// On Windows a standard range picture goes to a visual under the window
  /// as an HDR one does, drawn by mpv with every picture setting: Flutter
  /// then draws only when its own drawing changes instead of for every
  /// video frame, and Windows composites the window again only for that.
  /// While the picture's box moves it goes to the texture for a moment
  /// (NativeVideoController.reportBox). It stays in the texture where
  /// Flutter's drawing changes the picture or shows through: mirroring,
  /// turning or zooming, the warm light, and the window glass.
  /// Only while Flutter's drawing is a composition visual above it
  /// ([_windowsVisualWanted]).
  Future<void> _chooseUnderWindow(VideoController video) async {
    if (!await _windowsVisualWanted()) return;
    final why = !PictureTransform.isDefaultNow
        ? 'mirroring, turning or zooming'
        : await _warmKeepsRenderer()
            ? 'the warm light'
            : _glassShown
                ? 'the window glass'
                : null;
    if (why != null) {
      _directLeft = true;
      logInfo('Windows: the picture stays in Flutter\'s texture for $why');
      return;
    }
    if (await video.showDirectSurface(true, hdr: false)) {
      _directOutput = true;
      _hdrNative = false;
      logInfo('Windows: the picture goes to a visual under the window; '
          'Flutter no longer redraws the window for each video frame');
    } else {
      _directLeft = true;
      logInfo(
          'Windows: no visual under the window could be made; the picture stays in Flutter\'s texture');
    }
  }

  /// On a Wayland desktop a standard range picture goes to an 8-bit
  /// subsurface placed below the window's own surface, drawn by mpv with
  /// every picture setting: Flutter's drawing, the controls included, stays
  /// on top, and Flutter draws only when its own drawing changes instead of
  /// for every video frame. It stays in the texture where Flutter's drawing
  /// changes the picture itself: mirroring, turning or zooming, and the
  /// warm light (a multiply over a clear box changes nothing). X11 has no
  /// such surface. LUMTUB_UNDER_WINDOW=0 keeps it in the texture.
  Future<void> _chooseLinuxUnder(VideoController video) async {
    if (Platform.environment['LUMTUB_UNDER_WINDOW'] == '0') return;
    final why = !PictureTransform.isDefaultNow
        ? 'mirroring, turning or zooming'
        : await _warmKeepsRenderer()
            ? 'the warm light'
            : null;
    if (why != null) {
      _directLeft = true;
      logInfo('Linux: the picture stays in Flutter\'s texture for $why');
      return;
    }
    if (await video.showDirectSurface(true, hdr: false)) {
      _directOutput = true;
      _hdrNative = false;
      logInfo('Linux: the picture goes to a Wayland subsurface under the window; '
          'Flutter no longer redraws the window for each video frame');
    } else {
      _directLeft = true;
      logInfo(
          'Linux: no Wayland subsurface could be made; the picture stays in Flutter\'s texture');
    }
  }

  /// On macOS a standard range picture goes to the system video layer as
  /// an HDR one does (libmpv's avfoundation output, VideoToolbox frames as
  /// they are) in a view under Flutter's own: macOS composites it without
  /// Flutter drawing for each frame, and Flutter's drawing stays on top.
  /// mpv's picture settings don't reach that layer, so they keep the
  /// picture in the texture, as mirroring, turning and zooming do; the
  /// warm light is laid over the layer by Core Animation.
  /// LUMTUB_UNDER_WINDOW=0 keeps it in the texture.
  Future<void> _chooseMacLayer(VideoController video) async {
    if (Platform.environment['LUMTUB_UNDER_WINDOW'] == '0') return;
    final why = !PictureTransform.isDefaultNow
        ? 'mirroring, turning or zooming'
        : PlayerOptionApplicator.needsRenderer(settings)
            ? 'picture settings'
            : null;
    if (why != null) {
      _directLeft = true;
      logInfo('macOS: the picture stays in Flutter\'s texture for $why');
      return;
    }
    if (await video.showDirectSurface(true, hdr: false)) {
      _directOutput = true;
      _hdrNative = false;
      logInfo('macOS: the picture goes to the system video layer under Flutter\'s view; '
          'Flutter no longer redraws the window for each video frame');
    } else {
      _directLeft = true;
      logInfo(
          'macOS: the system video layer could not be made; the picture stays in Flutter\'s texture');
    }
  }

  /// Whether a picture may go to the DirectComposition visual on Windows:
  /// only while the runner shows Flutter's drawing in a composition visual
  /// of its own, above the window's surface and the picture's visual.
  /// Otherwise Flutter draws into the window's own surface, which the
  /// picture's visual covers, controls and all (0.2.84).
  /// LUMTUB_UNDER_WINDOW=0 keeps the picture in Flutter's texture.
  Future<bool> _windowsVisualWanted() async {
    if (Platform.environment['LUMTUB_UNDER_WINDOW'] == '0') return false;
    final composed = await WindowFrame.flutterComposed();
    if (!AppController._compositionLogged) {
      AppController._compositionLogged = true;
      logInfo(composed
          ? 'Windows: Flutter draws in a composition visual above the window'
          : 'Windows: Flutter draws into the window\'s own surface; '
              'the picture stays in Flutter\'s texture');
    }
    return composed;
  }

  /// Whether the window lets the desktop through (窗口透明).
  bool get _glassShown => appearance.windowGlass && WindowGlass.state.value.shown;

  /// Whether a standard range picture shows under the window (Windows),
  /// which the window glass coming on ends.
  bool get underWindow => _directOutput && !_hdrNative && Platform.isWindows;

  /// Android fell to decoding on the CPU although the phone decodes this
  /// codec in hardware (MediaCodecList, [PlayerSettings.decoderResults]).
  /// mpv gives up on hardware decoding for the rest of a video after
  /// MediaCodec errors, such as a codec the system released while Lumtub
  /// was in the background ("Invalid to call at Released state").
  /// Once a video, the decoder opens again: on the direct surface where it
  /// fits ([_chooseAndroidOutput]'s rules), else with copy-back.
  Future<void> _androidHardwareAgain(NativePlayer platform, String? codec) async {
    if (_hardwareRetried || codec == null || settings.hwdec == 'no') return;
    if (!(settings.decoderResults[codec]?.isHardware ?? false)) return;
    _hardwareRetried = true;
    final video = videoController;
    final warm = await _warmKeepsRenderer();
    final gamma = (await platform.getProperty('video-params/gamma')).trim();
    final hdr = DynamicRange.isHdrTransfer(gamma);
    final screen = hdr && await _androidHdrSystem()
        ? await VideoController.displayHdrTypes()
        : const <String>[];
    final direct = video != null &&
        !_directLeft &&
        (hdr
            ? screen.contains(gamma)
            : !warm &&
                !PlayerOptionApplicator.needsRenderer(settings) &&
                await VideoController.androidSdk() >= 29);
    logInfo('Android: $codec fell to software decoding; opening MediaCodec again '
        '${direct ? 'with the direct surface' : 'with copy-back'}');
    _hdrCopyBack = true; // The settings' decoding comes back at the next video.
    if (direct) {
      await platform.setProperty('hwdec', 'mediacodec');
      if (await video.showDirectSurface(true)) {
        _hwdecBeforeDirect = 'mediacodec-copy';
        _directOutput = true;
        _hdrNative = hdr;
        final player = this.player;
        if (player != null) _flutterDrawsSubtitles(player, platform);
        unawaited(_checkDirectOutput(platform));
      } else {
        _directLeft = true;
        await platform.setProperty('hwdec', 'mediacodec-copy');
      }
    } else {
      await platform.setProperty('hwdec', 'mediacodec-copy');
    }
    // Read again once the decoder has opened, for the status and the log.
    unawaited(inspectCurrentDecoder(delay: const Duration(seconds: 2)));
  }

  /// Whether 护眼暖色 keeps a standard range picture in mpv's renderer:
  /// Flutter multiplies its own drawing, which a direct surface is not
  /// part of, unless the display hardware warms that surface (Android 16
  /// and later, [VideoController.directWarmthSupported]). An HDR picture
  /// on an HDR screen goes there all the same, without the warm light
  /// where the hardware can't add it: HDR first.
  Future<bool> _warmKeepsRenderer() async =>
      appearance.warmthAt(DateTime.now()) > 0.001 && !await VideoController.directWarmthSupported();

  /// Whether the warm light coming on moves the picture back to mpv's
  /// renderer: a standard range one on a direct surface that can't carry it.
  Future<bool> warmLeavesDirectOutput() async =>
      _directOutput && !_hdrNative && !await VideoController.directWarmthSupported();

  /// How many times [_checkDirectOutput] asks for the decoder.
  static const _directChecks = 3;

  /// A moment after the picture went to the direct surface, MediaCodec
  /// must be decoding into it: where it is not (the decoder would not open
  /// on that surface), the picture goes back to mpv's renderer with
  /// copy-back decoding instead of staying black.
  /// No decoder at all is often a moment between two: the surface or a
  /// subtitle change makes it again, and a 4K one takes seconds on some
  /// phones. That is asked again, up to [_directChecks] times.
  Future<void> _checkDirectOutput(NativePlayer platform) async {
    final serial = _playSerial;
    var hwdec = '';
    for (var check = 1;; check++) {
      await Future<void>.delayed(
          check == 1 ? const Duration(seconds: 2) : const Duration(milliseconds: 1500));
      if (serial != _playSerial || !_directOutput) return;
      try {
        hwdec = (await platform.getProperty('hwdec-current')).trim();
      } catch (_) {
        return;
      }
      // The video track off (in the background) reads as no decoder.
      final vid = (await platform.getProperty('vid')).trim();
      if (hwdec == 'mediacodec' || vid == 'no') return;
      if (hwdec.isNotEmpty || check >= _directChecks) break;
    }
    logWarn(
        'Android: MediaCodec is not decoding into the direct surface (${hwdec.isEmpty ? 'no decoder' : hwdec}); '
        'mpv draws the picture with copy-back decoding');
    _directOutput = false;
    _hdrNative = false;
    _directLeft = true;
    _hwdecBeforeDirect = null;
    try {
      await videoController?.showDirectSurface(false);
      _hdrCopyBack = true;
      await platform.setProperty('hwdec', 'mediacodec-copy');
    } catch (e) {
      logWarn('Could not move the picture back to mpv\'s renderer: $e');
    }
    final player = this.player;
    if (player != null) _libassDrawsAgain(player);
    unawaited(inspectCurrentDecoder(delay: const Duration(seconds: 2)));
  }

  Future<void> _hdrThroughMpv(NativePlayer platform, String gamma) async {
    if (_hdrCopyBack) return;
    logInfo('HDR ($gamma) on Android: decoding with mediacodec-copy so mpv converts the colours');
    _hdrCopyBack = true;
    await platform.setProperty('hwdec', 'mediacodec-copy');
  }

  /// The picture goes back to libmpv's renderer within a video, as a
  /// picture setting or a picture transform (mirror, turn, zoom) needs it
  /// ([needed]: why, for the log). An HDR picture shown as HDR stays, unless
  /// [hdrToo]; picture settings do not apply to it.
  Future<void> _rendererFor(String needed, {bool hdrToo = false}) async {
    if (!_directOutput || (_hdrNative && !hdrToo)) return;
    final player = this.player;
    final platform = player?.platform;
    if (player == null || platform is! NativePlayer) return;
    if (Platform.isMacOS || Platform.isLinux || Platform.isWindows) {
      logInfo(_hdrNative
          ? '${Platform.operatingSystem}: $needed needs mpv\'s texture; '
              'the HDR picture is mapped to standard range'
          : '${Platform.operatingSystem}: $needed needs mpv\'s texture; '
              'the picture leaves the visual under the window');
      _directOutput = false;
      _hdrNative = false;
      _directLeft = true;
      try {
        await videoController?.showDirectSurface(false);
      } catch (e) {
        logWarn('Could not move the picture back to mpv\'s renderer: $e');
      }
      final range = await _readDynamicRange(platform);
      _update(() => dynamicRange = range);
      return;
    }
    logInfo('Android: $needed needs mpv\'s renderer; the picture leaves the direct surface');
    final hdr = _hdrNative;
    final before = _hwdecBeforeDirect;
    _directOutput = false;
    _hdrNative = false;
    _directLeft = true;
    _hwdecBeforeDirect = null;
    try {
      await videoController?.showDirectSurface(false);
      if (hdr) {
        // Copy-back, so mpv converts the colours itself ([_hdrThroughMpv]).
        final gamma = (await platform.getProperty('video-params/gamma')).trim();
        logInfo(
            'HDR ($gamma) on Android: decoding with mediacodec-copy so mpv converts the colours');
        _hdrCopyBack = true;
        await platform.setProperty('hwdec', 'mediacodec-copy');
      } else if (before != null) {
        // Back to the decoding mpv's renderer had before: auto-safe's
        // copy-back, not zero-copy, which mpv does not trust on Android.
        await platform.setProperty('hwdec', before);
      }
    } catch (e) {
      logWarn('Could not move the picture back to mpv\'s renderer: $e');
    }
    _libassDrawsAgain(player);
    final range = await _readDynamicRange(platform);
    _update(() => dynamicRange = range);
  }

  /// Whether the picture goes to Android's direct surface now.
  bool get directOutput => _directOutput;

  /// The picture goes back to libmpv's renderer for [why] (护眼暖色 coming
  /// on, which multiplies Flutter's drawing a direct surface is not in).
  void leaveDirectOutput(String why) {
    if (_directOutput) unawaited(_rendererFor(why, hdrToo: true));
  }

  /// A change to the picture settings that needs the renderer ends direct
  /// output for this video.
  void _directOutputFits() {
    // Under the window on Windows mpv still draws the picture.
    if (Platform.isWindows) return;
    if (_directOutput && PlayerOptionApplicator.needsRenderer(settings)) {
      unawaited(_rendererFor('a picture setting'));
    }
  }

  /// Reads again what the screen shows of an HDR picture, for the
  /// decoding status while it is open: the system turns HDR on a moment
  /// after the first frame, and off again in Low Power Mode or when the
  /// device is hot.
  Future<void> refreshDynamicRange() async {
    final platform = player?.platform;
    if (platform is! NativePlayer || !dynamicRange.hdr || _disposed) return;
    final range = await _readDynamicRange(platform);
    if (_disposed) return;
    if (range.output != dynamicRange.output || range.transfer != dynamicRange.transfer) {
      _update(() => dynamicRange = range);
    }
  }

  /// The picture's range as it reaches the screen, for the decoding
  /// status. Shown as HDR only where Android 14 or later says the screen
  /// is brighter than standard white now.
  Future<DynamicRange> _readDynamicRange(NativePlayer platform) async {
    Future<String> read(String name) async {
      try {
        return (await platform.getProperty(name)).trim();
      } catch (_) {
        return '';
      }
    }

    final transfer = await read('video-params/gamma');
    final primaries = await read('video-params/primaries');
    final screen = Platform.isAndroid ? await VideoController.displayHdrTypes() : null;
    if (transfer.isEmpty) return const DynamicRange();
    if (!DynamicRange.isHdrTransfer(transfer)) {
      return DynamicRange(
          transfer: transfer,
          primaries: primaries,
          screen: screen,
          path: !_directOutput
              ? DynamicRangePath.standard
              : Platform.isAndroid
                  ? DynamicRangePath.direct
                  : Platform.isMacOS
                      ? DynamicRangePath.systemLayer
                      : DynamicRangePath.standard,
          output: DynamicRangeOutput.sdr);
    }
    if (_hdrNative) {
      final ratio = await VideoController.displayHdrSdrRatio();
      return DynamicRange(
          transfer: transfer,
          primaries: primaries,
          screen: screen,
          path: Platform.isMacOS
              ? DynamicRangePath.systemLayer
              : Platform.isLinux
                  ? DynamicRangePath.subsurface
                  : Platform.isWindows
                      ? DynamicRangePath.underWindow
                      : DynamicRangePath.direct,
          output: ratio == null
              ? DynamicRangeOutput.unknown
              : ratio > 1.01
                  ? DynamicRangeOutput.nativeHdr
                  : DynamicRangeOutput.sdr);
    }
    // iOS: the frames go to the system's video layer as they are, tagged
    // PQ or HLG, and iOS shows them as HDR where it can. The screen's
    // headroom now says whether it does: above 1 while HDR is shown, 1
    // when iOS maps the picture to standard range (Low Power Mode, heat,
    // a screen without HDR). Before iOS 16 it is not known.
    if (Platform.isIOS) {
      final headroom = await VideoController.edrHeadroom();
      final now = headroom > 1.01 ? await VideoController.displayHdrSdrRatio() : 1.0;
      final output = now == null
          ? DynamicRangeOutput.unknown
          : now > 1.01
              ? DynamicRangeOutput.nativeHdr
              : DynamicRangeOutput.hdrToSdr;
      if (output != _rangeLogged) {
        _rangeLogged = output;
        final lowPower = await VideoController.lowPower();
        final how = headroom <= 1.01
            ? 'the screen shows no HDR video; iOS maps it to standard range'
            : now == null
                ? 'shown in the system video layer; iOS before 16 does not say how'
                : now > 1.01
                    ? 'shown as HDR (headroom ${now.toStringAsFixed(1)} '
                        'of ${headroom.toStringAsFixed(1)})'
                    : 'iOS shows it in standard range now '
                        '(headroom 1 of ${headroom.toStringAsFixed(1)})'
                        '${lowPower ? '; Low Power Mode is on' : ''}';
        logInfo('HDR ($transfer) on iOS: $how');
      }
      return DynamicRange(
          transfer: transfer,
          primaries: primaries,
          screen: headroom > 1.01 ? const ['pq', 'hlg'] : const [],
          path: DynamicRangePath.systemLayer,
          output: output);
    }
    return DynamicRange(
        transfer: transfer,
        primaries: primaries,
        screen: screen,
        path: DynamicRangePath.toneMapped,
        output: DynamicRangeOutput.hdrToSdr);
  }

  /// What [_chooseAndroidOutput] changed goes back to the settings' before
  /// the next video opens: the texture and the decoding (libmpv's
  /// subtitles come back with the next video, [_resetSubtitleFont]).
  Future<void> _hdrDecodingBack(Player player) async {
    _hardwareRetried = false;
    _rangeLogged = null;
    _directLeft = false;
    _hwdecBeforeDirect = null;
    // macOS: the next video stays in the system video layer where it may,
    // as switching the output reopens the picture.
    if (_directOutput &&
        Platform.isMacOS &&
        Platform.environment['LUMTUB_UNDER_WINDOW'] != '0' &&
        PictureTransform.isDefaultNow &&
        !PlayerOptionApplicator.needsRenderer(settings)) {
      _hdrNative = false;
    } else if (_directOutput) {
      _directOutput = false;
      _hdrNative = false;
      try {
        await videoController?.showDirectSurface(false);
      } catch (e) {
        logWarn('Could not move the picture back from the direct surface: $e');
      }
    }
    if (!_hdrCopyBack) return;
    _hdrCopyBack = false;
    final platform = player.platform;
    if (platform is! NativePlayer) return;
    try {
      await platform.setProperty('hwdec', PlayerOptionApplicator.optionsFor(settings)['hwdec']!);
    } catch (e) {
      logWarn('Could not set the decoding back after an HDR video: $e');
    }
  }
}
