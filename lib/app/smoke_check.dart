part of 'app_controller.dart';

/// A check of the packaged app on a build machine, run only when
/// LUMTUB_SMOKE names a file to write the results to: it plays the video in
/// LUMTUB_SMOKE_VIDEO, then, if given, the YouTube video LUMTUB_SMOKE_YOUTUBE,
/// saves a picture of each and quits, with exit code 0 only when the local
/// video played.
///
/// An Android app gets no environment, so there the build machine asks for
/// the check with a file `run` in the app's own folder on shared storage,
/// which adb can write and, from Android 11, other apps cannot. The video
/// and the results stay in that folder, and `run` is removed once read, so
/// the check runs once.
extension SmokeCheck on AppController {
  static const _androidFolder =
      '/storage/emulated/0/Android/data/io.github.lumtub.lumtub/files/smoke';

  static final bool _androidAsked = () {
    if (!Platform.isAndroid) return false;
    final run = File('$_androidFolder/run');
    try {
      if (!run.existsSync()) return false;
      run.deleteSync();
      return true;
    } catch (_) {
      return false;
    }
  }();

  /// On Android the check also keeps libmpv's detailed notes in the log:
  /// the build machine has nothing else to read when a play stalls.
  static bool get detailedLog => _androidAsked;

  static String? get _outFile =>
      _androidAsked ? '$_androidFolder/result.json' : Platform.environment['LUMTUB_SMOKE'];

  static String? get _localVideo =>
      _androidAsked ? '$_androidFolder/test.mp4' : Platform.environment['LUMTUB_SMOKE_VIDEO'];

  static String? get _youtubeVideo =>
      _androidAsked ? null : Platform.environment['LUMTUB_SMOKE_YOUTUBE'];

  /// The open films the showcase plays in place of streams, by video id
  /// ([_openFilm]); empty outside the showcase.
  static final Map<String, LocalVideo> _films = {};

  /// The open film to play as video [id], or null.
  static LocalVideo? film(String id) => _films[id];

  static bool get requested => (_outFile?.isNotEmpty ?? false) || (_showcase?.isNotEmpty ?? false);

  /// A pure green box the player's controls draw over the picture
  /// (LUMTUB_SMOKE_SENTINEL=1), so a check of the screen can tell that
  /// Flutter's drawing shows over a picture drawn outside its texture.
  static bool get sentinel => requested && Platform.environment['LUMTUB_SMOKE_SENTINEL'] == '1';

  /// A folder to fill with pictures of the main pages, for the README. The
  /// app asks for each picture by writing `want-<name>` there and waits for
  /// the build script to take it as `<name>.png`.
  static String? get _showcase => Platform.environment['LUMTUB_SHOWCASE'];

  Future<void> runShowcase() async {
    final folder = Directory(_showcase!);
    Future<void> shot(String name, {Duration settle = const Duration(seconds: 25)}) async {
      await Future<void>.delayed(settle);
      final want = File('${folder.path}/want-$name');
      final picture = File('${folder.path}/$name.png');
      await want.writeAsString(name);
      final clock = Stopwatch()..start();
      while (!picture.existsSync() && clock.elapsed < const Duration(seconds: 30)) {
        await Future<void>.delayed(const Duration(milliseconds: 300));
      }
      logInfo('Showcase $name: ${picture.existsSync() ? 'taken' : 'missed'}');
    }

    try {
      await _seedShowcase();
      for (final dark in [false, true]) {
        await saveAppearance(
            appearance.copyWith(themeMode: dark ? ThemeMode.dark : ThemeMode.light));
        final theme = dark ? 'dark' : 'light';
        navigate(PageMode.home);
        await shot('home-$theme', settle: Duration(seconds: dark ? 25 : 40));
        clearSearch();
        navigate(PageMode.explore);
        await shot('explore-$theme');
        if (dark) continue;
        await search('Blender open movie');
        await shot('search-$theme');
        openChannel(const ChannelRef('UCSMOQeBJ2RAnuFungnQOxLg', 'Blender'));
        await shot('channel-$theme');
        navigate(PageMode.settings);
        await shot('settings-$theme', settle: const Duration(seconds: 5));
      }
      if (Platform.environment['LUMTUB_TOUR'] == '1') {
        await _tour(folder);
      }
      final start = appearance;
      for (final language in ['', 'zh-Hans']) {
        if (language.isNotEmpty) {
          await readLanguage(AppLanguage(language));
          setLanguage(AppLanguage(language));
          _update(() {});
        }
        final suffix = language.isEmpty ? '' : '-$language';
        try {
          await _watchShots(shot, suffix);
          await _featureShots(shot, suffix);
        } catch (e) {
          logError('Feature pictures failed', e);
        }
      }
      setLanguage(start.language);
      _update(() {});
    } catch (e) {
      logError('Showcase failed', e);
    }
    try {
      await shutdown(install: false).timeout(const Duration(seconds: 20));
    } catch (e) {
      logDebug(() => 'Shutdown after the smoke check failed: $e');
    }
    exit(0);
  }

  /// The window glass check (docs/specs/window-glass.md): with
  /// LUMTUB_GLASS_CHECK=1 the app shows itself without glass, with a glass
  /// frame and as a glass window, in a light and a dark skin, and asks the
  /// build script (windows|linux|macos/packaging/glass-check.*) for a
  /// picture of the screen under the window each time; the script tells
  /// from them whether what is behind the window showed through.
  Future<void> runGlassCheck() async {
    final folder = Directory(_showcase!);
    final answers = <String, Object?>{};
    Future<void> shot(String name, AppearanceSettings look) async {
      await saveAppearance(look);
      // The runner answers, the theme follows, the compositor catches up.
      await Future<void>.delayed(const Duration(seconds: 4));
      final state = WindowGlass.state.value;
      answers[name] = {'asked': look.windowGlass, 'shown': state.shown, 'blurred': state.blurred};
      final picture = File('${folder.path}/$name.png');
      await File('${folder.path}/want-$name').writeAsString(name);
      final clock = Stopwatch()..start();
      while (!picture.existsSync() && clock.elapsed < const Duration(seconds: 30)) {
        await Future<void>.delayed(const Duration(milliseconds: 300));
      }
      logInfo('Glass check $name: ${picture.existsSync() ? 'taken' : 'missed'}, $state');
    }

    try {
      // Long enough for the first frame and the window to come up.
      await Future<void>.delayed(const Duration(seconds: 8));
      // Without the system's blur: what the app and the window manager do.
      // CI machines have no graphics card, and macOS and Windows then draw
      // their blur solid, so the blur is pictured on its own.
      final light = appearance.copyWith(
          skin: 'aero', themeMode: ThemeMode.light, windowGlassClarity: 1, windowGlassBlur: false);
      await shot('glass-off', light.copyWith(windowGlass: false));
      await shot('glass-frame', light.copyWith(windowGlass: true, windowGlassWhole: false));
      await shot('glass-whole', light.copyWith(windowGlass: true, windowGlassWhole: true));
      await shot('glass-blur',
          light.copyWith(windowGlass: true, windowGlassWhole: false, windowGlassBlur: true));
      final dark = light.copyWith(skin: 'obsidian', themeMode: ThemeMode.dark);
      await shot('glass-dark-off', dark.copyWith(windowGlass: false));
      await shot('glass-dark-frame', dark.copyWith(windowGlass: true, windowGlassWhole: false));
      await File('${folder.path}/glass-state.json').writeAsString(jsonEncode(answers));
    } catch (e) {
      logError('Glass check failed', e);
    }
    try {
      await shutdown(install: false).timeout(const Duration(seconds: 20));
    } catch (e) {
      logDebug(() => 'Shutdown after the glass check failed: $e');
    }
    exit(0);
  }

  /// Channels followed and videos watched before the pictures, so 为你推荐
  /// has something to go on and its cards say why they are there.
  static const _showcaseChannels = [
    ChannelRef('UCsXVk37bltHxD1rDPwtNM8Q', 'Kurzgesagt – In a Nutshell'),
    ChannelRef('UCSMOQeBJ2RAnuFungnQOxLg', 'Blender'),
    ChannelRef('UCYO_jab_esuFRV4b17AJtAw', '3Blue1Brown'),
    ChannelRef('UCLA_DiR1FfKNvjuUpBHmylQ', 'NASA'),
  ];

  /// Videos YouTube finds for [query] that are neither live nor short.
  Future<List<VideoItem>> _showcaseSearch(String query, {int count = 10}) async {
    final repository = _repository;
    if (repository == null) return const [];
    final listing = repository.search(query, sp: searchParams(type: SearchFilter.videos));
    try {
      final found = (await listing.next(count).toList().timeout(const Duration(seconds: 60)))
          .whereType<VideoItem>();
      return found.where((v) => !v.isLive && !v.isUpcoming && (v.duration ?? 0) > 120).toList();
    } catch (e) {
      logWarn('Showcase could not search for $query: $e');
      return const [];
    } finally {
      listing.close();
    }
  }

  Future<void> _seedShowcase() async {
    library?.followAll(_showcaseChannels);
    for (final channel in _showcaseChannels) {
      final found = await _showcaseSearch(channel.name);
      for (final item in found
          .where(
              (v) => v.channel.toLowerCase().contains(channel.name.split(' ').first.toLowerCase()))
          .take(2)
          .toList()
          .reversed) {
        await _history?.record(item);
      }
    }
    logInfo('Showcase history: ${history.length} videos');
    // The watched videos stay off the home page, so 为你推荐 is what shows.
    await savePreferences(preferences.copyWith(homeShowRecent: false, homeShowContinue: false));
    await refreshHomeFeed(force: true);
  }

  Future<String> _mpvText(String name) async {
    final native = player?.platform;
    if (native is! NativePlayer) return '';
    try {
      return await native.getProperty(name);
    } catch (_) {
      return '';
    }
  }

  Future<void> _waitFor(bool Function() done, Duration limit) async {
    final clock = Stopwatch()..start();
    while (!done() && clock.elapsed < limit) {
      await Future<void>.delayed(const Duration(milliseconds: 500));
    }
  }

  /// Plays [item] from the open film [name] of the folder
  /// LUMTUB_SHOWCASE_FILMS, the same film as [item] is on YouTube, as a
  /// download of it plays; false without the file. YouTube's bot check
  /// refuses the computers the pictures are taken on, so nothing streams
  /// there.
  Future<bool> _openFilm(VideoItem item, String name) async {
    final folder = Platform.environment['LUMTUB_SHOWCASE_FILMS'];
    if (folder == null || folder.isEmpty) return false;
    final file = File('$folder/$name');
    if (!file.existsSync()) return false;
    SmokeCheck._films[item.id] = LocalVideo(file, const {}, const [], const []);
    unawaited(play(item));
    return true;
  }

  /// Seeks into the open film: twenty seconds in, or to the middle of a
  /// short clip, which is paused there so it does not end under the picture.
  Future<void> _intoFilm(Player player) async {
    await _waitFor(() => player.state.duration > Duration.zero, const Duration(seconds: 10));
    final length = player.state.duration;
    if (length >= const Duration(seconds: 45)) {
      await player.seek(const Duration(seconds: 20));
    } else {
      await player.seek(length ~/ 2);
      await player.pause();
    }
  }

  /// The watch page with an open film playing, in the light and the dark
  /// side of the skin, named with [suffix] for the interface language.
  Future<void> _watchShots(
      Future<void> Function(String name, {Duration settle}) shot, String suffix) async {
    final player = this.player;
    if (player == null) return;
    final before = appearance;
    try {
      // Neither picture says where an earlier one left the film.
      library?.clearProgress();
      await saveAppearance(before.copyWith(themeMode: ThemeMode.light));
      const item = VideoItem(
          id: 'aqz-KE-bpKQ',
          title: 'Big Buck Bunny 60fps 4K - Official Blender Foundation Short Film',
          channel: 'Blender',
          url: 'https://www.youtube.com/watch?v=aqz-KE-bpKQ');
      if (await _openFilm(item, 'bunny.mkv')) {
        await _waitFor(
            () => player.state.position >= const Duration(seconds: 2), const Duration(seconds: 60));
        await _intoFilm(player);
        await shot('watch-light$suffix', settle: const Duration(seconds: 12));
        await saveAppearance(before.copyWith(themeMode: ThemeMode.dark));
        await shot('watch-dark$suffix', settle: const Duration(seconds: 15));
        stopWatching();
        return;
      }
      unawaited(play(item));
      await _waitFor(
          () => player.state.position >= const Duration(seconds: 5), const Duration(seconds: 120));
      await player.seek(const Duration(minutes: 1, seconds: 40));
      await shot('watch-light$suffix', settle: const Duration(seconds: 12));
      await saveAppearance(before.copyWith(themeMode: ThemeMode.dark));
      await shot('watch-dark$suffix', settle: const Duration(seconds: 15));
      stopWatching();
    } finally {
      await saveAppearance(before);
    }
  }

  /// Pictures of what sets Lumtub apart, named with [suffix] for the
  /// interface language: 为你推荐 with its reasons, a video with two
  /// subtitles, a live stream with 弹幕, and 探索 by spoken language.
  Future<void> _featureShots(
      Future<void> Function(String name, {Duration settle}) shot, String suffix) async {
    final settingsBefore = settings;
    final danmakuBefore = preferences.danmaku;
    Future<void> part(String name, Future<void> Function() run) async {
      try {
        await run();
      } catch (e, stack) {
        logError('Showcase $name$suffix failed', e, stack);
      }
    }

    // The default skin's light side, as a new user first sees the app.
    await saveAppearance(appearance.copyWith(themeMode: ThemeMode.light));
    await part('home-reasons', () async {
      await refreshHomeFeed(force: true);
      navigate(PageMode.home);
      await Future<void>.delayed(const Duration(seconds: 5));
      // To the top of the page, which the tour leaves scrolled, then the
      // pointer out of the way, where it raises no tooltip (Linux only).
      await File('$_showcase/xdo-top').writeAsString('mousemove --window %W 640 420 '
          'click --repeat 30 --delay 50 4 mousemove --window %W 1270 700');
      await shot('home-reasons$suffix', settle: const Duration(seconds: 30));
    });
    await part('explore-language', () async {
      clearSearch();
      navigate(PageMode.explore);
      setExplore(
          section: ExploreSection.popular,
          language: suffix.isEmpty ? ExploreLanguage.it : ExploreLanguage.ja);
      // Science rather than everything, which is mostly the news.
      final science = exploreTopicsFor(exploreSection).indexWhere((t) => t.key == 'Science');
      if (science >= 0) setExplore(topic: science);
      await shot('explore-language$suffix');
      setExplore(topic: 0, language: ExploreLanguage.any);
    });
    final player = this.player;
    if (player == null) return;

    // A video with English captions, with a translation under them: Chinese
    // under English for the English interface, and English under Chinese
    // for the Chinese one.
    await part('watch-subtitles', () async {
      await setDanmaku(danmakuBefore.copyWith(enabled: false));
      await saveSettings(settingsBefore.copyWith(
        subtitleMode: SubtitleMode.always,
        secondarySubtitleLanguage: suffix.isEmpty ? 'zh-CN' : PlayerSettings.originalSubtitle,
      ));
      // The open film carries an English and a Chinese track of its lines.
      const film = VideoItem(
          id: 'eRsGyueVLvQ',
          title: 'Sintel - Open Movie by Blender Foundation',
          channel: 'Blender',
          url: 'https://www.youtube.com/watch?v=eRsGyueVLvQ');
      final native = player.platform;
      if (native is NativePlayer && await _openFilm(film, 'sintel.mkv')) {
        await _waitFor(
            () => player.state.position >= const Duration(seconds: 2), const Duration(seconds: 60));
        await _intoFilm(player);
        await Future<void>.delayed(const Duration(seconds: 3));
        // The translation above the line: Chinese above English in English,
        // English above Chinese in Chinese.
        await native.setProperty('sid', suffix.isEmpty ? '1' : '2');
        await native.setProperty('secondary-sid', suffix.isEmpty ? '2' : '1');
        await native.setProperty('sub-visibility', 'yes');
        await native.setProperty('secondary-sub-visibility', 'yes');
        await player.pause();
        await Future<void>.delayed(const Duration(seconds: 2));
        final both = (await _mpvText('sub-text')).trim().isNotEmpty &&
            (await _mpvText('secondary-sub-text')).trim().isNotEmpty;
        logInfo('Showcase subtitles of the film: ${both ? 'both shown' : 'not both'}');
        await shot('watch-subtitles$suffix', settle: const Duration(seconds: 2));
        stopWatching();
        return;
      }
      final found = await _showcaseSearch('Kurzgesagt In a Nutshell');
      final video = found
          .where((v) => v.channel.contains('Kurzgesagt') && (v.duration ?? 0) > 240)
          .firstOrNull;
      if (video == null) throw StateError('No Kurzgesagt video found');
      unawaited(play(video));
      await _waitFor(
          () => player.state.position >= const Duration(seconds: 3), const Duration(seconds: 120));
      await player.seek(Duration(seconds: (video.duration! * 0.3).round()));
      var both = false;
      final clock = Stopwatch()..start();
      while (!both && clock.elapsed < const Duration(seconds: 60)) {
        await Future<void>.delayed(const Duration(milliseconds: 500));
        both = (await _mpvText('sub-text')).trim().isNotEmpty &&
            (await _mpvText('secondary-sub-text')).trim().isNotEmpty;
      }
      logInfo('Showcase subtitles of ${video.id}: ${both ? 'both shown' : 'not both'}');
      await shot('watch-subtitles$suffix', settle: const Duration(milliseconds: 300));
      stopWatching();
    });

    // A live stream whose chat flies across the picture.
    await part('danmaku', () async {
      await saveSettings(settingsBefore.copyWith(subtitleMode: SubtitleMode.off));
      await setDanmaku(danmakuBefore.copyWith(enabled: true));
      unawaited(play(const VideoItem(
          id: 'jfKfPfyJRdk',
          title: 'lofi hip hop radio',
          channel: 'Lofi Girl',
          url: 'https://www.youtube.com/watch?v=jfKfPfyJRdk',
          liveStatus: 'is_live')));
      await _waitFor(
          () => player.state.position >= const Duration(seconds: 3), const Duration(seconds: 120));
      await shot('danmaku$suffix', settle: const Duration(seconds: 40));
      stopWatching();
    });
    await setDanmaku(danmakuBefore);
    await saveSettings(settingsBefore);

    // A few skins on the home page.
    await part('skins', () async {
      final before = appearance;
      navigate(PageMode.home);
      try {
        for (final skin in const ['aero', 'player', 'onebit']) {
          await saveAppearance(before.copyWith(skin: skin));
          await shot('skin-$skin$suffix', settle: const Duration(seconds: 4));
        }
      } finally {
        await saveAppearance(before);
      }
    });
  }

  /// A recorded walk through the app's pages for the promo video; no video
  /// plays, as the build machine has no graphics card to play one smoothly.
  /// The build script starts recording to the file `rec-start` names and
  /// stops at `rec-stop`; it runs each `xdo-*` file's text as xdotool
  /// arguments on the window (%W stands for it). Each scene's start, in
  /// milliseconds since the recording began, goes to scenes.txt.
  Future<void> _tour(Directory folder) async {
    final scenes = File('${folder.path}/scenes.txt');
    final clock = Stopwatch();
    var step = 0;
    Future<void> wait(num seconds) =>
        Future<void>.delayed(Duration(milliseconds: (seconds * 1000).round()));
    Future<void> scene(String name) =>
        scenes.writeAsString('$name ${clock.elapsedMilliseconds}\n', mode: FileMode.append);
    Future<void> signal(String name, [String text = '']) async {
      final file = File('${folder.path}/$name');
      await file.writeAsString(text);
      final waited = Stopwatch()..start();
      while (file.existsSync() && waited.elapsed < const Duration(seconds: 10)) {
        await wait(0.1);
      }
    }

    Future<void> xdo(String args) => signal('xdo-${(step++).toString().padLeft(3, '0')}', args);
    final start = appearance;
    try {
      await saveAppearance(start.copyWith(themeMode: ThemeMode.dark, palette: ''));
      navigate(PageMode.home);
      await wait(4);
      await signal('rec-start', 'tour.mp4');
      clock.start();
      await wait(1);

      await scene('home');
      await wait(1.5);
      await xdo('mousemove --window %W 640 420 click --repeat 5 --delay 400 5');
      await wait(2.5);
      await xdo('mousemove --window %W 640 420 click --repeat 5 --delay 300 4');

      clearSearch();
      navigate(PageMode.explore);
      await wait(0.5);
      await scene('explore');
      await wait(5);

      openChannel(const ChannelRef('UCSMOQeBJ2RAnuFungnQOxLg', 'Blender'));
      await wait(4);
      await scene('palettes');
      final looks = <(String, ThemeMode)>[
        ('', ThemeMode.light),
        ('ricePaper', ThemeMode.light),
        ('inkBamboo', ThemeMode.light),
        ('rime', ThemeMode.light),
        ('sandstone', ThemeMode.light),
        ('fallingPetals', ThemeMode.light),
        ('candlelight', ThemeMode.dark),
        ('nightVoyage', ThemeMode.dark),
        ('pineSoot', ThemeMode.dark),
        ('duskHills', ThemeMode.dark),
        ('', ThemeMode.dark),
      ];
      for (final (palette, mode) in looks) {
        await saveAppearance(appearance.copyWith(
            skin: palette.isEmpty ? '' : paletteSkinId(palette), palette: '', themeMode: mode));
        await wait(1.2);
      }

      navigate(PageMode.settings);
      await wait(1);
      await scene('languages');
      for (final tag in [
        'en',
        'zh-Hans',
        'ja',
        'ko',
        'es',
        'fr',
        'de',
        'ru',
        'ar',
        'hi',
        'pt',
        'he',
        'th',
        'vi',
        'uk',
        'el',
        'bn',
        'fa',
        'my',
        'ka',
        'am',
        'eo',
        'la',
        'en'
      ]) {
        await readLanguage(AppLanguage(tag));
        setLanguage(AppLanguage(tag));
        _update(() {});
        await wait(0.8);
      }
      await scene('end');
      await wait(1);
      await signal('rec-stop');
    } catch (e) {
      logError('Tour failed', e);
      await signal('rec-stop');
    }
    setLanguage(start.language);
    await saveAppearance(start);
  }

  /// Writes what the check found so far. On Android, where the build
  /// machine cannot read the app's own folder, the app's log is copied
  /// beside it too.
  Future<void> _smokeProgress(File out, Map<String, Object?> results) async {
    await out.writeAsString(jsonEncode(results));
    await _smokeCopyLog();
  }

  Future<void> _smokeCopyLog() async {
    final log = AppLog.current;
    if (!_androidAsked || log == null) return;
    try {
      await log.flush();
      // Written, not copied: a copy keeps the log's owner-only mode, which
      // adb cannot read.
      await File('$_androidFolder/lumtub.log').writeAsBytes(await log.file.readAsBytes());
    } on FileSystemException catch (e) {
      logDebug(() => 'Could not copy the log for the smoke check: $e');
    }
  }

  Future<void> runSmokeCheck() async {
    final out = File(_outFile!);
    // A play that stalls still leaves the log for the build machine.
    final logCopies = _androidAsked
        ? Timer.periodic(const Duration(seconds: 15), (_) => unawaited(_smokeCopyLog()))
        : null;
    final results = <String, Object?>{
      'version': appVersion,
      'system': Platform.operatingSystemVersion
    };
    var passed = false;
    try {
      final player = this.player;
      if (player == null) throw StateError('No player: ${error ?? status}');
      final local = _localVideo;
      if (local != null && local.isNotEmpty) {
        _ensureVideo(player);
        final native = player.platform;
        if (Platform.isAndroid && native is NativePlayer) {
          // The emulator's MediaCodec decoder with copy-back (goldfish,
          // mediacodec-copy) now and then stops giving frames while
          // libmpv's output changes: every input buffer stays taken and
          // libmpv's core asks for one forever. So the check never uses
          // copy-back: the video starts in software, and the decoder opens
          // again straight on the direct surface, as after a MediaCodec
          // error ([_androidHardwareAgain]); libmpv's renderer is then
          // checked with software decoding.
          await native.setProperty('hwdec', 'no');
        }
        await _smokeOpen(player, local);
        results['local'] = await _smokeWatch(player, '${out.path}.local.png');
        passed = (results['local']! as Map)['played'] == true;
        // Written as it goes, so a check that stalls later still leaves
        // what it found.
        await _smokeProgress(out, results);
        if (Platform.isAndroid) {
          // Above, MediaCodec may have drawn straight to the screen; a
          // picture setting keeps the picture in libmpv's renderer
          // (gpu-next), which is checked here too.
          final before = settings.copyWith(hwdec: 'no');
          await saveSettings(before.copyWith(picture: {...before.picture, 'brightness': 1}));
          await _smokeOpen(player, local);
          final rendered = await _smokeWatch(player, '${out.path}.rendered.png');
          results['rendered'] = rendered;
          await _smokeProgress(out, results);
          passed = passed && rendered['played'] == true;
          await saveSettings(before);
        }
        final bilingual = await _smokeBilingual(player, local, out.path);
        results['bilingual'] = bilingual;
        passed = passed && bilingual['apart'] == true;
      }
      final youtube = _youtubeVideo;
      if (youtube != null && youtube.isNotEmpty) {
        try {
          unawaited(play(VideoItem(
              id: youtube,
              title: youtube,
              channel: '',
              url: 'https://www.youtube.com/watch?v=$youtube')));
          results['youtube'] = await _smokeWatch(player, '${out.path}.youtube.png',
              wait: const Duration(seconds: 120));
        } catch (e) {
          results['youtube'] = {'played': false, 'error': '$e'};
        }
        // Reported only; YouTube often refuses build machines.
        try {
          final checks = await runNetworkCheck((_) {}).timeout(const Duration(minutes: 3));
          results['network'] = [
            for (final c in checks)
              '${c.name}: ${c.skipped ? 'skipped' : c.ok ? 'ok' : 'failed'} ${c.ms ?? ''} ms · ${c.route} · ${c.detail}'
          ];
          final samples =
              await runPlaybackTest((_) {}, seconds: 5).timeout(const Duration(minutes: 4));
          results['playbackTest'] = [
            for (final s in samples)
              '${s.codec.label}: ${s.error ?? '${s.picture} ${s.decoder} cpu ${s.cpuPercent?.round()}% ${s.memoryMb} MB dropped ${s.dropped}'}'
          ];
        } catch (e) {
          results['diagnostics'] = '$e';
        }
      }
    } catch (e, stack) {
      results['error'] = '$e\n$stack';
    }
    results['passed'] = passed;
    logCopies?.cancel();
    final text = const JsonEncoder.withIndent('  ').convert(results);
    logInfo('Smoke check: $text');
    await out.writeAsString(text);
    await _smokeCopyLog();
    try {
      await shutdown(install: false).timeout(const Duration(seconds: 20));
    } catch (e) {
      logDebug(() => 'Shutdown after the smoke check failed: $e');
    }
    exit(passed ? 0 : 1);
  }

  /// Two subtitles drawn by libmpv (libass): a main one from automatic
  /// captions, whose every cue repeats the line before as YouTube's do, and
  /// a yellow second one (Latin letters: a build machine may have no font
  /// for Chinese, and libass leaves out what no font draws), which must sit wholly above the main one. Told
  /// apart by colour in pictures of the frame with and without them.
  Future<Map<String, Object?>> _smokeBilingual(Player player, String video, String out) async {
    final native = player.platform;
    if (native is! NativePlayer) return {'apart': true, 'skipped': 'no libmpv'};
    final before = settings;
    final result = <String, Object?>{};
    try {
      await saveSettings(before.copyWith(libassSubtitles: true, secondaryColor: 0xFFFF00));
      final main = File('$out.captions.vtt'), second = File('$out.translation.vtt');
      await main.writeAsString('''WEBVTT
Kind: captions
Language: en

00:00:00.000 --> 00:00:02.000 align:start position:0%
of AI systems escaping the box meant to<00:00:01.000><c> contain</c>

00:00:02.000 --> 00:00:02.010 align:start position:0%
contain them, and a technical
\u0020

00:00:02.010 --> 00:00:30.000 align:start position:0%
contain them, and a technical
discussion<00:00:03.000><c> of</c><00:00:03.500><c> the</c><00:00:04.000><c> various</c><00:00:04.500><c> future</c>
''');
      await second.writeAsString('''WEBVTT

00:00:00.000 --> 00:00:30.000
Escaping the box meant to hold them, and a technical talk
''');
      _ensureVideo(player);
      await player.open(Media(video), play: false);
      Future<String?> added(File file) async {
        final list = jsonDecode(await native.getProperty('track-list'));
        return list is List
            ? list
                .whereType<Map<Object?, Object?>>()
                .where((t) => t['type'] == 'sub' && t['external-filename'] == file.path)
                .map((t) => '${t['id']}')
                .lastOrNull
            : null;
      }

      final clock = Stopwatch()..start();
      while (clock.elapsed < const Duration(seconds: 20) && (player.state.width ?? 0) == 0) {
        await Future<void>.delayed(const Duration(milliseconds: 250));
      }
      await native.command(['sub-add', main.path, 'select', 'English', 'en']);
      await native.command(['sub-add', second.path, 'auto', 'Chinese', 'zh']);
      final secondId = await added(second);
      if (secondId != null) await native.setProperty('secondary-sid', secondId);
      // One still frame for both pictures: the test video moves, and a
      // yellow or white part of it moving would pass for letters.
      await native.setProperty('pause', 'yes');
      await native.command(['seek', '4', 'absolute+exact']);
      // Both copies on, the second one shown.
      bool ready() =>
          (_subtitleCopies[_mainTrackId]?.second == false) &&
          (_subtitleCopies[secondaryTrackId]?.second ?? false);
      clock.reset();
      while (clock.elapsed < const Duration(seconds: 30) &&
          !(ready() && await native.getProperty('secondary-sub-visibility') == 'yes')) {
        await Future<void>.delayed(const Duration(milliseconds: 250));
      }
      result['copies'] = ready();
      await native.setProperty('pause', 'yes');
      await Future<void>.delayed(const Duration(seconds: 2));
      result['paused'] = await native.getProperty('pause');
      // Kept beside the results for a look when the check fails.
      final shown = File('$out.bilingual.png'), plain = File('$out.bilingual-plain.png');
      for (final (file, subtitles) in [(shown, true), (plain, false)]) {
        final png = await player.screenshot(format: 'image/png', includeLibassSubtitles: subtitles);
        if (png == null) throw StateError('No picture of the frame (subtitles: $subtitles)');
        await file.writeAsBytes(png);
      }
      Future<(Uint8List, int)> rgba(File file) async {
        final codec = await ui.instantiateImageCodec(await file.readAsBytes());
        final image = (await codec.getNextFrame()).image;
        final data = await image.toByteData();
        return (data!.buffer.asUint8List(), image.width);
      }

      final (withSubtitles, width) = await rgba(shown);
      final (without, _) = await rgba(plain);
      final found = subtitleOverlap(withSubtitles, without, width, second: 0xFFFF00);
      result
        ..['apart'] = found.apart
        ..['second'] = '${found.secondTop}-${found.secondBottom}'
        ..['main'] = '${found.mainTop}-${found.mainBottom}'
        ..['sharedRows'] = found.sharedRows;
    } catch (e) {
      result['apart'] = false;
      result['error'] = '$e';
    } finally {
      try {
        await player.stop();
        await saveSettings(before);
      } catch (e) {
        logDebug(() => 'Could not end the bilingual subtitle check: $e');
      }
    }
    return result;
  }

  /// Opens [path] as the app opens a video. On Android, and in the desktop
  /// HDR checks, it is played as a downloaded video is: on the watch page,
  /// whose picture view gives MediaCodec its surface or leaves the HDR
  /// surface's box clear, and with the decoder and video output chosen
  /// once frames show. Elsewhere the file opens in the player alone and
  /// [_smokeWatch] chooses the output.
  Future<void> _smokeOpen(Player player, String path) async {
    final watchPage = Platform.isAndroid ||
        Platform.environment['LUMTUB_SMOKE_HDR_SCREEN'] == '1' ||
        Platform.environment['LUMTUB_SMOKE_WATCH_PAGE'] == '1';
    if (!watchPage) {
      await _hdrDecodingBack(player);
      await player.open(Media(path));
      return;
    }
    final item = VideoItem(id: 'smoke-check', title: 'Smoke check', channel: '', url: path);
    final serial = ++_playSerial;
    _update(() {
      playing = item;
      mini = false;
    });
    await _hdrDecodingBack(player);
    await _applyHeldDecoder(player);
    await _openLocal(item, serial, LocalVideo(File(path), const {}, const [], const []));
  }

  /// Lets the video play on the watch page for [time] and measures what
  /// drawing it costs: the process's CPU time, the frames Flutter drew and
  /// the video output's own timings (LUMTUB_SMOKE_HOLD seconds).
  Future<Map<String, Object?>> _smokeHold(Player player, Duration time) async {
    final native = player.platform;
    if (native is NativePlayer) await _frameStats(native);
    var frames = 0;
    var raster = Duration.zero;
    void count(List<ui.FrameTiming> timings) {
      frames += timings.length;
      for (final timing in timings) {
        raster += timing.rasterDuration;
      }
    }

    WidgetsBinding.instance.addTimingsCallback(count);
    final cpu = NativeCore.processCpuMs();
    final clock = Stopwatch()..start();
    final from = player.state.position;
    await Future<void>.delayed(time);
    final used = NativeCore.processCpuMs();
    WidgetsBinding.instance.removeTimingsCallback(count);
    final seconds = clock.elapsedMilliseconds / 1000;
    return {
      'seconds': seconds,
      'played': (player.state.position - from).inMilliseconds / 1000,
      'direct': _directOutput,
      // Under the window now, not moved aside to the texture.
      'shownDirect': videoController?.notifier.value?.directSurface.value ?? false,
      'cpuPercent': cpu == null || used == null ? null : ((used - cpu) / 10 / seconds).round(),
      'flutterFrames': frames,
      'rasterMs': frames == 0 ? 0 : (raster.inMicroseconds / 1000 / frames).toStringAsFixed(1),
      if (native is NativePlayer) 'output': await _frameStats(native),
    };
  }

  /// Waits until [player] is five seconds into a video with a picture.
  Future<Map<String, Object?>> _smokeWatch(Player player, String picture,
      {Duration wait = const Duration(seconds: 60)}) async {
    final clock = Stopwatch()..start();
    // The output is chosen half a second after frames show; on Android the
    // picture may then move to the direct surface, which reopens the track.
    while (clock.elapsed < wait &&
        !(player.state.position > const Duration(milliseconds: 500) &&
            (player.state.width ?? 0) > 0)) {
      await Future<void>.delayed(const Duration(milliseconds: 250));
    }
    logInfo('Smoke check: frames at ${player.state.position.inMilliseconds} ms, '
        '${player.state.width}x${player.state.height}');
    if (!Platform.isAndroid) {
      try {
        await inspectCurrentDecoder(delay: const Duration(milliseconds: 500))
            .timeout(const Duration(seconds: 20));
      } on TimeoutException {
        logWarn('Smoke check: choosing the output took over 20 s');
      }
    }
    while (clock.elapsed < wait &&
        !(player.state.position >= const Duration(seconds: 5) && (player.state.width ?? 0) > 0)) {
      await Future<void>.delayed(const Duration(milliseconds: 250));
    }
    final played =
        player.state.position >= const Duration(seconds: 3) && (player.state.width ?? 0) > 0;
    final hold = int.tryParse(Platform.environment['LUMTUB_SMOKE_HOLD'] ?? '') ?? 0;
    final held = played && hold > 0 ? await _smokeHold(player, Duration(seconds: hold)) : null;
    final result = <String, Object?>{
      'played': played,
      'seconds': clock.elapsedMilliseconds / 1000,
      'position': player.state.position.inMilliseconds / 1000,
      'size': '${player.state.width}x${player.state.height}',
      'error': playbackError,
      if (!Platform.isIOS) 'direct': _directOutput,
      if (held != null) 'hold': held,
    };
    final native = player.platform;
    if (native is NativePlayer) {
      for (final name in ['hwdec-current', 'video-codec', 'current-vo', 'current-ao', 'path']) {
        try {
          // Bounded: libmpv answers only once its core is free.
          result[name] = await native.getProperty(name).timeout(const Duration(seconds: 10));
        } catch (e) {
          logDebug(() => 'Could not read an mpv property for the smoke check ($name): $e');
        }
      }
    }
    try {
      // Bounded: with the picture straight from MediaCodec there may be no
      // frame for libmpv to take.
      final shot =
          await player.screenshot(format: 'image/png').timeout(const Duration(seconds: 10));
      if (shot != null) await File(picture).writeAsBytes(shot);
      result['picture'] = shot?.length;
    } catch (e) {
      result['picture'] = '$e';
    }
    try {
      await player.stop().timeout(const Duration(seconds: 10));
    } on TimeoutException {
      result['stop'] = 'libmpv did not stop within 10 s';
    }
    return result;
  }
}
