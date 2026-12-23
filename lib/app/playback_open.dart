part of 'app_controller.dart';

/// Opening a video in libmpv: the sources it can come from, the fallbacks, and recovery after failures.
extension PlaybackOpening on AppController {
  /// Opens [item] with the current format settings, from [start] if given.
  ///
  /// The video is resolved by yt-dlp first, usually already done for the
  /// watch page or while the pointer rested on its card. libmpv then plays
  /// the picked streams directly, or has its ytdl_hook pick formats and
  /// subtitles from the saved extraction without asking YouTube again.
  /// [resolved] false, or a failed resolution, leaves everything to
  /// ytdl_hook as before.
  Future<void> _fillDuration(String id, int serial, Future<Duration> reported) async {
    try {
      final length = await reported;
      if (serial == _playSerial && playing?.id == id) {
        await _history?.fillDuration(id, length.inSeconds);
      }
    } on Object {
      // Never reported: the card stays without a length.
    }
  }

  Future<bool> _open(VideoItem item, int serial,
      {Duration? start,
      bool play = true,
      bool resolved = true,
      bool piped = true,
      bool allowLocal = true,
      bool quickAgain = false}) async {
    // Opened again (reconnecting, another quality): the subtitles shown
    // come back, as the new file starts with none of the ones added.
    final kept = _tracking?.id == item.id ? _shownSubtitles() : null;
    final opened = await _openOnce(item, serial,
        start: start,
        play: play,
        resolved: resolved,
        piped: piped,
        allowLocal: allowLocal,
        quickAgain: quickAgain);
    if (opened && kept != null) unawaited(_restoreSubtitles(kept, serial));
    return opened;
  }

  /// The subtitles shown now: the main one by its label (empty: turned
  /// off) and the second one.
  ({String? main, SubtitleOption? second}) _shownSubtitles() {
    final track = player?.state.track.subtitle;
    final main = track == null || track.id == 'auto'
        ? null
        : track.id == 'no'
            ? ''
            : track.title;
    return (main: main, second: secondarySubtitle);
  }

  /// Gets the first video ready while nothing else happens: reads the
  /// player's files from disk once they may be cold after an update and
  /// probes the hardware decoders.
  Future<void> _warmUp(Player player) async {
    await WidgetsBinding.instance.waitUntilFirstFrameRasterized;
    await Future<void>.delayed(const Duration(seconds: 2));
    if (_disposed) return;
    final read = Stopwatch()..start();
    final folder = File(Platform.resolvedExecutable).parent.path;
    final mpv = paths?.mpv;
    // Android's executable is the system's app_process, in a folder apps may not list.
    final bytes = Platform.isAndroid || Platform.isIOS
        ? 0
        : await Isolate.run(_readingPlayerFiles(folder, mpv));
    logDebug(() => 'Read ${bytes >> 20} MB of player files in ${read.elapsedMilliseconds} ms');
    final directories = this.directories;
    if (directories != null) {
      try {
        final shaders = Directory('${directories.cache.path}${Platform.pathSeparator}shaders')
            .listSync()
            .whereType<File>()
            .length;
        logDebug(() => 'Shader cache holds $shaders shaders');
      } catch (e) {
        logDebug(() => 'Could not count the shader cache: $e');
      }
    }
    await _measureDecoders();
    // The picture output is not made here: its textures and drawing
    // context take memory a window that plays nothing should not hold.
    // Opening a video makes it while yt-dlp is still answering.
  }

  /// Makes the video's picture output when the first video opens. Made
  /// right at start it held up drawing the window for most of a second.
  void _ensureVideo(Player player) {
    if (videoController != null) return;
    final made = Stopwatch()..start();
    // Android draws through mpv's own video output, where gpu-next (the
    // libplacebo renderer) is picked by name; mpv falls back to the older
    // gpu one where gpu-next cannot start. Elsewhere the picture goes
    // through libmpv's render API, which already prefers gpu-next and
    // falls back by itself, or through AVFoundation on iOS.
    final controller = videoController = VideoController(player,
        configuration: VideoControllerConfiguration(
            hwdec: settings.hwdec, vo: Platform.isAndroid ? androidVideoOutput : null));
    _watchIosPip(player);
    PictureTransform.needsRenderer =
        () => _rendererFor('mirroring, turning or zooming', hdrToo: true);
    // It is made after the next frame, and an idle window draws none.
    WidgetsBinding.instance.scheduleFrame();
    unawaited(controller.platform.future.then(
        (_) => logDebug(() => 'Video output made in ${made.elapsedMilliseconds} ms'),
        onError: (Object error) => logError('Video output failed', error)));
  }

  /// Sets the decoder options held back while the last video played
  /// ([_heldDecoder]); the old video is paused first, so its decoder
  /// starting again over the middle of its stream is not taken for broken
  /// data.
  Future<void> _applyHeldDecoder(Player player) async {
    if (_heldDecoder.isEmpty) return;
    await player.pause();
    await applyHeld(player, settings, _heldDecoder);
  }

  /// [quickAgain] also asks YouTube directly on a reopen, after addresses
  /// resolved ahead were refused.
  Future<bool> _openOnce(VideoItem item, int serial,
      {Duration? start,
      bool play = true,
      bool resolved = true,
      bool piped = true,
      bool allowLocal = true,
      bool quickAgain = false}) async {
    final player = this.player!;
    _ensureVideo(player);
    try {
      await _hdrDecodingBack(player);
      await _applyHeldDecoder(player);
      if (Platform.isAndroid) {
        FormatPolicy.nativeHdr =
            await _androidHdrSystem() && (await VideoController.displayHdrTypes()).isNotEmpty;
      } else if (Platform.isIOS || Platform.isMacOS || Platform.isLinux || Platform.isWindows) {
        // The system's video layer (on Linux a Wayland subsurface, on
        // Windows a DirectComposition visual) shows
        // HDR as it is on an HDR screen (iOS 14.1 and later play HDR
        // video; Lumtub needs iOS 15).
        FormatPolicy.nativeHdr = await VideoController.edrHeadroom() > 1.01;
      }
      if (!_libmpvConfirmed) await _tools?.libmpv.markPlaying();
      if (settings.proxyMode == ProxyMode.system) await _refreshProxy(ifStale: true);
      final local = SmokeCheck.film(item.id) ??
          (allowLocal && resolved && piped && !item.isLive
              ? await downloads?.localVideo(item.id)
              : null);
      // Closed, or another video asked for, meanwhile.
      if (serial != _playSerial) return false;
      _openedLocal = null;
      _soundOnlyFile = false;
      _pictureChanged();
      // A download in a codec the playback rules disable (AV1 decoded in
      // software, say) streams instead, in a codec the rules allow.
      final localCodec = local?.videoCodec;
      if (local != null && !FormatPolicy.allows(settings, localCodec)) {
        logWarn(
            'The download of ${item.id} is ${localCodec!.label}, a codec the playback rules disable; playing online instead');
        _notice(tr(
            'The downloaded file is {0}, which the playback rules disable; streaming instead',
            [localCodec.label]));
      } else if (local != null) {
        return await _openLocal(item, serial, local, start: start, play: play);
      }
      final format = _formatFor(item.id);
      final formatSort = _formatSort;
      _openedVia = null;
      if (resolved && piped) {
        _recentErrors.clear();
        _relaysTried.clear();
        _youtubeRefused = null;
      }
      // Piped or Invidious first, as chosen in 播放来源.
      if (piped) {
        if (await _openViaRelays(item, serial, start: start, play: play)) return true;
        if (serial != _playSerial) return false;
      }
      ResolvedVideo? video;
      if (resolved) {
        try {
          // A computer that was offline at its first start has no yt-dlp
          // yet: one play is worth a try to install it.
          if (_tools?.ytDlpMissing ?? false) {
            await _tools!.refreshYtDlp();
            if (serial != _playSerial) return false;
          }
          final streams = _repository!.streams;
          // Phones ask the core first: yt-dlp runs in Python there (on iOS
          // inside the app's own process), which costs a phone seconds of
          // work, so it only steps in when the core has no answer, and for
          // live and members-only videos.
          if (Platform.isAndroid || Platform.isIOS) {
            if (!item.isLive && !item.membersOnly) {
              try {
                video = await streams.quick(
                    item.id,
                    format,
                    FormatPolicy.settingsJson(_playback,
                        audioLanguage: _audioLanguageFor(item.id)));
              } catch (e) {
                logWarn('Quick start of ${item.id} failed: $e');
              }
            }
            if (video == null && streams.ytDlpPath.isEmpty) {
              throw StateError(item.isLive || item.membersOnly
                  ? 'Live streams and members-only videos need yt-dlp, which could not be started'
                  : 'YouTube gave no streams this version can play');
            }
          }
          var pending = video != null
              ? Future.value(video)
              : streams.resolve(item.id, format,
                  formatSort: formatSort, membersOnly: item.membersOnly, live: item.isLive);
          // The first open of a video also asks YouTube directly; whichever
          // answers first starts it. A reopen after a failure waits for yt-dlp.
          if (video == null &&
              !Platform.isAndroid &&
              !Platform.isIOS &&
              (_quickSerial != serial || quickAgain) &&
              !item.isLive &&
              !item.membersOnly &&
              !streams.resolved(item.id, format)) {
            _quickSerial = serial;
            final full = pending;
            pending = firstSuccess([
              full,
              streams
                  .quick(
                      item.id,
                      format,
                      FormatPolicy.settingsJson(_playback,
                          audioLanguage: _audioLanguageFor(item.id)))
                  .then((quick) {
                if (quick == null) return full;
                streams.unhurried(item.id);
                return quick;
              }),
            ]);
          }
          video = await pending;
        } catch (e) {
          _recentErrors.add('$e');
          final failure = PlaybackFailure.classify(['$e']);
          if (!failure.retryable) {
            // libmpv's ytdl_hook would ask YouTube again and fail the same way.
            if (_mayFallBack(failure.kind)) {
              return await _fallBack(item, serial, failure, start: start, play: play);
            }
            if (serial == _playSerial) _fail(item, failure);
            return false;
          }
          // libmpv cannot start yt-dlp on Android or iOS.
          if (Platform.isAndroid || Platform.isIOS) {
            if (serial == _playSerial) _fail(item, failure);
            return false;
          }
          // libmpv's own connections would not keep to 证书来源 or 必须抗量子.
          if (_strictTls) {
            if (serial == _playSerial) _fail(item, failure);
            return false;
          }
          logError('Prefetching ${item.id} failed, letting libmpv resolve it', e);
        }
        if (serial != _playSerial) return false;
      }
      // A list may not know a video is live; yt-dlp does.
      if (!item.isLive && video?.info['live_status'] == 'is_live') {
        item = item.withLiveStatus('is_live');
        if (playing?.id == item.id) _update(() => playing = item);
        // Asked as a live stream, yt-dlp also asks the clients whose live
        // addresses a phone can play (see StreamResolver.liveClients).
        if ((Platform.isAndroid || Platform.isIOS) &&
            LiveSplit.hls(video!.info, _playback) == null) {
          logInfo('${item.id} turned out live; asking yt-dlp again for its live streams');
          try {
            video = await _repository!.streams
                .resolve(item.id, _formatFor(item.id), formatSort: _formatSort, live: true);
          } catch (e) {
            logWarn('Asking again for the live streams of ${item.id} failed: $e');
          }
          if (serial != _playSerial) return false;
        }
      }
      final live = item.isLive;
      // A live stream starts at its live edge, not at a remembered spot.
      if (live) start = null;
      // Through the relay, which reaches YouTube as libmpv would: directly
      // or through the proxy, a SOCKS one too.
      // A video whose stream broke through it is reopened without it.
      final relay = _unrelayed != item.id ? _relay : null;
      final agent = video?.userAgent;
      // Subtitles are added by the app (see _autoSubtitles), so they do not
      // need ytdl_hook: through it libmpv reads the streams itself, slowly
      // once its cache is full, and YouTube cuts those connections.
      final direct = video != null && video.format == format && !live
          ? video.directAddress(
              relay: relay == null
                  ? null
                  : (url, size) =>
                      relay.register(url, size: size, userAgent: agent, proxy: proxy.url),
              fragments: relay == null
                  ? null
                  : (url, count, seconds) => relay.registerFragments(url,
                      count: count, seconds: seconds, userAgent: agent, proxy: proxy.url))
          : null;
      _openedDirect = direct != null ? item.id : null;
      final split = live && video != null && relay != null && _liveSplitOff != item.id
          ? _liveSplitAddress(video, relay)
          : null;
      _liveSplit = split != null ? item.id : null;
      // A live stream's HLS through the relay too, so its playlists and
      // segments use the core's TLS rather than libmpv's own.
      final relayedLive = live && split == null && video != null && relay != null
          ? _liveHlsAddress(video, relay)
          : null;
      _relayed = (direct != null || relayedLive != null) && relay != null ? item.id : null;
      // libmpv cannot start yt-dlp on a phone, so a live stream's address
      // is not left to its ytdl_hook there: mpv given the watch page itself
      // answers "Failed to recognize file format".
      final mobileLive = live &&
              split == null &&
              relayedLive == null &&
              video != null &&
              (Platform.isAndroid || Platform.isIOS)
          ? LiveSplit.hls(video.info, _playback)
          : null;
      if (live &&
          split == null &&
          relayedLive == null &&
          (Platform.isAndroid || Platform.isIOS) &&
          mobileLive == null) {
        final formats = [
          for (final f in (video?.info['formats'] as List? ?? const []))
            if (f is Map) '${f['format_id']}:${f['protocol']}'
        ];
        logWarn(
            'Live ${item.id}: no HLS stream among ${formats.length} formats ${formats.join(' ')}');
        throw StateError('YouTube gave no live stream this version can play');
      }
      if (mobileLive != null) {
        logInfo(
            'Live ${item.id} plays HLS ${mobileLive['format_id'] ?? 'manifest'} (${mobileLive['height'] ?? '?'}p ${mobileLive['vcodec'] ?? ''})');
      }
      // Which TLS carries the streams: only the core's relay uses the
      // post-quantum setting.
      final path = split != null || _relayed == item.id
          ? (relay is NativeRelay ? "the core's relay" : 'the Dart relay')
          : direct != null
              ? "libmpv's own connection"
              : "libmpv and yt-dlp's own connections";
      logInfo('Streams of ${item.id} go through $path');
      if (video != null) {
        logInfo(rangeChoice(item.id, video.info, settings, cap: _playback.maxHeight));
      }
      final platform = player.platform;
      if (platform is NativePlayer) {
        // A live stream plays from one HLS stream with picture and sound
        // together up to 1080p: a picture and a sound stream apart can
        // drift out of sync, so they are taken only above it.
        await platform.setProperty(
            'ytdl-format', live ? FormatPolicy.liveExpression(_playback, format) : format);
        final infoJson = direct == null ? video?.file.path : null;
        // ytdl_hook asking YouTube itself leaves out the TV clients too
        // while their addresses are being refused.
        final extractorArgs =
            infoJson == null && !live && (_repository?.streams.avoidingTv ?? false)
                ? StreamResolver.visionOnly
                : null;
        await platform.setProperty(
            'ytdl-raw-options',
            PlayerOptionApplicator.ytdlRawOptions(settings,
                infoJson: infoJson,
                proxy: proxy.ytDlpValue(settings.proxyMode),
                formatSort: _formatSort,
                extractorArgs: extractorArgs));
        final liveAgent = (mobileLive?['http_headers'] as Map?)?['User-Agent'] as String? ?? agent;
        if (direct != null && agent != null) {
          await platform.setProperty('user-agent', agent);
        } else if (mobileLive != null && liveAgent != null) {
          await platform.setProperty('user-agent', liveAgent);
        }
        // The relay asks YouTube in chunks and reads each reply to its end
        // itself; libmpv asking it in small pieces would only cut those
        // chunks short.
        await platform.setProperty('curl-max-request-size',
            _relayed == item.id ? '64MiB' : PlayerOptionApplicator.curlRequestSize);
      }
      if (serial != _playSerial) return false;
      _tracking = null;
      _resetSubtitleFont();
      if (secondarySubtitle != null) {
        secondarySubtitle = null;
        if (platform is NativePlayer) unawaited(SecondarySubtitle.off(platform).catchError((_) {}));
      }
      _lastPosition = start ?? Duration.zero;
      _resumePoint.start(_lastPosition);
      _openedResolved = video == null ? null : item.id;
      _openedOrigin = video?.origin;
      _openedVideo = video;
      if (video != null) {
        _update(() {
          availableHeights = video!.heightsFor(settings);
          availableFrameRates = video.frameRatesFor(settings);
          availableAudioLanguages = video.audioLanguages;
        });
        _tellSoftwareQuality();
      }
      await AppController._forgetCrop(player);
      if (serial != _playSerial) return false;
      _fileSerial = serial;
      await player.open(
          Media(direct ?? split ?? relayedLive ?? mobileLive?['url'] as String? ?? item.url,
              start: start),
          play: play);
      if (serial == _playSerial) _tracking = item;
      _mpvLogLines = 0;
      _decodeErrors.clear();
      _lastDrops = 0;
      _dropStreak = 0;
      _openedAt = DateTime.now();
      _openedWith = settings.strategyNow;
      _openIssued = item.id;
      // The decoder is known once frames are shown; resolving the video
      // can take longer than any fixed delay.
      _decoderPending = true;
      _update(() {});
      return true;
    } catch (e) {
      logError('Could not open video ${item.id}', e);
      if (serial == _playSerial) _fail(item, PlaybackFailure.classify(['$e', ..._recentErrors]));
      return false;
    }
  }

  /// An mpv address playing [video]'s live picture above 1080p with its
  /// sound through [relay], or null when there is none within the cap.
  String? _liveSplitAddress(ResolvedVideo video, StreamRelay relay) {
    final split = LiveSplit.pick(video.info, _playback);
    if (split == null) return null;
    final pair = '${video.info['id']}-${DateTime.now().microsecondsSinceEpoch}';
    final proxy = this.proxy.url;
    final picture =
        relay.registerLive(split.videoUrl, pair: pair, userAgent: split.userAgent, proxy: proxy);
    final sound =
        relay.registerLive(split.audioUrl, pair: pair, userAgent: split.userAgent, proxy: proxy);
    if (picture == null || sound == null) return null;
    logInfo('Live ${video.info['id']} plays ${split.label} through the relay');
    return NativeCore.instance?.edl([picture, sound]);
  }

  /// A loopback address playing [video]'s live HLS through [relay], or
  /// null when it has none. On a computer, a picture above 1080p that
  /// yt-dlp would join with its sound stays with libmpv's ytdl_hook.
  String? _liveHlsAddress(ResolvedVideo video, StreamRelay relay) {
    final hls = LiveSplit.hls(video.info, _playback);
    final url = hls?['url'];
    if (hls == null || url is! String) return null;
    if (!_strictTls &&
        !Platform.isAndroid &&
        !Platform.isIOS &&
        LiveSplit.tallerSplitHls(video.info, _playback)) {
      return null;
    }
    final agent = (hls['http_headers'] as Map?)?['User-Agent'] as String? ?? video.userAgent;
    final address = relay.registerHls(url, userAgent: agent, proxy: proxy.url);
    if (address != null) {
      logInfo(
          'Live ${video.info['id']} plays HLS ${hls['format_id'] ?? 'manifest'} (${hls['height'] ?? '?'}p ${hls['vcodec'] ?? ''}) through the relay');
    }
    return address;
  }

  /// Plays the downloaded file of [item] instead of asking YouTube.
  Future<bool> _openLocal(VideoItem item, int serial, LocalVideo local,
      {Duration? start, bool play = true}) async {
    final player = this.player!;
    _recentErrors.clear();
    _openedVia = null;
    _openedResolved = null;
    _tracking = null;
    _resetSubtitleFont();
    if (secondarySubtitle != null) {
      secondarySubtitle = null;
      final platform = player.platform;
      if (platform is NativePlayer) unawaited(SecondarySubtitle.off(platform).catchError((_) {}));
    }
    _lastPosition = start ?? Duration.zero;
    _resumePoint.start(_lastPosition);
    _openedLocal = item.id;
    _soundOnlyFile = local.soundOnly;
    _pictureChanged();
    await AppController._forgetCrop(player);
    if (serial != _playSerial) return false;
    _fileSerial = serial;
    await player.open(Media(local.file.path, start: start), play: play);
    if (serial == _playSerial) _tracking = item;
    _mpvLogLines = 0;
    _decodeErrors.clear();
    _lastDrops = 0;
    _dropStreak = 0;
    _openedAt = DateTime.now();
    _openedWith = settings.strategyNow;
    _openIssued = item.id;
    _decoderPending = true;
    _update(() {});
    return true;
  }

  /// The server network to try next for [item], or null for YouTube.
  /// Normally the one 播放来源 names, and only without subtitles, which
  /// these servers do not give libmpv. After YouTube refused the video
  /// (429, a bot check, a challenge yt-dlp could not solve, or an error
  /// that remained after resolving again) both are tried (that one first),
  /// subtitles or not, since playing beats failing.
  RelayKind? _nextRelay(VideoItem item) {
    if (item.isLive) return null;
    final preferred = settings.playbackSource.relay;
    final candidates = _youtubeRefused != null
        ? [if (preferred != null) preferred, ...RelayKind.values.where((k) => k != preferred)]
        : [if (preferred != null && settings.subtitleMode == SubtitleMode.off) preferred];
    return candidates.where((k) => !_relaysTried.contains(k)).firstOrNull;
  }

  /// Opens [item] from the next server [_nextRelay] names, moving on to the
  /// one after when a server cannot resolve it; false when none plays it.
  Future<bool> _openViaRelays(VideoItem item, int serial,
      {Duration? start, bool play = true}) async {
    final player = this.player!;
    while (true) {
      final kind = _nextRelay(item);
      if (kind == null) return false;
      _relaysTried.add(kind);
      final address = await _relayAddress(item, kind);
      if (serial != _playSerial) return false;
      if (address == null) continue;
      _tracking = null;
      _resetSubtitleFont();
      _lastPosition = start ?? Duration.zero;
      _resumePoint.start(_lastPosition);
      _openedResolved = null;
      _openedVia = item.id;
      await AppController._forgetCrop(player);
      if (serial != _playSerial) return false;
      _fileSerial = serial;
      await player.open(Media(address, start: start), play: play);
      if (serial == _playSerial) _tracking = item;
      _mpvLogLines = 0;
      _decodeErrors.clear();
      _lastDrops = 0;
      _dropStreak = 0;
      _openedAt = DateTime.now();
      _openedWith = settings.strategyNow;
      _openIssued = item.id;
      _decoderPending = true;
      _update(() {});
      return true;
    }
  }

  /// YouTube would not play [item]: plays it from the Piped or Invidious
  /// server not yet tried, and only when there is none shows the error.
  Future<bool> _fallBack(VideoItem item, int serial, PlaybackFailure failure,
      {Duration? start, bool play = true}) async {
    if (failure.kind == FailureKind.rateLimited) {
      _rateLimitedUntil = DateTime.now().add(const Duration(minutes: 10));
    }
    if (_youtubeRefused == null) {
      logWarn(
          'YouTube would not play ${item.id} (${failure.kind.name}); trying Piped and Invidious');
    }
    _youtubeRefused = failure;
    if (await _openViaRelays(item, serial, start: start, play: play)) return true;
    if (serial == _playSerial) {
      _fail(
          item,
          PlaybackFailure(failure.kind, failure.detail,
              tried: [for (final k in _relaysTried) k == RelayKind.piped ? 'Piped' : 'Invidious']));
    }
    return false;
  }

  /// The play address for [item] from a [kind] server, or null to go on.
  Future<String?> _relayAddress(VideoItem item, RelayKind kind) async {
    final watch = Stopwatch()..start();
    final name = kind == RelayKind.piped ? 'Piped' : 'Invidious';
    try {
      final source = settings.playbackSource;
      final named = source.relay == kind && source.isCustom
          ? (kind == RelayKind.piped ? settings.pipedServer : settings.invidiousServer)
          : '';
      final server = named.isEmpty ? null : named;
      final video = await (kind == RelayKind.piped
          ? _piped.fetch(item.id, server: server)
          : _invidious.fetch(item.id, server: server));
      final address = video.edl(_playback);
      if (address == null) return null;
      _update(() {
        availableHeights = video.heightsFor(settings);
        availableFrameRates = const {};
        availableAudioLanguages = const [];
      });
      _tellSoftwareQuality();
      logInfo(
          'Playing ${item.id} from $name ${video.server}, took ${watch.elapsedMilliseconds} ms');
      return address;
    } catch (e) {
      logWarn('$e; not using $name');
      return null;
    }
  }

  /// Shows why [item] cannot play and acts on the cause.
  void _fail(VideoItem item, PlaybackFailure failure) {
    _recoveryTimer?.cancel();
    _recovery.cancelPending();
    if (settings.postQuantum == 'require') {
      failure = PlaybackFailure.underRequiredQuantum(failure);
    }
    logError('Playback failed ${item.id} (${failure.kind.name}): ${failure.detail}');
    if (failure.kind == FailureKind.noFormat) {
      failure = PlaybackFailure(failure.kind, failure.detail,
          disabled: FormatPolicy.disabledNames(settings));
    }
    if (failure.kind == FailureKind.membersOnly) {
      failure =
          PlaybackFailure(failure.kind, failure.detail, signedIn: webSignIn?.signedIn ?? false);
    }
    switch (failure.kind) {
      case FailureKind.rateLimited:
        _rateLimitedUntil = DateTime.now().add(const Duration(minutes: 10));
      // What a yt-dlp behind YouTube's latest change looks like: a newer
      // one is looked for at once, and the video tried again with it.
      case FailureKind.challenge || FailureKind.forbidden || FailureKind.unknown:
        unawaited(_retryWithNewerYtDlp(item));
      case FailureKind.upcoming:
        _waitForStart(item);
      default:
    }
    // Nothing plays now, so nothing waits for the subtitle translation.
    if (!_subtitlesReady.isCompleted) _subtitlesReady.complete();
    _update(() {
      playbackError = failure.message;
      waitingForSubtitles = false;
      _waitingForStart = failure.kind == FailureKind.upcoming;
    });
  }

  /// Looks for a newer yt-dlp and newer stream settings after [item]
  /// failed in a way they may fix, and opens [item] again if either came
  /// and nothing else was asked for meanwhile.
  Future<void> _retryWithNewerYtDlp(VideoItem item) async {
    final serial = _playSerial;
    final (ytDlp, settings) = await (
      _tools?.refreshYtDlp() ?? Future.value(false),
      streamConfig?.refresh() ?? Future.value(false),
    ).wait;
    if (!ytDlp && !settings) return;
    if (_disposed || serial != _playSerial || playing?.id != item.id || playbackError == null) {
      return;
    }
    logInfo(
        'Opening ${item.id} again with ${ytDlp ? 'the newer yt-dlp' : 'newer stream settings'}');
    unawaited(play(item, keepMini: true));
  }

  /// Opens [item] again once it may have started: at its scheduled time
  /// when that is still ahead, otherwise every half minute, then less often.
  void _waitForStart(VideoItem item) {
    _startTimer?.cancel();
    final serial = _playSerial;
    final scheduled =
        (playing?.id == item.id ? scheduledStart : item.scheduledStart)?.difference(DateTime.now());
    final delay = scheduled != null && scheduled > const Duration(minutes: 1)
        ? scheduled + const Duration(seconds: 15)
        : Duration(seconds: min(30 * (1 << min(_startAttempts, 2)), 120));
    _startAttempts++;
    logWarn('${item.id} has not started, opening it again in ${delay.inSeconds} s');
    _startTimer = Timer(delay, () {
      if (_disposed || serial != _playSerial || playing?.id != item.id || !waitingForStart) return;
      unawaited(play(item, keepMini: true, retryingStart: true));
    });
  }

  /// Reopens the current video where it stopped after the network failed,
  /// or shows [message] once the attempts are used up.
  Future<void> _recover(String message) async {
    final item = _tracking;
    // Only the file of the video asked for, not one still there while
    // another opens.
    if (item == null || _recovering || item.id != playing?.id || _fileSerial != _playSerial) return;
    final serial = _playSerial;
    final position = _resumePoint.beforeFailure;
    if (!_recovery.tryAttempt(position: position)) {
      logError('Playback interrupted, gave up reconnecting ${item.id}: $message');
      _fail(item, PlaybackFailure.classify([message, ..._recentErrors]));
      return;
    }
    logWarn(
        'Playback interrupted, reconnecting ${item.id} at ${AppController._clock(position)}: $message');
    // Refused by the relay itself, whose socket the system took away: it
    // listens again and keeps serving this video.
    final revived = loopbackRefused(message) && _relayed == item.id ? reviveRelay() : null;
    if (revived != null) {
      logWarn('The local relay refused libmpv; listening again');
    } else if (_relayed == item.id && !_strictTls) {
      _unrelayed = item.id;
      logWarn('Playing ${item.id} without the local chunked relay');
    }
    // A split live stream that broke at once twice is played from HLS; one
    // that played a while, or broke once, gets new addresses and stays
    // split.
    if (_liveSplit == item.id &&
        DateTime.now().difference(_openedAt) < const Duration(minutes: 1)) {
      if (_liveSplitBroke == item.id) {
        _liveSplitOff = item.id;
        logWarn('Playing live ${item.id} from HLS, up to 1080p');
      } else {
        _liveSplitBroke = item.id;
      }
    }
    _notice(tr('Connection lost, reconnecting from {0}…', [AppController._clock(position)]));
    _recovering = true;
    _recoveryTimer?.cancel();
    try {
      // A new open also asks yt-dlp again, which replaces stream addresses
      // that expired while the video sat paused.
      _repository?.streams.forget(item.id);
      await revived;
      final opened = await _open(item, serial, start: position);
      if (!opened || serial != _playSerial) return;
      _recoveryTimer = Timer.periodic(PlaybackRecovery.stallTimeout, (_) {
        if (serial != _playSerial || !_recovery.awaitingProgress) {
          _recoveryTimer?.cancel();
        } else if (_recovery.stalled && player!.state.playing) {
          unawaited(_recover('Playback did not advance after reopening'));
        }
      });
    } finally {
      _recovering = false;
    }
  }

  /// Opens the current video again where it is after a long pause (see
  /// [LongPause]), with new stream addresses. A live stream is left alone.
  Future<void> _reopenAfterPause() async {
    final item = _tracking;
    if (item == null ||
        item.isLive ||
        _recovering ||
        item.id != playing?.id ||
        _fileSerial != _playSerial) {
      return;
    }
    final serial = _playSerial;
    final position = player?.state.position ?? _lastPosition;
    logInfo('Opening ${item.id} again after a long pause, at ${AppController._clock(position)}');
    _recovering = true;
    try {
      _repository?.streams.forget(item.id);
      await _open(item, serial, start: position);
    } finally {
      _recovering = false;
    }
  }

  /// Opens the playing video again where it is, soon after the playback
  /// strategy changed: its format, decoder and buffers then follow the new
  /// strategy right away (lower memory with 低资源占用), and the decoder
  /// options held while it played ([AppController._heldDecoder]) are set
  /// between the two files instead of mid-stream, which broke hardware VP9.
  ///
  /// Only the video playing when the strategy changed is opened again; once
  /// another one plays it opens with the new strategy anyway.
  void _scheduleStrategyReopen({int tries = 0}) {
    final id = playing?.id;
    if (id == null) return;
    _strategyReopen?.cancel();
    _strategyReopen = Timer(const Duration(milliseconds: 800), () {
      _strategyReopen = null;
      unawaited(_reopenForStrategy(id, tries));
    });
  }

  Future<void> _reopenForStrategy(String id, int tries) async {
    final item = _tracking;
    final player = this.player;
    if (_disposed || item == null || player == null || item.id != id || playing?.id != id) {
      return;
    }
    // Changed back before it was opened again: it plays as it should.
    if (_openedWith == settings.strategyNow) return;
    // A reconnect or the first open is under way: tried again after it,
    // for a while.
    if (_recovering || _fileSerial != _playSerial) {
      if (tries < 30) _scheduleStrategyReopen(tries: tries + 1);
      return;
    }
    final serial = _playSerial;
    final position = player.state.position;
    final wasPlaying = player.state.playing;
    logInfo('Opening ${item.id} again for the playback strategy '
        '${settings.strategyNow.name}${item.isLive ? '' : ', at ${AppController._clock(position)}'}');
    _recovering = true;
    try {
      await _open(item, serial,
          start: item.isLive || position <= Duration.zero ? null : position, play: wasPlaying);
    } finally {
      _recovering = false;
    }
  }

  /// The graphics device went away (a driver reset, say), so libmpv's
  /// hardware-decoded frames no longer reach the picture, which flickers or
  /// freezes. The video output is made again, on a new Direct3D device, and
  /// the video reopened where it was. When that happens again soon after,
  /// hardware decoding stays off until Lumtub restarts.
  Future<void> _remakeVideoOutput(Player player, String reason) async {
    final old = videoController;
    if (_remakingOutput || _disposed || old == null || this.player != player) return;
    _remakingOutput = true;
    final item = _tracking ?? playing;
    final position = _lastPosition;
    final now = DateTime.now();
    _outputRemade.removeWhere((at) => now.difference(at) > const Duration(minutes: 10));
    if (_outputRemade.length >= 3) {
      if (_outputRemade.length == 3) {
        _outputRemade.add(now);
        logError(
            'The graphics device keeps getting lost; leaving the video output as it is', reason);
        _notice(tr('The graphics driver keeps resetting; please restart Lumtub'));
      }
      _remakingOutput = false;
      return;
    }
    final again = _outputRemade.isNotEmpty;
    logWarn(
        'The graphics device was lost ($reason); making the video output again${again ? ' and decoding in software' : ''}');
    _recovering = true;
    try {
      await player.pause();
      await old.release();
      if (_disposed || this.player != player) return;
      videoController = null;
      _ensureVideo(player);
      _outputRemade.add(now);
      _update(() {});
      _notice(again
          ? tr('The graphics driver reset again; decoding in software until Lumtub restarts')
          : tr('The graphics driver reset; the picture was made again'));
      await videoController?.platform.future;
      // Making the output sets hwdec from the settings again.
      final platform = player.platform;
      if (again && platform is NativePlayer) await platform.setProperty('hwdec', 'no');
      if (item != null && !_disposed && playing?.id == item.id) {
        await _open(item, _playSerial, start: position > Duration.zero ? position : null);
      }
    } catch (e) {
      logError('Could not make the video output again', e);
    } finally {
      _recovering = false;
      _remakingOutput = false;
    }
  }
}
