part of 'app_controller.dart';

/// Subtitles, the subtitle list, chapter translation and speech recognition on the watch page.
extension SubtitleActions on AppController {
  /// Who translates [option], a translated subtitle, for the 字幕 panel:
  /// the chosen service's name, or null when YouTube does.
  String? subtitleTranslatorName(SubtitleOption option) =>
      _subtitleFiles.translatesItself(option) ? preferences.translation.service.subtitleName : null;

  /// Whether the main subtitle is YouTube's speech recognition (or ours),
  /// whose words may be misheard.
  bool get mainSubtitleAutomatic {
    final track = player?.state.track.subtitle;
    if (track == null) return false;
    final option = _shownOptions[track.title] ??
        details?.subtitles.where((o) => o.label == track.title).firstOrNull;
    if (option != null) {
      return option.kind == SubtitleKind.automatic || option.kind == SubtitleKind.speech;
    }
    return (track.language ?? '').endsWith('-orig');
  }

  Future<void> _restoreSubtitles(({String? main, SubtitleOption? second}) kept, int serial) async {
    final player = this.player;
    if (player == null) return;
    try {
      await player.stream.duration
          .firstWhere((d) => d > Duration.zero)
          .timeout(const Duration(seconds: 20));
    } on TimeoutException {
      return;
    }
    if (serial != _playSerial || this.player != player) return;
    final main = kept.main;
    if (main == '') {
      await player.setSubtitleTrack(SubtitleTrack.no());
    } else if (main != null) {
      final option =
          _shownOptions[main] ?? details?.subtitles.where((o) => o.label == main).firstOrNull;
      if (option != null && player.state.track.subtitle.title != main) await showSubtitle(option);
    }
    if (serial != _playSerial || this.player != player) return;
    final second = kept.second;
    if (second != null && secondarySubtitle?.label != second.label) {
      logDebug(
          () => 'Showing ${second.language} (${second.kind.name}) as the second subtitle again');
      await setSecondarySubtitle(second);
    }
  }

  /// Adds the subtitle files saved next to a downloaded video, the one in
  /// the preferred language selected, unless subtitles are set to stay off.
  Future<void> _addLocalSubtitles(LocalVideo local, int serial) async {
    final player = this.player;
    final platform = player?.platform;
    if (player == null ||
        platform is! NativePlayer ||
        local.subtitles.isEmpty ||
        settings.subtitleMode == SubtitleMode.off) {
      return;
    }
    if (settings.subtitleMode == SubtitleMode.foreign &&
        understands(local.info['language']?.toString(), settings.understood)) {
      return;
    }
    try {
      await player.stream.duration
          .firstWhere((d) => d > Duration.zero)
          .timeout(const Duration(seconds: 15));
      if (serial != _playSerial) return;
      final first = local.preferredSubtitle(settings.subtitleLanguage.mpvLangs.split(','));
      await platform.command(['sub-add', first.path, 'select']);
      await syncMainSubtitle();
      // A styled ASS beside the file is for other players.
      for (final other
          in local.subtitles.where((f) => f != first && !f.path.toLowerCase().endsWith('.ass'))) {
        await platform.command(['sub-add', other.path, 'auto']);
      }
    } catch (e) {
      logError('Could not load offline subtitles', e);
    }
  }

  /// Swaps the loaded track of [path] for the file's new contents (more of
  /// a translation), keeping it where it was shown: main, second or not at
  /// all. mpv's sub-reload would select it as the main one. False when no
  /// track of it is loaded, so its translation stops following playback.
  Future<bool> _subtitleFileUpdated(String path) async {
    final platform = player?.platform;
    if (platform is! NativePlayer) return false;
    // The subtitle list reads the file again.
    _cues.clear();
    _cueGeneration++;
    try {
      Future<List<Map<dynamic, dynamic>>> tracks() async {
        final list = jsonDecode(await platform.getProperty('track-list'));
        return [
          if (list is List<dynamic>)
            for (final t in list.whereType<Map<dynamic, dynamic>>())
              if (t['type'] == 'sub' && t['external-filename'] == path) t
        ];
      }

      final old = (await tracks()).firstOrNull;
      if (old == null) return false;
      final id = '${old['id']}';
      final main = await platform.getProperty('sid');
      final second = await platform.getProperty('secondary-sid');
      await platform
          .command(['sub-add', path, 'auto', '${old['title'] ?? ''}', '${old['lang'] ?? ''}']);
      final added = (await tracks()).where((t) => '${t['id']}' != id).lastOrNull;
      if (added == null) return true;
      final now = '${added['id']}';
      if (main == id) await platform.setProperty('sid', now);
      if (second == id) await platform.setProperty('secondary-sid', now);
      // A copy stays on screen until its copy of the new track replaces it.
      final copied = _subtitleCopies.values.any((c) => c.source == id);
      await platform.command(['sub-remove', id]);
      final player = this.player;
      if (copied && player != null) _restyleSubtitles(player, moved: (old: id, now: now));
      if (main == id) await syncMainSubtitle();
      logInfo('Subtitle translation updated; track $id replaced by ${added['id']}');
      return true;
    } catch (e) {
      logWarn('Could not reload the updated subtitle translation: $e');
      return true;
    }
  }

  /// Tells media_kit which main subtitle mpv shows, and this controller
  /// which second one. media_kit only learns of one chosen through its own
  /// setSubtitleTrack, not of one mpv picked as the file loaded, selected
  /// by sub-add or a sid change, and the subtitle panel reads both.
  Future<void> syncMainSubtitle() async {
    final player = this.player;
    final platform = player?.platform;
    if (player == null || platform is! NativePlayer) return;
    try {
      final tracks = await mpvSubtitleTracks(platform);
      final second = await platform.getProperty('secondary-sid');
      if (secondarySubtitle == null && second.isNotEmpty && second != 'no') {
        final title = tracks[second]?.title;
        final option = details?.subtitles.where((o) => o.label == title).firstOrNull;
        if (option != null) _update(() => secondarySubtitle = option);
      }
      final sid = await platform.getProperty('sid');
      if (sid.isEmpty || sid == player.state.track.subtitle.id) return;
      if (sid == 'no') return await player.setSubtitleTrack(SubtitleTrack.no());
      final track =
          player.state.tracks.subtitle.where((t) => t.id == sid).firstOrNull ?? tracks[sid];
      if (track != null) await player.setSubtitleTrack(track);
    } catch (e) {
      logWarn('Could not read the selected subtitle: $e');
    }
  }

  /// What to tell when a subtitle could not be shown: translation services
  /// that refused (all of them, after their pauses) are said to be busy,
  /// another translation failure gives its own reason.
  String _subtitleFailure(Object e) => switch (e) {
        TranslationException(busy: true) =>
          tr('The translation services are busy right now. Try these subtitles again in a minute.'),
        TranslationException(:final message) => message,
        _ => tr("Couldn't load these subtitles"),
      };

  /// [option] as a local file, fetched with retries; see [SubtitleFiles].
  Future<String> _subtitleFile(SubtitleOption option) async {
    try {
      return await _subtitleFiles.pathFor(option);
    } catch (e) {
      logWarn('Could not fetch subtitles ${option.language}: $e');
      rethrow;
    }
  }

  /// The lines for 字幕列表: of the main subtitle, each with the second
  /// subtitle's words spoken at the same time, or of the second one while
  /// it is the only one on. Read from the file the track came from, ours or
  /// the one mpv was given. Empty when there is no subtitle or it is not
  /// WebVTT or SRT.
  Future<List<PairedCue>> listedSubtitleCues() async {
    final player = this.player;
    final platform = player?.platform;
    if (player == null || platform is! NativePlayer) return const [];
    // Read from libmpv: media_kit's own idea of the tracks falls behind when
    // a finished translation replaces a track or mpv picks one itself.
    final shown = await _mpvSubtitles(platform);
    final track = shown?.main ?? player.state.track.subtitle;
    final off = track.id == 'no' || track.id == 'auto';
    final second = secondarySubtitle;
    // A second subtitle mpv shows that no option names is read as a track.
    final secondId = shown?.second ?? secondaryTrackId;
    final secondTrack = second != null || secondId == 'no'
        ? null
        : shown?.tracks[secondId] ??
            player.state.tracks.subtitle.where((t) => t.id == secondId).firstOrNull;
    Future<List<SubtitleCue>> secondCues() => second != null
        ? _optionCues(second)
        : secondTrack != null
            ? _trackCues(platform, secondTrack)
            : Future.value(const []);
    final hasSecond = second != null || secondTrack != null;
    final mode = preferences.subtitleListMode;
    // A translation on its own, as the first subtitle or as the second
    // with the first one off, is listed with the lines it was made from,
    // which stand first: on top, or alone with 只看第二字幕.
    Future<List<PairedCue>?> withOriginal(
        List<SubtitleCue> translation, SubtitleOption? original) async {
      if (original == null || mode == SubtitleListMode.first) return null;
      final from = await _optionCues(original);
      if (from.isEmpty) return null;
      return switch (mode) {
        SubtitleListMode.secondOver => pairSubtitleCues(translation, from),
        SubtitleListMode.second => pairSubtitleCues(from, const []),
        _ => pairSubtitleCues(from, translation),
      };
    }

    if (off && hasSecond) {
      final cues = await secondCues();
      return await withOriginal(cues, second == null ? null : _originalOf(second)) ??
          pairSubtitleCues(cues, const []);
    }
    if (off) return const [];
    if (hasSecond && mode == SubtitleListMode.second) {
      return pairSubtitleCues(await secondCues(), const []);
    }
    final main = await _trackCues(platform, track);
    if (!hasSecond) {
      final listed = await withOriginal(main, listedOriginalOf(track));
      if (listed != null) return listed;
    }
    if (!hasSecond || mode == SubtitleListMode.first) return pairSubtitleCues(main, const []);
    return pairSubtitleCues(main, await secondCues());
  }

  /// The lines to cast with the video: the subtitle shown, with the second
  /// one above it when that is on too, or the second alone; empty when
  /// none is shown or its lines cannot be read.
  Future<({List<SubtitleCue> cues, String? language})> castSubtitleCues() async {
    final player = this.player;
    final platform = player?.platform;
    if (player == null || platform is! NativePlayer) {
      return (cues: const <SubtitleCue>[], language: null);
    }
    final shown = await _mpvSubtitles(platform);
    final track = shown?.main ?? player.state.track.subtitle;
    final off = track.id == 'no' || track.id == 'auto';
    final second = secondarySubtitle;
    final secondId = shown?.second ?? secondaryTrackId;
    final secondTrack = second != null || secondId == 'no'
        ? null
        : shown?.tracks[secondId] ??
            player.state.tracks.subtitle.where((t) => t.id == secondId).firstOrNull;
    final main = off ? const <SubtitleCue>[] : await _trackCues(platform, track);
    final other = second != null
        ? await _optionCues(second)
        : secondTrack != null
            ? await _trackCues(platform, secondTrack)
            : const <SubtitleCue>[];
    final language = off ? second?.language ?? secondTrack?.language : track.language;
    return (cues: castSubtitleLines(main, other), language: language);
  }

  /// [chapterTranslation] when it is the playing video's.
  List<String>? get translatedChapters =>
      playing != null && chapterTranslationOf == playing!.id ? chapterTranslation : null;

  /// Translates the playing video's chapter titles into the language set
  /// for translations. Nothing is sent until asked.
  Future<void> translateChapters() async {
    final id = playing?.id;
    final chapters = details?.chapters ?? const [];
    if (id == null || chapters.isEmpty || translatingChapters) return;
    final language = preferences.translateTarget;
    _update(() => translatingChapters = true);
    chaptersChanged.value++;
    try {
      final titles = [for (final c in chapters) c.title.replaceAll('\n', ' ')];
      final translated = await translateForeignLines(textTranslator, titles.join('\n'), language,
          (line) => readsAs(line, language, chineseAsOne: preferences.chineseAsOne));
      final lines =
          ChurchWording.apply(translated, language, rite: playingRite, original: titles.join('\n'))
              .split('\n');
      if (playing?.id != id) return;
      _update(() {
        chapterTranslation = lines.length == titles.length ? lines : titles;
        chapterTranslationOf = id;
      });
    } on TranslationException catch (e) {
      _notice(e.message);
    } catch (e) {
      logWarn('Could not translate the chapters: $e');
      _notice(tr('Translation failed. Check your network or proxy.'));
    } finally {
      _update(() => translatingChapters = false);
      chaptersChanged.value++;
    }
  }

  /// The subtitle [track] was translated from, when it is a translation:
  /// the video's original-language one.
  SubtitleOption? listedOriginalOf(SubtitleTrack track) {
    final subtitles = details?.subtitles ?? const <SubtitleOption>[];
    final option = subtitles.where((o) => o.label == track.title).firstOrNull;
    return option == null ? null : _originalOf(option);
  }

  /// The main and second subtitle libmpv shows now, and its subtitle
  /// tracks by id; null when it cannot be asked.
  Future<({SubtitleTrack main, String second, Map<String, SubtitleTrack> tracks})?> _mpvSubtitles(
      NativePlayer platform) async {
    try {
      final tracks = await mpvSubtitleTracks(platform);
      String id(String value) => value.isEmpty || value == 'false' ? 'no' : value;
      final sid = id(await platform.getProperty('sid'));
      final second = id(await platform.getProperty('secondary-sid'));
      return (
        main: sid == 'no' ? SubtitleTrack.no() : tracks[sid] ?? SubtitleTrack.no(),
        second: second,
        tracks: tracks
      );
    } catch (e) {
      logWarn('Could not read the subtitles shown: $e');
      return null;
    }
  }

  SubtitleOption? _originalOf(SubtitleOption option) {
    if (option.kind != SubtitleKind.translated) return null;
    return originalSubtitle(details?.subtitles ?? const [], language: details?.language);
  }

  Future<List<SubtitleCue>> _optionCues(SubtitleOption option) => _cached(
      '${playing?.id}\u0000${option.url}',
      () async => File(await _subtitleFile(option)).readAsString());

  Future<List<SubtitleCue>> _trackCues(NativePlayer platform, SubtitleTrack track) async {
    // Lumtub's copy of a track is read from the track it copies.
    if (_subtitleCopies[track.id] case final copy?) {
      track = (await mpvSubtitleTracks(platform))[copy.source] ?? track;
    }
    final option = details?.subtitles.where((o) => o.label == track.title).firstOrNull;
    if (option != null) return _optionCues(option);
    final cues = await _cached('${playing?.id}\u0000${track.id}\u0000${track.title}', () async {
      final list = jsonDecode(await platform.getProperty('track-list'));
      final entry = list is List<dynamic>
          ? list
              .whereType<Map<dynamic, dynamic>>()
              .where((t) => t['type'] == 'sub' && '${t['id']}' == track.id)
              .firstOrNull
          : null;
      final source = entry?['external-filename'];
      if (source is String && source.startsWith(RegExp('https?://'))) {
        final response = await _http.get(Uri.parse(source)).timeout(const Duration(seconds: 20));
        if (response.statusCode == 200) {
          return utf8.decode(response.bodyBytes, allowMalformed: true);
        }
      } else if (source is String && await File(source).exists()) {
        return File(source).readAsString();
      }
      return null;
    });
    if (cues.isNotEmpty) return cues;
    // A track libmpv's ytdl_hook added has its own title, and its address
    // may be refused; the same language from the list reads the same lines.
    final language = track.language;
    final same = language == null
        ? null
        : details?.subtitles
            .where((o) => o.kind != SubtitleKind.translated && sameLanguage(o.language, language))
            .firstOrNull;
    return same == null ? cues : _optionCues(same);
  }

  Future<List<SubtitleCue>> _cached(String key, Future<String?> Function() read) async {
    if (_cues[key] case final cues?) return cues;
    // A file that grew while it was read (more of a translation) is read
    // again next time: lines read before keep no older text in place.
    final generation = _cueGeneration;
    String? text;
    try {
      text = await read();
    } catch (e) {
      logWarn('Could not read the subtitle lines: $e');
    }
    final cues = text == null ? const <SubtitleCue>[] : parseSubtitleCues(text);
    // A file read whole without lines it can read (an ASS track), or one
    // that could not be read three times, is not read again and again.
    final unreadable = cues.isEmpty && text != null && text.trim().isNotEmpty;
    final misses = cues.isNotEmpty || unreadable ? 0 : _cueMisses[key] = (_cueMisses[key] ?? 0) + 1;
    if (generation != _cueGeneration) return cues;
    if (cues.isNotEmpty || unreadable || misses >= 3) {
      _cueMisses.remove(key);
      if (_cues.length >= 4) _cues.remove(_cues.keys.first);
      _cues[key] = cues;
    }
    return cues;
  }

  /// The text of the subtitles on screen now, main and second.
  String get currentSubtitleText => shownSubtitleText(player?.state.subtitle ?? const []);

  /// [lines] from the player as a person reads them, for copying and for
  /// reading aloud: the second subtitle only while it is on (libmpv keeps
  /// its last line after it is turned off), and without the hidden copy of
  /// the main one that Lumtub's copy of the second one carries for libass.
  String shownSubtitleText(List<String> lines) {
    final secondCopy = _subtitleCopies[secondaryTrackId]?.second ?? false;
    final shown = <String>[];
    for (final (i, line) in lines.indexed) {
      if (i > 1 || (i == 1 && !secondaryOn)) continue;
      final text = i == 1 && secondCopy ? secondCopyOwnText(line) : line.trim();
      if (text.isNotEmpty) shown.add(text);
    }
    return shown.join('\n');
  }

  /// Turns the main subtitle off, or back on: the one shown before, else
  /// the first one loaded, else the video's own language. Remembered for
  /// later videos, as choosing in the subtitle panel is. True when it is
  /// now on, false when off, null when there was nothing to show.
  Future<bool?> toggleSubtitles() async {
    final player = this.player;
    if (player == null) return null;
    final current = player.state.track.subtitle;
    if (current.id != 'no' && current.id != 'auto') {
      _subtitleBeforeOff = current.title;
      await player.setSubtitleTrack(SubtitleTrack.no());
      await rememberSubtitleChoice(primary: true);
      return false;
    }
    final loaded = [
      for (final t in player.state.tracks.subtitle)
        if (t.id != 'no' && t.id != 'auto') t
    ];
    final before = _subtitleBeforeOff;
    final track = loaded.where((t) => before != null && t.title == before).firstOrNull;
    final details = this.details;
    final option = before == null
        ? null
        : _shownOptions[before] ?? details?.subtitles.where((o) => o.label == before).firstOrNull;
    if (track != null) {
      await player.setSubtitleTrack(track);
    } else if (option != null) {
      await showSubtitle(option);
    } else if (loaded.isNotEmpty) {
      await player.setSubtitleTrack(loaded.first);
    } else if (details != null && details.subtitles.isNotEmpty) {
      // Without a known original, the subtitle in the language the user
      // reads, not the first listed (YouTube lists them by name).
      await showSubtitle(originalSubtitle(details.subtitles, language: details.language) ??
          subtitleIn(details.subtitles, settings.subtitleLanguage.translation,
              language: details.language) ??
          details.subtitles.first);
    } else {
      return null;
    }
    final shown = player.state.track.subtitle.title;
    await rememberSubtitleChoice(
        primary: true,
        option:
            _shownOptions[shown] ?? details?.subtitles.where((o) => o.label == shown).firstOrNull);
    return true;
  }

  /// Shows [option], adding it to the player first if it is not loaded.
  Future<void> showSubtitle(SubtitleOption option) async {
    final player = this.player;
    final platform = player?.platform;
    if (player == null || platform is! NativePlayer) return;
    // Fetching or translating it can take long enough for another video
    // to open, which it is not for.
    final serial = _playSerial, videoId = playing?.id;
    bool moved() => this.player != player || serial != _playSerial || playing?.id != videoId;
    _shownOptions[option.label] = option;
    try {
      final loaded =
          subtitleTrackOf(await mpvSubtitleTracks(platform), option, leaving: _subtitleCopies.keys);
      if (moved()) return;
      if (loaded != null) {
        await player.setSubtitleTrack(loaded);
      } else {
        final file = await _subtitleFile(option);
        if (moved()) return;
        await platform.command(['sub-add', file, 'select', option.label, option.language]);
        await syncMainSubtitle();
      }
    } catch (e) {
      logError('Could not load subtitles ${option.language}', e);
      _notice(_subtitleFailure(e));
    }
  }

  /// Once the main subtitle is on, shows it in 第一字幕语言 (YouTube's
  /// translation when the video has none in it) and the subtitle 第二字幕语言
  /// names above it, unless that is the main one already.
  /// Waits until libmpv has loaded [id]'s file, which is when it takes
  /// subtitles; false when another video started or it never loaded.
  Future<bool> _fileLoaded(Player player, String id, int serial) async {
    final platform = player.platform;
    if (platform is! NativePlayer) return true;
    final until = DateTime.now().add(const Duration(seconds: 30));
    while (DateTime.now().isBefore(until)) {
      if (serial != _playSerial || this.player != player) return false;
      if (_openIssued == id && _fileSerial == serial) {
        try {
          // Unavailable from the moment a file is asked for until it loads;
          // unlike the duration, there for a live stream too.
          if ((await platform.getProperty('file-format')).isNotEmpty) return true;
        } catch (_) {}
      }
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
    logWarn('The file of $id did not load within 30 s; subtitles not chosen');
    return false;
  }

  Future<void> _autoSubtitles(VideoItem item, VideoDetails details, int serial) async {
    final player = this.player;
    if (player == null || details.subtitles.isEmpty || settings.subtitleMode == SubtitleMode.off) {
      return;
    }
    if (_secondaryAutoFor == item.id) return;
    // The details can arrive before libmpv has the file: a subtitle added
    // then is refused, and the second one would show alone.
    if (!await _fileLoaded(player, item.id, serial)) return;
    final local = _openedLocal == item.id;
    // A video in a language the user understands leaves subtitles off,
    // whatever mpv picked as it loaded; they can still be turned on.
    if (settings.subtitleMode == SubtitleMode.foreign) {
      final spoken = details.language ??
          details.subtitles.where((o) => o.kind == SubtitleKind.automatic).firstOrNull?.language;
      if (understands(spoken, settings.understood)) {
        _secondaryAutoFor = item.id;
        logDebug(
            () => 'Subtitles stay off: ${item.id} is in $spoken, a language the user understands');
        try {
          final platform = player.platform;
          if (platform is NativePlayer) await platform.setProperty('sid', 'no');
          await player.setSubtitleTrack(SubtitleTrack.no());
        } catch (_) {}
        return;
      }
    }
    // A download's own tracks give way to the ones picked here, as when
    // it streams: one written in two languages would show beside them.
    if (local) {
      final platform = player.platform;
      if (platform is NativePlayer) {
        try {
          await platform.setProperty('sid', 'no');
          await player.setSubtitleTrack(SubtitleTrack.no());
        } catch (_) {}
      }
    }
    bool shown(SubtitleTrack t) => t.id != 'no' && t.id != 'auto';
    // mpv picks the track itself as the file loads and does not say so;
    // ask it for a few seconds, then pick one here.
    for (var i = 0;
        i < 6 && _openedDirect != item.id && !local && !shown(player.state.track.subtitle);
        i++) {
      await syncMainSubtitle();
      if (serial != _playSerial || this.player != player) return;
      if (shown(player.state.track.subtitle)) break;
      await player.stream.track
          .firstWhere((t) => shown(t.subtitle))
          .timeout(const Duration(seconds: 1), onTimeout: () => player.state.track);
    }
    if (serial != _playSerial || this.player != player || _secondaryAutoFor == item.id) return;
    _secondaryAutoFor = item.id;
    var mainTitle = shown(player.state.track.subtitle) ? player.state.track.subtitle.title : null;
    var mainLanguage =
        shown(player.state.track.subtitle) ? player.state.track.subtitle.language : null;
    // Offline, a download's saved subtitles are all there is: none is
    // translated, which would need the network.
    final offline = details.subtitles.isNotEmpty &&
        details.subtitles.every((o) => Uri.tryParse(o.url)?.scheme == 'file');
    SubtitleOption? pick(List<SubtitleOption> options, TranslationLanguage target,
        {SubtitleOption? from, String? language}) {
      final option = subtitleIn(options, target, from: from, language: language);
      return offline && option?.kind == SubtitleKind.translated ? null : option;
    }

    final first = settings.subtitleLanguage.translation;
    final original = originalSubtitle(details.subtitles, language: details.language);
    var spoken = settings.subtitleOriginal ? original : null;
    final wanted = settings.secondarySubtitleLanguage;
    final target = settings.secondaryTarget;
    final manualOnly = settings.subtitleMode == SubtitleMode.manual;
    // The second subtitle in the first one's language: the first one shows
    // the language the video is spoken in instead, and when that is the
    // same language too, it shows alone, as the first subtitle.
    var alike = wanted == PlayerSettings.originalSubtitle
        ? settings.subtitleOriginal
        : !settings.subtitleOriginal && target?.code == first.code;
    if (alike &&
        target != null &&
        wanted != PlayerSettings.originalSubtitle &&
        original != null &&
        !speaks(original.language, target)) {
      spoken = original;
      alike = false;
    }
    final mainPlanned = alike
        ? (wanted == PlayerSettings.originalSubtitle
            ? original
            : pick(details.subtitles, target!, language: details.language))
        : spoken ?? pick(details.subtitles, first, language: details.language);
    final secondPlanned = alike
        ? null
        : wanted == PlayerSettings.originalSubtitle
            ? original
            : target == null
                ? null
                : pick(details.subtitles, target, language: details.language);
    // Playback waits only for a subtitle to be translated; one the video
    // has in the language wanted loads while it plays.
    final translating = (mainPlanned?.kind == SubtitleKind.translated && !manualOnly) ||
        secondPlanned?.kind == SubtitleKind.translated;
    if (!translating) _subtitlesSettled(serial);
    if (alike) {
      final only = mainPlanned;
      if (only != null &&
          only.label != mainTitle &&
          !(manualOnly && only.kind != SubtitleKind.uploaded)) {
        logDebug(() => 'Showing ${only.language} (${only.kind.name}) as the only subtitle');
        await showSubtitle(only);
      }
      return;
    }
    // 有人工字幕时开启 takes an uploaded subtitle only, as mpv's own pick
    // through ytdl_hook did.
    final manual = settings.subtitleMode == SubtitleMode.manual;
    final mainWanted = settings.subtitleMode.anySubtitle ||
        mainTitle != null ||
        (manual && (_openedDirect == item.id || local));
    if (mainWanted &&
        (mainTitle == null ||
            (spoken != null
                ? spoken.label != mainTitle && !sameLanguage(spoken.language, mainLanguage)
                : !speaks(mainLanguage, first)))) {
      final option = spoken ?? pick(details.subtitles, first, language: details.language);
      if (option != null &&
          option.label != mainTitle &&
          !(manual && mainTitle == null && option.kind != SubtitleKind.uploaded)) {
        logDebug(() => 'Showing ${option.language} (${option.kind.name}) as the main subtitle');
        await showSubtitle(option);
        if (serial != _playSerial || this.player != player) return;
        mainTitle = option.label;
        mainLanguage = option.language;
      }
    }
    final SubtitleOption? option;
    if (wanted == PlayerSettings.originalSubtitle) {
      option = originalSubtitle(details.subtitles, language: details.language);
      if (option == null || sameLanguage(option.language, mainLanguage)) return;
    } else {
      // A translation is of the first subtitle, so the two line up.
      final main = details.subtitles.where((o) => o.label == mainTitle).firstOrNull;
      option = target == null
          ? null
          : pick(details.subtitles, target, from: main, language: details.language);
      if (option == null || speaks(mainLanguage, target!)) {
        if (wanted.isNotEmpty) logWarn('No second subtitle in $wanted beside $mainLanguage');
        return;
      }
    }
    if (option.label == mainTitle || secondarySubtitle != null) return;
    final second = await _inItsLanguage(option, details.subtitles,
        from: details.subtitles.where((o) => o.label == mainTitle).firstOrNull,
        language: details.language);
    if (serial != _playSerial || this.player != player || secondarySubtitle != null) return;
    logDebug(() => 'Showing ${second.language} (${second.kind.name}) as the second subtitle');
    await setSecondarySubtitle(second);
  }

  /// [option], a subtitle the video has of its own, unless what it holds is
  /// plainly not in its language (an uploader's English labelled Chinese,
  /// or the words of [from] labelled Italian): then YouTube's translation
  /// of [from] into that language instead.
  Future<SubtitleOption> _inItsLanguage(SubtitleOption option, List<SubtitleOption> options,
      {SubtitleOption? from, String? language}) async {
    if (option.kind == SubtitleKind.translated) return option;
    final other = inOtherScript(option.language);
    if (!other && (from == null || sameLanguage(from.language, option.language))) return option;
    try {
      final text = await File(await _subtitleFile(option)).readAsString();
      if (other
          ? mayBeWrittenIn(text, option.language)
          : !WebVtt.sameWords(text, await File(await _subtitleFile(from!)).readAsString())) {
        return option;
      }
    } catch (_) {
      return option;
    }
    final target = TranslationLanguage.ofTag(option.language);
    final instead = target == null
        ? null
        : translationOf(options.where((o) => o.url != option.url).toList(), target,
            from: from, language: language);
    if (instead == null) return option;
    logWarn('The ${option.language} subtitle of the video is not in that language; '
        'showing a translation instead');
    return instead;
  }

  void _subtitlesSettled(int serial) {
    if (serial == _subtitlesSerial && !_subtitlesReady.isCompleted) _subtitlesReady.complete();
  }

  /// Starts the video of [serial], opened paused, once its subtitles are
  /// ready or after [subtitleWait], unless it was played or another video
  /// opened meanwhile.
  Future<void> _playOnceSubtitlesReady(int serial) async {
    final player = this.player;
    if (player == null) return;
    var started = player.state.playing;
    final watch = player.stream.playing.listen((playing) => started = started || playing);
    final ready = _subtitlesReady;
    try {
      if (!ready.isCompleted) {
        logInfo('Waiting for the subtitle translation before playing');
        _update(() => waitingForSubtitles = true);
      }
      await ready.future.timeout(AppController.subtitleWait,
          onTimeout: () => logWarn(
              'Subtitle translation not ready after ${AppController.subtitleWait.inSeconds} s; playing without it'));
    } finally {
      await watch.cancel();
      // A later video's wait is its own to end.
      if (waitingForSubtitles && serial == _subtitlesSerial) {
        _update(() => waitingForSubtitles = false);
      }
    }
    if (serial != _playSerial || this.player != player || started || playbackError != null) return;
    await player.play();
  }

  /// Keeps what was just chosen in the 字幕 panel for the videos after this
  /// one: the first subtitle ([primary]) on or off and in which language,
  /// or the second. [option] null is 关闭. Saved without a notice.
  Future<void> rememberSubtitleChoice({required bool primary, SubtitleOption? option}) async {
    final details = this.details;
    final spoken =
        details == null ? null : originalSubtitle(details.subtitles, language: details.language);
    final original = option != null && spoken != null && option.label == spoken.label;
    PlayerSettings next;
    if (primary) {
      if (option == null) {
        next = settings.copyWith(subtitleMode: SubtitleMode.off);
      } else {
        final language = SubtitleLanguage.values
            .where((l) => l != SubtitleLanguage.auto && speaks(option.language, l.translation))
            .firstOrNull;
        // Uploaded subtitles alone would miss the automatic one chosen.
        final mode =
            settings.subtitleMode == SubtitleMode.manual && option.kind == SubtitleKind.uploaded
                ? SubtitleMode.manual
                : settings.subtitleMode == SubtitleMode.foreign
                    ? SubtitleMode.foreign
                    : SubtitleMode.always;
        next = settings.copyWith(
          subtitleMode: mode,
          subtitleOriginal: original,
          subtitleLanguage: original
              ? null
              : language == null || language == settings.subtitleLanguage.resolved
                  ? null
                  : language,
        );
      }
    } else {
      final target = option == null
          ? null
          : TranslationLanguage.all.where((l) => speaks(option.language, l)).firstOrNull;
      next = settings.copyWith(
        secondarySubtitleLanguage: option == null
            ? ''
            : original
                ? PlayerSettings.originalSubtitle
                : target?.code,
        // A second subtitle needs the first one on to come back by itself.
        subtitleMode: option != null && settings.subtitleMode == SubtitleMode.off
            ? SubtitleMode.always
            : null,
      );
    }
    if (jsonEncode(next.toJson()) == jsonEncode(settings.toJson())) return;
    final player = this.player;
    if (player != null) {
      await PlayerOptionApplicator.apply(player, next,
          previous: _applied ?? settings, held: playing != null ? _heldDecoder : null);
    }
    _applied = next;
    _update(() => settings = next);
    if (player != null) _optionsApplied(player);
    await _settingsStore?.save(next);
  }

  /// Shows [option] (null: none) above the main subtitle.
  Future<void> setSecondarySubtitle(SubtitleOption? option) async {
    final player = this.player;
    if (player == null) return;
    final serial = _playSerial, videoId = playing?.id;
    if (option != null) _update(() => secondaryLoading = option);
    try {
      final platform = player.platform;
      final loaded = option == null ||
          platform is NativePlayer &&
              subtitleTrackOf(await mpvSubtitleTracks(platform), option,
                      leaving: _subtitleCopies.keys) !=
                  null;
      final file = loaded ? null : await _subtitleFile(option);
      if (this.player != player || serial != _playSerial || playing?.id != videoId) return;
      if (!await SecondarySubtitle.set(player, option,
          file: file, leaving: [..._subtitleCopies.keys])) {
        throw StateError('Subtitles not loaded');
      }
      _update(() => secondarySubtitle = option);
    } catch (e) {
      logError('Could not set secondary subtitles ${option?.language}', e);
      _notice(_subtitleFailure(e));
    } finally {
      if (identical(secondaryLoading, option)) _update(() => secondaryLoading = null);
    }
  }

  /// Moves libmpv's second subtitle to just above the main one in [lines],
  /// so a main subtitle on two or more lines does not run into it.
  void _placeSecondary(Player player, List<String> lines) {
    if (identical(player, this.player)) _mainSubtitle = lines;
    if (!settings.libassSubtitles || secondaryTrackId == 'no' || !identical(player, this.player)) {
      return;
    }
    final platform = player.platform;
    if (platform is! NativePlayer) return;
    final look = _libassLook;
    final font = settings.subtitleFont.isEmpty
        ? 'sans-serif'
        : PlayerSettings.fontForThisSystem(settings.subtitleFont);
    final position = LibassLayout.secondaryPosition(
      lines.isEmpty ? '' : lines.first,
      position: (100 - _subtitleLift).clamp(0, 100),
      scale: settings.subtitleScale,
      aspect: _canvasAspect,
      fontSize: look.fontSize(_drawnFamily ?? font),
      em: look.em,
      margin: look.margin,
      gap: look.gap,
      whole: _subtitleCopies[secondaryTrackId]?.second ?? false,
    );
    // Only scheduled: this runs while media_kit handles an mpv event.
    unawaited(platform
        .setProperty('secondary-sub-pos', position.toStringAsFixed(1))
        .catchError((Object e) => logDebug(() => 'Could not move the second subtitle: $e')));
  }

  /// On a desktop: the default font in the forms of the subtitle's language.
  /// On Android and iOS, where libmpv draws in one font with no fallback: the font
  /// that has every character of the main subtitle in [lines], or Flutter's
  /// view for the rest of the video when no one font has every character of
  /// either line.
  void _fitSubtitleFont(Player player, List<String> lines) {
    if (Platform.isLinux || Platform.isIOS) {
      // A face for the subtitles' character forms where the system has none.
      unawaited(ensureCjkFont(mainSubtitleLanguage));
      unawaited(ensureCjkFont(secondSubtitleLanguage));
    }
    // Fonts for scripts this Linux has none for.
    if (Platform.isLinux) unawaited(ensureScriptFonts(lines.join('\n')));
    if (!(Platform.isAndroid || Platform.isIOS)) {
      // A desktop: the font follows the track's language, sent once it
      // differs from the one libmpv has.
      final family =
          settings.libassSubtitles && identical(player, this.player) ? _drawnFamily : null;
      if (family != null && _libassSent['sub-font'] != family) _queueLibassLook();
      return;
    }
    if (!settings.libassSubtitles || libassCantDraw || !identical(player, this.player)) return;
    final platform = player.platform;
    final text = lines.join('\n').trim();
    if (platform is! NativePlayer || text.isEmpty) return;
    // The main and the second subtitle are drawn apart, each in its font.
    // Lumtub's copy of the second one also holds the main one's lines,
    // invisible, after a blank line: only its own lines are its font's.
    final secondCopy = _subtitleCopies[secondaryTrackId]?.second ?? false;
    final own = [
      for (final (i, line) in lines.indexed) i == 1 && secondCopy ? secondCopyOwnText(line) : line,
    ];
    // A second subtitle shown as it is takes the main one's style, font
    // included: that font must draw its lines too.
    final (:drawable, main: family) = AndroidSubtitleFonts.forLines(own,
        language: player.state.track.subtitle.language ?? '',
        together: !secondCopy && secondaryTrackId != 'no' && _secondReady);
    if (!drawable) {
      logInfo(
          'No one subtitle font draws "${text.length > 40 ? text.substring(0, 40) : text}"; Flutter draws this video\'s subtitles');
      _flutterDrawsSubtitles(player, platform);
      return;
    }
    if (family == null || family == _subtitleFamily) return;
    _subtitleFamily = family;
    _libassSent['sub-font'] = family;
    unawaited(platform
        .setProperty('sub-font', family)
        .catchError((Object e) => logDebug(() => 'Could not set the subtitle font: $e')));
    // Its size follows.
    _queueLibassLook();
  }

  /// Flutter's view draws this video's subtitles instead of libmpv: no
  /// font draws them, or the picture bypasses libmpv's renderer (an HDR
  /// surface on Android). [_resetSubtitleFont] undoes it for the next one.
  void _flutterDrawsSubtitles(Player player, NativePlayer platform) {
    if (libassCantDraw) return;
    _update(() => libassCantDraw = true);
    for (final name in ['sub-visibility', 'secondary-sub-visibility']) {
      unawaited(platform
          .setProperty(name, 'no')
          .catchError((Object e) => logDebug(() => 'Could not hide $name: $e')));
    }
    // The Flutter view shows the tracks themselves, not Lumtub's copies:
    // the second one's would show the main lines a second time.
    _restyleSubtitles(player);
  }

  /// libmpv draws this video's subtitles again after [_flutterDrawsSubtitles],
  /// if it is meant to.
  void _libassDrawsAgain(Player player) {
    if (!libassCantDraw) return;
    _update(() => libassCantDraw = false);
    if (player.platform is! NativePlayer || !settings.libassSubtitles || subtitlesOff) return;
    _showLibassSubtitles();
    _restyleSubtitles(player);
  }

  /// A new video: libmpv draws its subtitles again, if it is meant to.
  void _resetSubtitleFont() {
    _forgetSubtitleCopies();
    _forgetReveal();
    unawaited(_forgetShadowing());
    _studyVideoChanged();
    if (!libassCantDraw) return;
    libassCantDraw = false;
    final platform = player?.platform;
    if (platform is! NativePlayer || !settings.libassSubtitles || subtitlesOff) return;
    // The second one only in its copy: the new video's copy comes later.
    _showLibassSubtitles();
  }

  /// Raises subtitles drawn by mpv by [percent] of the picture's height,
  /// above the player's controls while they show; 0 puts them back.
  void liftSubtitles(int percent) {
    final player = this.player;
    if (player == null || percent == _subtitleLift) return;
    // Kept while the Flutter view draws, for when libmpv draws again.
    _subtitleLift = percent;
    if (!settings.libassSubtitles) return;
    final platform = player.platform;
    if (platform is! NativePlayer) return;
    // 字幕位置 is the margin below; this only lifts above the controls.
    final position = (100 - percent).clamp(0, 100);
    unawaited(platform
        .setProperty('sub-pos', '$position')
        .catchError((Object e) => logDebug(() => 'Could not move the subtitles: $e')));
    _placeSecondary(player, _mainSubtitle);
  }

  /// Reads the subtitles mpv shows after the current mpv event is handled.
  void _followSubtitles(Player player) {
    if (_subtitlesFollowing) return;
    _subtitlesFollowing = true;
    unawaited(Future(() async {
      _subtitlesFollowing = false;
      if (!identical(player, this.player)) return;
      if (secondaryTrackId == 'no') {
        if (secondarySubtitle != null && secondaryLoading == null) {
          _update(() => secondarySubtitle = null);
        }
      } else if (secondarySubtitle != null) {
        final platform = player.platform;
        try {
          final title = platform is NativePlayer
              ? (await mpvSubtitleTracks(platform))[secondaryTrackId]?.title
              : null;
          if (title != null && secondarySubtitle!.label != title) secondarySubtitle = null;
        } catch (e) {
          logDebug(() => 'Could not check the secondary subtitle title: $e');
        }
      }
      await syncMainSubtitle();
      _update(() {});
    }));
  }

  /// Whether 语音识别 has its address, model and key.
  bool get canRecognizeSpeech => intelligence.can(Capability.transcribe);

  Future<SubtitleOption?> _speechOptionFor(String videoId, VideoDetails details) async {
    if (AppController.hasOwnSubtitles(details)) return null;
    final saved = await speechStore?.of(videoId);
    return saved == null
        ? null
        : SubtitleOption(
            language: saved.language,
            name: '',
            url: saved.file.uri.toString(),
            kind: SubtitleKind.speech);
  }

  /// Shows [speech], or its translation into 第一字幕语言, unless subtitles
  /// are off.
  Future<void> _showSpeech(SubtitleOption speech, int serial, {bool asked = false}) async {
    if (settings.subtitleMode == SubtitleMode.off || serial != _playSerial) return;
    if (!asked &&
        settings.subtitleMode == SubtitleMode.foreign &&
        understands(speech.language, settings.understood)) {
      return;
    }
    final first = settings.subtitleLanguage.translation;
    final option = settings.subtitleOriginal || speaks(speech.language, first)
        ? speech
        : translationOf([speech], first) ?? speech;
    await showSubtitle(option);
  }

  /// Makes subtitles for the video playing from its audio (语音识别), shows
  /// them and keeps them for next time. The audio goes to the service set
  /// up under 翻译与 AI only now, when asked.
  Future<SubtitleOption> recognizeSpeech() async {
    final item = playing;
    final details = this.details;
    final repository = _repository;
    final paths = this.paths;
    final store = speechStore;
    if (item == null || details == null || repository == null || paths == null || store == null) {
      throw TranslationException(tr('No video is playing'));
    }
    if (speechJob.value != null) {
      throw TranslationException(tr('Another video is being recognized, please wait'));
    }
    final intelligence = this.intelligence;
    if (!intelligence.can(Capability.transcribe)) {
      throw TranslationException(
          tr('Set up the speech recognition service and key under Translation & AI first'));
    }
    final serial = _playSerial;
    final hint = details.language?.split('-').first.toLowerCase();
    final folder = Directory(
        '${(directories?.cache ?? Directory.systemTemp).path}${Platform.pathSeparator}speech-${item.id}');
    void stage(String text, [int done = 0, int total = 0]) =>
        speechJob.value = (videoId: item.id, stage: text, done: done, total: total);
    try {
      stage(tr('Downloading audio…'));
      final transcript = await jobs.run('speech:${item.id}', (job) async {
        final parts = await SpeechAudio.fetch(
          item.id,
          folder,
          ytDlp: repository.ytDlpPath,
          environment: repository.processEnvironment,
          proxy: proxy.ytDlpValue(settings.proxyMode),
          cacheDirectory: repository.cacheDirectory,
          deno: paths.deno,
        );
        stage(tr('Recognizing speech…'), 0, parts.length);
        final heard = await intelligence.transcribe(
          parts,
          language: hint,
          onProgress: (done, total) => stage(tr('Recognizing speech…'), done, total),
          cancelled: () => job.cancelled,
        );
        logInfo('Recognized speech of ${item.id} in ${parts.length} part(s)');
        return heard;
      },
          lane: intelligence.providerFor(Capability.transcribe)!.offline
              ? JobLane.heavy
              : JobLane.network,
          priority: JobPriority.watching);
      if (!transcript.vtt.contains('-->')) {
        throw TranslationException(tr('No speech was recognized'));
      }
      final language =
          (hint == null || hint.isEmpty ? null : details.language) ?? transcript.language ?? 'und';
      final file = await store.save(item.id, language, transcript.vtt,
          origin: transcript.origin.id, model: transcript.model);
      final option = SubtitleOption(
          language: language, name: '', url: file.uri.toString(), kind: SubtitleKind.speech);
      if (serial == _playSerial && playing?.id == item.id) {
        forgetSummary(item.id);
        _update(() => this.details = this.details?.withSpeechSubtitle(option));
        await _showSpeech(option, serial, asked: true);
      }
      return option;
    } on TranslationException {
      rethrow;
    } catch (e) {
      logError('Speech recognition failed for ${item.id}', e);
      throw TranslationException(tr('Speech recognition failed: {0}', [e]));
    } finally {
      speechJob.value = null;
      try {
        if (await folder.exists()) await folder.delete(recursive: true);
      } catch (e) {
        logDebug(() => 'Could not remove the speech subtitle folder: $e');
      }
    }
  }
}
