part of 'app_controller.dart';

/// Moving between pages: the back stack, channels, playlists, search options, the home feed and history.
extension NavigationActions on AppController {
  /// Opens [target]; 返回 comes back to where this was.
  void navigate(PageMode target) {
    if (target != mode || onWatchPage) _remember();
    _go(target);
  }

  void _go(PageMode target) {
    setPip(false);
    final keep = _keepsPlaying;
    if (!keep) _leavePlayback();
    if (target == PageMode.home) unawaited(refreshHomeFeed());
    if (target == PageMode.home || target == PageMode.history) unawaited(checkHistoryLive());
    _saveProgress(now: true);
    if (target == PageMode.subscriptions && preferences.feedAutoRefresh) {
      unawaited(library?.refreshFeed(interval: Duration(minutes: preferences.feedRefreshMinutes)));
    }
    _update(() {
      mode = target;
      if (keep) {
        mini = true;
      } else {
        playing = null;
        playbackError = null;
      }
    });
    if (!keep) {
      _syncDanmaku();
      _unload();
    }
  }

  /// Leaves the video without keeping it in the mini player: an open still
  /// under way, its recovery and its live chat end with it.
  void _leavePlayback() {
    if (playing != null) _finishWatching();
    _saveProgress(now: true);
    _countWatchTime(flush: true);
    _stopCurrentChat();
    _tracking = null;
    _stallTimer?.cancel();
    _recoveryTimer?.cancel();
    _strategyReopen?.cancel();
    _startTimer?.cancel();
    _cancelLineOnce();
    _recovery.reset();
    _settled.stop();
    ++_playSerial;
  }

  /// What is on screen now, as 返回 would come back to it.
  BackEntry get _here {
    final video = playing;
    if (video != null && !mini) {
      final state = player?.state;
      // A video that had finished starts over rather than ending again.
      final ended = state == null ||
          (state.duration > Duration.zero &&
              state.position > state.duration - const Duration(seconds: 5));
      return BackEntry.video(video,
          mode: mode, position: ended ? null : state.position, queue: queue);
    }
    return BackEntry.page(mode,
        query: _query,
        channel: channel,
        channelTab: channelTab,
        playlistId: openPlaylistId,
        youtubePlaylist: youtubePlaylist);
  }

  void _remember() {
    if (!_restoring && ready) _back.push(_here);
  }

  /// Whether 返回 has somewhere to go.
  bool get canGoBack =>
      !_back.isEmpty ||
      onWatchPage ||
      _query != null ||
      mode != PageMode.home ||
      channelQuery != null;

  /// Goes back to the previous page or video: a search inside a channel is
  /// cleared first; with nothing earlier it closes the video, then the
  /// search, then goes home.
  void goBack() {
    if (!onWatchPage && mode == PageMode.channel && channelQuery != null) return searchChannel('');
    BackEntry? entry;
    do {
      entry = _back.pop();
    } while (entry != null && !onWatchPage && entry.same(_here));
    _restoring = true;
    try {
      if (entry != null) {
        _restore(entry);
      } else if (onWatchPage) {
        // Nothing earlier: leave the watch page for the page under it.
        _go(mode);
      } else if (_query != null) {
        clearSearch();
      } else if (mode != PageMode.home) {
        _go(PageMode.home);
      }
    } finally {
      _restoring = false;
    }
  }

  void _restore(BackEntry entry) {
    final video = entry.video;
    if (video != null) {
      if (mini && playing?.id == video.id) return expandMini();
      unawaited(play(video, from: entry.queue.isEmpty ? null : entry.queue, at: entry.position));
      return;
    }
    switch (entry.mode) {
      case PageMode.explore:
        final query = entry.query;
        if (query == null) {
          openExplore();
        } else if (query == _query) {
          _go(PageMode.explore);
        } else {
          unawaited(search(query));
        }
      case PageMode.channel:
        final ref = entry.channel;
        if (ref == null) return _go(PageMode.home);
        if (ref.id != channel?.id) {
          openChannel(ref);
        } else {
          _go(PageMode.channel);
        }
        if (entry.channelTab != channelTab) setChannelTab(entry.channelTab);
      case PageMode.youtubePlaylist:
        final playlist = entry.youtubePlaylist;
        if (playlist == null) return _go(PageMode.home);
        if (playlist.id != youtubePlaylist?.id) {
          openYoutubePlaylist(playlist);
        } else {
          _go(PageMode.youtubePlaylist);
        }
      case PageMode.playlist:
        final id = entry.playlistId;
        if (id == null) return _go(PageMode.home);
        openPlaylist(id);
      case final mode:
        _go(mode);
    }
  }

  /// Opens [ref]'s page with its uploads.
  /// Opens the channel of [handle] (`@name`), looking its id up first; for
  /// lists that name a channel only by its handle.
  Future<void> openChannelByHandle(String handle) async {
    final id = await channelIdOfHandle(_http, handle);
    if (id == null) {
      _notice(tr('Could not find the channel {0}', [handle]));
      return;
    }
    openChannel(ChannelRef(id, handle.replaceFirst(RegExp(r'^@'), '')));
  }

  /// Opens the channel of [item]. Some lists, such as YouTube's TV home,
  /// name the channel without its id; then the id comes from the video's
  /// own page, as playing it would read it.
  Future<void> openChannelOf(VideoItem item) async {
    if (item.channelRef case final ref?) return openChannel(ref);
    final repository = _repository;
    if (repository == null) return;
    try {
      final resolved = await repository.streams.resolve(item.id, _formatFor(item.id),
          formatSort: _formatSort, membersOnly: item.membersOnly);
      if (resolved.details.channelId case final id? when ChannelRef.isValidId(id)) {
        return openChannel(ChannelRef(id, resolved.details.channel));
      }
    } catch (e) {
      logWarn('Could not find the channel of ${item.id}: $e');
    }
    _notice(tr('Could not find the channel {0}', [item.channel]));
  }

  /// Opens a channel known only by its id, as a pasted link names it; its
  /// name comes with the first page of its videos.
  void openChannelFromLink(ChannelRef ref) {
    openChannel(ref);
    if (ref.name.isNotEmpty) return;
    final loader = channelVideos;
    if (loader == null) return;
    void named() {
      final name = loader.items
          .map((item) => item.channel)
          .firstWhere((name) => name.isNotEmpty && name != 'YouTube', orElse: () => '');
      if (name.isEmpty && loader.loading) return;
      loader.removeListener(named);
      if (name.isNotEmpty && channel?.id == ref.id && (channel?.name.isEmpty ?? false)) {
        _update(() => channel = ChannelRef(ref.id, name, ref.avatar));
      }
    }

    loader.addListener(named);
  }

  void openChannel(ChannelRef ref) {
    final repository = _repository;
    if (repository == null) return;
    _remember();
    channelVideos?.dispose();
    channelPosts?.dispose();
    channelPosts = null;
    channel = ref;
    channelQuery = null;
    final tabs = channelTabs = _tabsByChannel[ref.id];
    // A channel known to have no uploads opens on the first tab it has.
    final first = tabs == null || tabs.contains(ChannelTab.videos)
        ? ChannelTab.videos
        : ChannelTab.values.firstWhere(tabs.contains);
    channelTab = first;
    channelSort = _sortFor(ref, first);
    channelLength = SearchDuration.any;
    if (first == ChannelTab.posts) {
      channelVideos = null;
      channelPosts = PostsLoader(_posts, ref)..addListener(_passOn('channel'));
      unawaited(channelPosts!.loadMore());
    } else {
      channelVideos = _channelLoader(repository, ref, first, channelSort);
    }
    _go(PageMode.channel);
  }

  /// The tabs of channel [ref] are [tabs]: only those are offered, and a
  /// tab it lacks gives way to the first it has. O(1) but for the switch.
  void _foundChannelTabs(ChannelRef ref, Set<ChannelTab> tabs) {
    _tabsByChannel
      ..remove(ref.id)
      ..[ref.id] = tabs;
    while (_tabsByChannel.length > 200) {
      _tabsByChannel.remove(_tabsByChannel.keys.first);
    }
    if (channel?.id != ref.id) return;
    if (!setEquals(channelTabs, tabs)) _update(() => channelTabs = tabs);
    if (tabs.contains(channelTab)) return;
    // Heard while the tab's own listing reads, which the switch replaces.
    scheduleMicrotask(() {
      if (channel?.id != ref.id || tabs.contains(channelTab)) return;
      setChannelTab(ChannelTab.values.firstWhere(tabs.contains));
    });
  }

  /// Shows another tab of the open channel.
  void setChannelTab(ChannelTab tab) {
    final repository = _repository;
    final ref = channel;
    if (repository == null || ref == null) return;
    _update(() {
      channelTab = tab;
      channelSort = _sortFor(ref, tab);
      channelQuery = null;
      channelVideos?.dispose();
      channelVideos = null;
      channelPosts?.dispose();
      channelPosts = null;
      if (tab == ChannelTab.posts) {
        channelPosts = PostsLoader(_posts, ref)..addListener(_passOn('channel'));
        unawaited(channelPosts!.loadMore());
      } else {
        channelVideos = _channelLoader(repository, ref, tab, channelSort);
      }
    });
  }

  /// The order last picked on [ref], where it fits [tab]; newest first
  /// otherwise.
  ChannelSort _sortFor(ChannelRef ref, ChannelTab tab) {
    final sort = preferences.channelSorts[ref.id];
    return sort != null && sort.fits(tab) ? sort : ChannelSort.latest;
  }

  /// Lists the open channel tab in [sort] order.
  void setChannelSort(ChannelSort sort) {
    final repository = _repository;
    final ref = channel;
    if (repository == null || ref == null || sort == channelSort) return;
    _update(() {
      channelSort = sort;
      final tab = channelTab;
      channelVideos?.dispose();
      channelVideos = _channelLoader(repository, ref, tab, sort);
    });
    // Kept for the next time the channel opens; the latest picked last, so
    // the oldest go first once there are too many.
    final sorts = {...preferences.channelSorts}..remove(ref.id);
    if (sort != ChannelSort.latest) sorts[ref.id] = sort;
    while (sorts.length > AppPreferences.channelSortsKept) {
      sorts.remove(sorts.keys.first);
    }
    unawaited(savePreferences(preferences.copyWith(channelSorts: sorts)));
  }

  /// Shows only the open channel tab's videos of [length].
  void setChannelLength(SearchDuration length) {
    final repository = _repository;
    final ref = channel;
    if (repository == null ||
        ref == null ||
        length == channelLength ||
        !ChannelSort.longest.fits(channelTab)) {
      return;
    }
    _update(() {
      channelLength = length;
      channelVideos?.dispose();
      channelVideos = _channelLoader(repository, ref, channelTab, channelSort);
    });
  }

  /// One channel tab's videos in [sort] order, of [channelLength] only. An
  /// order YouTube does not offer (by length, or Popular on a tab without
  /// sort chips) is made by [ChannelLengths], which reads the tab newest
  /// first and keeps it, so the next time only new uploads are read. An
  /// order that cannot be made here, Last video added on a playlists tab
  /// without the menu, leaves the tab in YouTube's own order.
  VideoListLoader _channelLoader(
      VideoRepository repository, ChannelRef ref, ChannelTab tab, ChannelSort sort) {
    channelLengths = null;
    void onTabs(Set<ChannelTab> tabs) => _foundChannelTabs(ref, tabs);
    var open = () => repository.channelTab(ref, tab, sort: sort, onTabs: onTabs);
    if (sort != ChannelSort.latest && !sort.canBeMadeHere) {
      final offered = open;
      open = () => offered()
          .onFailure<MissingChannelSort>(() => repository.channelTab(ref, tab, onTabs: onTabs));
    } else if (sort != ChannelSort.latest && sort.fits(tab)) {
      final root = cacheRoot;
      final lengths = channelLengths = ChannelLengths(
        newest: () => repository.channelTab(ref, tab, onTabs: onTabs),
        channel: ref,
        tab: tab,
        sort: sort,
        folder: root == null
            ? null
            : '${root.path}${Platform.pathSeparator}${CacheManager.channelsFolder}',
      );
      lengths.read.addListener(_passOn('channel'));
      if (sort.madeHere) {
        open = lengths.listing;
      } else {
        final offered = open;
        open = () => offered().onFailure<MissingChannelSort>(lengths.listing);
      }
    }
    final length = channelLength;
    final strict = length != SearchDuration.any;
    return VideoListLoader(open,
        where: strict ? (item) => length.admits(item.duration) : null, fill: strict ? 20 : 1)
      ..addListener(_passOn('channel'))
      ..loadMore();
  }

  /// Opens a YouTube playlist's page.
  void openYoutubePlaylist(PlaylistResult playlist) {
    final repository = _repository;
    if (repository == null) return;
    _remember();
    youtubePlaylistVideos?.dispose();
    youtubePlaylist = playlist;
    final feed = accountFeed;
    final signedIn = feed != null && feed.available && _isAccountPlaylist(playlist);
    youtubePlaylistVideos = VideoListLoader(
        () => repository.playlist(playlist.id,
            signedIn: signedIn ? () => feed.lines('VL${playlist.id}', pages: 50) : null),
        pageSize: 50,
        trickle: true,
        name: 'YouTube playlist ${playlist.id}')
      ..addListener(_passOn('youtube playlist'))
      ..loadMore();
    _go(PageMode.youtubePlaylist);
  }

  /// Searches the open channel; an empty [query] lists the tab again.
  void searchChannel(String query, {ChannelTab? within}) {
    final repository = _repository;
    final ref = channel;
    if (repository == null || ref == null) return;
    final text = query.trim();
    _update(() {
      channelVideos?.dispose();
      channelVideos = null;
      channelPosts?.dispose();
      channelPosts = null;
      channelQuery = text.isEmpty ? null : text;
      channelSearchTab = text.isEmpty ? null : within;
      if (text.isEmpty) {
        // Back to the tab that was open.
        if (channelTab == ChannelTab.posts) {
          channelPosts = PostsLoader(_posts, ref)..addListener(_passOn('channel'));
          unawaited(channelPosts!.loadMore());
        } else {
          channelVideos = _channelLoader(repository, ref, channelTab, channelSort);
        }
        return;
      }
      final words = text.toLowerCase().split(RegExp(r'\s+'));
      bool matches(String title) {
        final lower = title.toLowerCase();
        return words.every(lower.contains);
      }

      if (within == ChannelTab.posts) {
        channelPosts = PostsLoader(_posts, ref, matches: matches)..addListener(_passOn('channel'));
        unawaited(channelPosts!.loadMore());
      } else {
        channelVideos = (within == null
            ? VideoListLoader(() => repository.channelSearch(ref, text))
            : VideoListLoader(() => repository.channelTab(ref, within), matches: matches))
          ..addListener(_passOn('channel'))
          ..loadMore();
      }
    });
  }

  void openPlaylist(String id) {
    _remember();
    openPlaylistId = id;
    _go(PageMode.playlist);
  }

  void retrySearch() {
    final last = _query;
    if (last != null) unawaited(search(last));
  }

  /// Searches again with another order, upload date or length.
  void setSearchOptions({SearchSort? sort, SearchUploadDate? date, SearchDuration? duration}) {
    searchSort = sort ?? searchSort;
    searchDate = date ?? searchDate;
    searchDuration = duration ?? searchDuration;
    retrySearch();
  }

  /// Gathers recommendations again when they are old, or when [force]d;
  /// with [keep], the videos shown stay and new ones follow them.
  /// With [ahead], new videos come first and those seen before follow.
  /// Unforced, it never takes away videos the user was looking at: a feed
  /// kept from a run the system ended in the background (as phones do) is
  /// shown again as it was, and an old one gathered in this run keeps its
  /// videos with the new ones after them.
  Future<void> refreshHomeFeed({bool force = false, bool keep = false, bool ahead = false}) async {
    final feed = homeFeed;
    final repository = _repository;
    final library = this.library;
    if (feed == null ||
        repository == null ||
        !preferences.homeShowRecommended ||
        preferences.focusHideHome ||
        feed.loading) {
      return;
    }
    if (!force && !feed.stale && feed.items.isNotEmpty) return;
    // The last launch's feed shows while a new one is gathered.
    await feed.restore(filter: visible);
    if (!force && feed.items.isNotEmpty) {
      // Phones end apps in the background without telling: left less than
      // [HomeFeed.staleAfter] ago, the same feed goes on, gathered further
      // only once its end is reached. A desktop launch is a new start.
      final endedInBackground = Platform.isIOS || Platform.isAndroid;
      if (!preferences.homeAutoRefresh || (endedInBackground && !feed.stale)) return;
      if (feed.gathered) keep = true;
    }
    if (library != null && library.channels.isNotEmpty && library.feed.isEmpty) {
      await library.refreshFeed().timeout(const Duration(seconds: 20), onTimeout: () {});
    }
    feed.mix = preferences.feedMix;
    await feed.refresh(await _homeSources(repository), filter: visible, keep: keep, ahead: ahead);
  }

  /// Whether the page shown has something [refreshPage] loads again.
  bool get canRefreshPage {
    if (onWatchPage || !ready) return false;
    return switch (mode) {
      PageMode.home =>
        homeFeed != null && preferences.homeShowRecommended && !preferences.focusHideHome,
      PageMode.explore => true,
      PageMode.subscriptions => library != null,
      PageMode.channel => channel != null && channelQuery == null,
      _ => false,
    };
  }

  /// Loads the page shown again, for 下拉刷新, a second press of its
  /// navigation button and F5. Done once the first videos are in, not
  /// when every source has answered.
  Future<void> refreshPage() async {
    if (!canRefreshPage) return;
    bool listed(VideoListLoader? list) =>
        list != null &&
        !list.loading &&
        (list.items.isNotEmpty || list.error != null || !list.hasMore);
    switch (mode) {
      case PageMode.home:
        final feed = homeFeed!;
        final before = feed.loadedAt;
        await Future.any(
            [refreshHomeFeed(force: true, ahead: true), _until(() => feed.loadedAt != before)]);
      case PageMode.explore when _query != null:
        retrySearch();
        await _until(() => listed(searchResults));
      case PageMode.explore:
        refreshExplore();
        await _until(() => listed(explore));
      case PageMode.subscriptions:
        await library?.refreshFeed(force: true);
      case PageMode.channel:
        _reloadChannel();
        await _until(() => channelPosts != null ? !channelPosts!.loading : listed(channelVideos));
      default:
    }
  }

  /// The open channel tab read again, in the same order.
  void _reloadChannel() {
    final repository = _repository;
    final ref = channel;
    if (repository == null || ref == null) return;
    if (channelTab == ChannelTab.posts) return setChannelTab(channelTab);
    final sort = channelSort;
    final tab = channelTab;
    _update(() {
      channelVideos?.dispose();
      channelVideos = _channelLoader(repository, ref, tab, sort);
    });
  }

  /// Completes once [done] holds, checked whenever the controller changes,
  /// or after [limit].
  Future<void> _until(bool Function() done, {Duration limit = const Duration(seconds: 20)}) {
    if (done()) return Future.value();
    final finished = Completer<void>();
    void check() {
      if (!finished.isCompleted && done()) finished.complete();
    }

    addListener(check);
    return finished.future
        .timeout(limit, onTimeout: () {})
        .whenComplete(() => removeListener(check));
  }

  /// The next page of 为你推荐, as the home page scrolls to its end.
  Future<void> loadMoreHomeFeed() async {
    final feed = homeFeed;
    if (feed == null) return;
    // Kept from the last launch without refreshing: gather now, after it.
    if (!feed.gathered) return refreshHomeFeed(force: true, keep: true);
    await feed.loadMore();
  }

  /// Tells 为你推荐 about the video just left: watched a while, it steers
  /// what comes next; left within seconds, it counts against its channel.
  void _finishWatching() {
    final item = _watching;
    _watching = null;
    if (item != null) _reportWatchedToYoutube(item);
    final feed = homeFeed;
    final repository = _repository;
    final player = this.player;
    if (item == null ||
        feed == null ||
        repository == null ||
        player == null ||
        !preferences.homeShowRecommended ||
        incognito) {
      return;
    }
    final position = player.state.position;
    final duration = player.state.duration;
    final fraction =
        duration > Duration.zero ? position.inMilliseconds / duration.inMilliseconds : 0.0;
    final skipped = position < const Duration(seconds: 15) && fraction < 0.1;
    if (!skipped && position < const Duration(seconds: 30) && fraction < 0.3) return;
    unawaited(() async {
      await feed.learn(item, await _homeSources(repository), skipped: skipped);
    }());
  }

  /// 观看记录同步到 YouTube: adds the video just left to the account's
  /// history, as the website does: from the start for the first three
  /// minutes, else where it was left; nearly finished marks it watched.
  void _reportWatchedToYoutube(VideoItem item) {
    final sign = webSignIn;
    final player = this.player;
    if (sign == null ||
        !sign.signedIn ||
        player == null ||
        !preferences.syncHistoryToYoutube ||
        !preferences.recordHistory ||
        incognito) {
      return;
    }
    final to = player.state.position.inMilliseconds / 1000;
    if (to < 5) return;
    final length = player.state.duration.inMilliseconds / 1000;
    unawaited(() async {
      final why =
          await sign.reportWatched(item.id, from: to < 180 ? 0 : to, to: to, length: length);
      if (why != null) logWarn('Could not add ${item.id} to the YouTube history: $why');
    }());
  }

  Future<HomeFeedSources> _homeSources(VideoRepository repository) async {
    final library = this.library;
    final youtubeOnly = preferences.feedSource == FeedSource.youtube;
    final weekly = searchParams(
        type: SearchFilter.videos, sort: SearchSort.views, date: SearchUploadDate.week);
    return HomeFeedSources(
      history: history,
      progressOf: library?.progressOf,
      favorites: [...?library?.favorites, ...?account?.likedVideos.take(50)],
      followed: library?.channels ?? const [],
      subscriptions: library?.feed ?? const [],
      searches: preferences.recordHistory ? await searchHistory?.items() ?? const [] : const [],
      youtubeHome: (accountFeed?.available ?? false) && preferences.feedSource != FeedSource.local
          ? () => accountFeed!.videos(YoutubeAccountFeed.home,
              limit: youtubeOnly ? HomeFeed.youtubeOnlyLimit : 40, pages: youtubeOnly ? 8 : 3)
          : null,
      source: preferences.feedSource,
      related: relatedVideos.forVideo,
      channelUploads: library?.uploadsOf ?? (_) async => const [],
      search: (query) async {
        final now = DateTime.now();
        _homeSearches
            .removeWhere((_, kept) => now.difference(kept.$1) >= AppController._homeSearchLife);
        if (_homeSearches[query] case (_, final items)) return items;
        final listing = repository.search(query, sp: weekly);
        try {
          final items = (await listing.next(10).toList()).whereType<VideoItem>().toList();
          if (_homeSearches.length >= AppController._homeSearchesKept) {
            _homeSearches.remove(_homeSearches.keys.first);
          }
          _homeSearches[query] = (now, items);
          return items;
        } finally {
          listing.close();
        }
      },
    );
  }

  /// Follows or unfollows [channel] here, and on YouTube when signed in
  /// and [AppPreferences.syncFollowToYoutube]. Returns whether it is
  /// followed now.
  bool toggleFollow(ChannelRef channel) {
    final library = this.library;
    if (library == null) return false;
    final following = library.toggleFollow(channel);
    final account = this.account;
    if (account != null && account.canAct && preferences.syncFollowToYoutube) {
      unawaited(account.setSubscribed(channel, following));
    }
    return following;
  }

  /// 换一批, the one button for new recommendations: a new page at once
  /// from the videos already gathered, and the sources asked again behind
  /// it only when few are left or they were gathered over
  /// [HomeFeed.staleAfter] ago, so a press costs no requests most times.
  void shuffleHomeFeed() {
    final feed = homeFeed;
    if (feed == null || feed.loading) return;
    // Kept from the last launch: nothing gathered to pick from yet.
    if (!feed.gathered) return unawaited(refreshHomeFeed(force: true));
    feed
      ..mix = preferences.feedMix
      ..shuffle(filter: visible);
    if (!feed.gathering && (feed.stale || feed.runningLow)) {
      unawaited(refreshHomeFeed(force: true, keep: true));
    }
  }

  /// 不感兴趣: hides [item] and shows less from its channel.
  Future<void> dismissRecommendation(VideoItem item) async {
    await homeFeed?.dismiss(item);
    _notice(tr("You'll see fewer recommendations like this"));
  }

  Future<void> clearNotInterested() async {
    await homeFeed?.notInterested.clear();
    _notice(tr('Cleared "Not interested" history'));
  }

  /// Shows the current search's results of another kind.
  void setSearchFilter(SearchFilter filter) {
    final last = _query;
    if (last != null && filter != searchFilter) unawaited(search(last, filter: filter));
  }

  Future<void> clearSearchHistory() async {
    await searchHistory?.clear();
    _notice(tr('Search history cleared.'));
  }

  /// Forgets the videos with these [ids] from the watch history.
  Future<void> removeFromHistory(Set<String> ids) async {
    await _history?.remove(ids);
    _update(() {});
  }

  Future<void> clearHistory() async {
    await _history?.clear();
    _update(() {});
    _notice(tr('Watch history cleared.'));
  }
}
