part of 'app_controller.dart';

/// Sign-in changes and the account lists on the YouTube side.
extension AccountActions on AppController {
  /// The history keeps a video as it was when it was watched, so a stream
  /// watched live would stay 直播中 after it ended. Streams marked live or
  /// upcoming there are asked again, at most every 10 minutes.
  Future<void> checkHistoryLive() async {
    final store = _history;
    final last = _historyLiveChecked;
    if (store == null ||
        (last != null && DateTime.now().difference(last) < const Duration(minutes: 10))) {
      return;
    }
    final marked = [
      for (final item in store.items)
        if (item.isLive || item.isUpcoming) item
    ].take(20).toList();
    if (marked.isEmpty) return;
    _historyLiveChecked = DateTime.now();
    final states = await mapLimited(marked, 4, (item) async {
      try {
        final bytes = await _liveProbe.fetch(
            item.id, 'videoDetails.videoId,videoDetails.isLive,videoDetails.isUpcoming',
            expect: 'videoDetails');
        // No videoDetails (a bot check or a removed video) says nothing.
        if (!utf8.decode(bytes, allowMalformed: true).contains('"videoDetails"')) {
          return item.liveStatus;
        }
        return await liveStateOf(bytes) ?? 'was_live';
      } catch (_) {
        return item.liveStatus;
      }
    });
    final changed = {
      for (final (i, item) in marked.indexed)
        if (states[i] != item.liveStatus) item.id: states[i]
    };
    if (changed.isEmpty || _disposed) return;
    logInfo('History: ${changed.length} of ${marked.length} streams marked live changed');
    await store.setLiveStatus(changed);
    _update(() {});
  }

  /// The TV-code sign-in is gone since 0.2.54: its saved token is deleted
  /// once, so it is not kept on the device for nothing.
  void _forgetTvSignIn(String folder) {
    final file = File('$folder${Platform.pathSeparator}youtube-tv.bin');
    try {
      if (file.existsSync()) {
        file.deleteSync();
        logInfo('Deleted the TV-code sign-in, which Lumtub no longer uses');
      }
    } on FileSystemException catch (e) {
      logWarn('Could not delete the TV-code sign-in: $e');
    }
  }

  void _webSignInChanged() {
    final web = webSignIn;
    // A new sign-in is tried again even after YouTube refused the old one.
    final fresh = web != null && web.signIns != _webSignIns;
    if (fresh) {
      _webSignIns = web.signIns;
      comments.webRefused = false;
    }
    // Another channel of the account: its history, playlists and
    // suggestions replace the old one's, as after a new sign-in.
    final switched = web != null && web.channelSwitches != _webChannelSwitches;
    if (switched) {
      _webChannelSwitches = web.channelSwitches;
      comments.webRefused = false;
    }
    final signedIn = web?.signedIn ?? false;
    if (signedIn != _webWasSignedIn || switched) {
      _webWasSignedIn = signedIn;
      youtubeHistory?.dispose();
      youtubeHistory = null;
      youtubePlaylists = const [];
      _youtubePlaylistsRead = false;
      // Signed in just now: YouTube's own suggestions join the feed.
      if (signedIn && homeFeed != null) unawaited(refreshHomeFeed(force: true, keep: true));
    }
    account?.webChanged(fresh: fresh);
    bell?.update();
    notifyListeners();
  }

  /// Opens what the notification [notice] is about (a video, a post, a
  /// channel or a playlist) and marks it read; false when Lumtub has no
  /// page for its address, which then opens in the browser.
  Future<bool> openNotice(YoutubeNotice notice) async {
    bell?.opened(notice);
    final link = notice.link;
    if (link == null) return true;
    if (AppController.parseYoutubeId(link) == null && YoutubeLink.parse(link) == null) {
      return false;
    }
    await search(link);
    return true;
  }

  /// Reads the account's YouTube playlists the first time 播放列表 shows.
  void ensureYoutubePlaylists() {
    if (_youtubePlaylistsRead || !(accountFeed?.available ?? false)) return;
    _youtubePlaylistsRead = true;
    unawaited(loadYoutubePlaylists());
  }

  /// Reads the account's YouTube playlists again.
  Future<void> loadYoutubePlaylists() async {
    final feed = accountFeed;
    if (feed == null || !feed.available || youtubePlaylistsLoading) return;
    youtubePlaylistsLoading = true;
    notifyListeners();
    try {
      final found = await feed.accountPlaylists();
      if (feed.available) youtubePlaylists = found;
    } catch (e) {
      logWarn('Could not read the YouTube playlists: $e');
    } finally {
      youtubePlaylistsLoading = false;
      if (!_disposed) notifyListeners();
    }
  }

  /// 观看历史 › YouTube: the account's history on YouTube, loaded the first
  /// time it is shown.
  VideoListLoader? openYoutubeHistory({bool reload = false}) {
    final feed = accountFeed;
    if (feed == null || !feed.available) return null;
    if (reload) {
      youtubeHistory?.dispose();
      youtubeHistory = null;
    }
    return youtubeHistory ??= VideoListLoader(
        () => Listing(() => feed.lines(YoutubeAccountFeed.history)),
        pageSize: 40,
        name: 'YouTube history')
      ..addListener(_passOn('youtube history'))
      ..loadMore();
  }

  /// Whether [playlist] is the account's own, read signed in.
  bool _isAccountPlaylist(PlaylistResult playlist) =>
      playlist.id == YoutubeAccountFeed.watchLaterId ||
      playlist.id == YoutubeAccountFeed.likedId ||
      youtubePlaylists.any((list) => list.id == playlist.id);
}
