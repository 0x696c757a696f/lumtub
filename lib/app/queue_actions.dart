part of 'app_controller.dart';

/// The play queue, the previous and next video, and playlist order.
extension QueueActions on AppController {
  /// Plays the next video in the queue, if there is one.
  Future<void> playNext({bool keepMini = false}) async {
    if (await playQueued(null, keepMini)) return;
    final next = upNext;
    final suggestions = relatedItems;
    if (next.isNotEmpty) {
      await play(next.first, keepMini: keepMini);
    } else if (suggestions.isNotEmpty) {
      await play(suggestions.first, from: suggestions, keepMini: keepMini);
    }
  }

  @visibleForTesting
  Future<void> playAfterEndForTest() => _playAfterEnd();

  /// 下一个播放: [item] goes to the front of [playQueue].
  void queueNext(VideoItem item) {
    _update(() {
      playQueue.addNext(item);
      _leaveUpNext({item.id});
    });
    _notice(tr('Will play after the current video'));
  }

  /// 加入播放队列: [item] goes to the end of [playQueue].
  void queueLast(VideoItem item) {
    final added = playQueue.addLast(item);
    _update(() => _leaveUpNext({item.id}));
    _notice(added ? tr('Added to the play queue') : tr('The play queue already has this video'));
  }

  void removeQueued(String id) => _update(() => playQueue.remove(id));

  void clearQueue() => _update(playQueue.clear);

  /// Takes [id] off [upNext]: the list the current video came from goes
  /// on without it.
  void removeFromUpNext(String id) => _update(() => _leaveUpNext({id}));

  /// Takes the videos of [channel] off [upNext], once it is blocked or
  /// not to be recommended; the video playing stays.
  void dropChannelFromUpNext(ChannelRef channel) {
    bool of(VideoItem item) => item.channelId != null
        ? item.channelId == channel.id
        : channel.name.isNotEmpty && item.channel == channel.name;
    final ids = {
      for (final item in queue)
        if (of(item)) item.id
    };
    if (ids.isNotEmpty) _update(() => _leaveUpNext(ids));
  }

  /// [queue] without [ids], but for the video playing, so the list it came
  /// from goes on without them. A queue left as it was is kept, so what is
  /// worked out from it is not made again.
  void _leaveUpNext(Set<String> ids) {
    final current = playing?.id;
    final kept = [
      for (final item in queue)
        if (!ids.contains(item.id) || item.id == current) item
    ];
    if (kept.length != queue.length) queue = List.unmodifiable(kept);
  }

  void moveQueued(int from, int to) => _update(() => playQueue.move(from, to));

  /// Plays [item], or the first of [playQueue], and takes it off the queue.
  /// The list the current video came from carries on after the queued ones.
  /// False when there was nothing to play.
  Future<bool> playQueued([VideoItem? item, bool keepMini = false]) async {
    final next = item ?? playQueue.items.firstOrNull;
    if (next == null) return false;
    _update(() => playQueue.remove(next.id));
    final at = playing == null ? -1 : _queueIndexOf(playing!.id);
    final rest = [
      for (final other in queue)
        if (other.id != next.id) other
    ];
    final from = at < 0 ? null : [...rest.take(at + 1), next, ...rest.skip(at + 1)];
    await play(next, from: from, keepMini: keepMini);
    return true;
  }

  /// The video before the current one in the queue, if it was opened from one.
  VideoItem? get previousInQueue {
    final current = playing;
    if (current == null) return null;
    final index = _queueIndexOf(current.id);
    return index > 0 ? queue[index - 1] : null;
  }

  /// Plays the video that was playing before this one, or else the one
  /// before it in the list it was opened from.
  Future<void> playPrevious() async {
    if (_played.isEmpty) {
      if (previousInQueue case final previous?) await play(previous);
      return;
    }
    final item = _played.removeLast();
    await play(item);
    // play() noted the video left behind; going back is not a new step.
    if (_played.isNotEmpty && _played.last.id == item.id) _played.removeLast();
  }

  /// Related videos that pass the content filters.
  List<VideoItem> get relatedItems => visible(related?.items ?? const []);

  /// Whether playlist [id] is shown and played last to first.
  bool isReversed(String id) => preferences.reversedPlaylists.contains(id);

  /// Shows and plays playlist [id] last to first, or in its own order; the
  /// playlist playing now follows at once.
  Future<void> setReversed(String id, bool reversed) async {
    final ids = [
      for (final other in preferences.reversedPlaylists)
        if (other != id) other,
      if (reversed) id
    ];
    final list = playingList;
    if (list != null && list.id == id && list.reversed != reversed) {
      _update(() {
        playingList = list.withReversed(reversed);
        queue = List.unmodifiable(playingList!.ordered);
      });
    }
    await savePreferences(preferences.copyWith(reversedPlaylists: ids));
  }

  /// Plays playlist [id] from [start], or from its first video in the
  /// order chosen for it.
  Future<void> playList(String id, String title, List<VideoItem> items, {VideoItem? start}) {
    final list = PlayingList(
        id: id, title: title, items: List.unmodifiable(items), reversed: isReversed(id));
    return play(start ?? list.ordered.first, list: list);
  }

  /// Reads the rest of the open YouTube playlist, so it can be shown last
  /// to first.
  void loadWholeYoutubePlaylist() {
    final loader = youtubePlaylistVideos;
    if (loader == null || _loadingWhole == loader) return;
    _loadingWhole = loader;
    void more() {
      if (!identical(loader, youtubePlaylistVideos) ||
          !loader.hasMore ||
          loader.error != null ||
          loader.items.length >= 5000) {
        loader.removeListener(more);
        if (identical(_loadingWhole, loader)) _loadingWhole = null;
        return;
      }
      if (!loader.loading) scheduleMicrotask(loader.loadMore);
    }

    loader.addListener(more);
    more();
  }

  /// Videos after the current one in the queue, or the whole queue when the
  /// current video was opened from elsewhere.
  /// Read on every build of the controls and the watch page: made once
  /// for each queue and video playing.
  List<VideoItem> get upNext {
    final current = playing;
    if (current == null) return const [];
    if (!identical(_upNextOf, queue) || _upNextFor != current.id) {
      final index = _queueIndexOf(current.id);
      _upNextOf = queue;
      _upNextFor = current.id;
      _upNext = index < 0 ? queue : List.unmodifiable(queue.sublist(index + 1));
    }
    return _upNext;
  }

  /// Whether [id] is in [upNext].
  bool upNextHas(String id) {
    final current = playing;
    if (current == null) return false;
    if (_queueIndexOf(id) < 0) return false;
    final at = _queueIndexOf(current.id);
    // A video listed twice counts by its last place.
    return at < 0 || _queueLast[id]! > at;
  }

  /// Where [id] first is in [queue], or -1; the index is made once for each
  /// queue, as a list can hold thousands of videos.
  int _queueIndexOf(String id) {
    if (!identical(_indexedQueue, queue)) {
      _indexedQueue = queue;
      final index = <String, int>{}, last = <String, int>{};
      for (final (i, item) in queue.indexed) {
        index.putIfAbsent(item.id, () => i);
        last[item.id] = i;
      }
      _queueIndex = index;
      _queueLast = last;
    }
    return _queueIndex[id] ?? -1;
  }
}
