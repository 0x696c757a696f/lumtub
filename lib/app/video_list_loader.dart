import 'dart:async';
import 'dart:math';

import 'package:flutter/foundation.dart';

import '../app_log.dart';
import '../friendly_error.dart';
import '../models.dart';
import '../video_repository.dart';

/// Pages through a listing such as search results or a channel's uploads,
/// keeping the items, loading state and last error for the page that shows
/// them. One [Listing] serves every page, so each page continues where the
/// last one stopped.
class VideoListLoader extends ChangeNotifier {
  VideoListLoader(this._open,
      {this.pageSize = 20,
      this.limit,
      this.where,
      this.matches,
      this.rank,
      this.rankAll,
      this.fill = 1,
      this.readAhead = true,
      this.gather = 1.5,
      this.pages = 25,
      this.name,
      this.dropped,
      this.trickle = false,
      this.budget,
      this.emptyBudget});

  final Listing Function() _open;
  final int pageSize;

  /// Stop after this many videos, if set.
  final int? limit;

  /// Leaves out videos that fail this test, such as the one playing.
  final bool Function(VideoItem item)? where;

  /// Keeps only entries whose title passes, such as a search inside one
  /// channel tab. Pages that add nothing are skipped over, up to a limit.
  final bool Function(String title)? matches;

  /// Orders the videos, highest first. Candidates are gathered a little
  /// ahead of what shows, and each page shows the best of all gathered so
  /// far: one not shown yet still competes with those found later, instead
  /// of each page being ordered on its own.
  final double Function(VideoItem item)? rank;

  /// [rank] for a batch at once, where each video's rank comes from the
  /// native core: one call for the videos a round found, not one each.
  final List<double> Function(List<VideoItem> items)? rankAll;

  bool get _ranked => rank != null || rankAll != null;

  List<(VideoItem, double)> _rankedOf(List<VideoItem> found) {
    final all = rankAll;
    if (all != null) {
      final ranks = all(found);
      return [for (final (i, item) in found.indexed) (item, i < ranks.length ? ranks[i] : -1)];
    }
    final one = rank!;
    return [for (final item in found) (item, one(item))];
  }

  /// With [where] or [matches], pages are read until this many entries
  /// show, so a strict filter still leaves something to scroll.
  final int fill;

  /// Whether ranked candidates are gathered a few pages ahead. Off where
  /// each entry costs a lookup, such as the explore language filter: what
  /// was found then shows as it is found.
  final bool readAhead;

  /// With [readAhead], candidates are gathered until this many pages'
  /// worth wait (reading at most twice that many pages more), so the best
  /// shows first from a wider choice.
  final double gather;

  /// At most this many pages are read for one [loadMore] while the filters
  /// leave nothing to show; the next [loadMore] reads on from there.
  final int pages;

  /// What the list is, for the log; a list that comes back empty is logged
  /// with how many entries were read and, from [dropped], why they were
  /// left out.
  final String? name;
  final Map<String, int>? dropped;

  /// Shows the videos read so far while a page is still being read, at
  /// most a few times a second, for a source slow enough that waiting for
  /// a whole page looks like nothing came (yt-dlp on a phone, which reads
  /// a playlist page by page). Only without [rank].
  final bool trickle;

  /// How long one [loadMore] may look once it has found something; with
  /// nothing found it may go on until [emptyBudget]. Then the round stops
  /// with what it has and the list reads on only when asked
  /// ([keepLooking]), so filters that leave next to nothing do not keep
  /// the network and the page busy for minutes (Italian 专业深度 4K looked
  /// for minutes with nothing shown, 2026-11-29).
  final Duration? budget;
  final Duration? emptyBudget;

  /// The last [loadMore] ran out of [budget] before the listing ended:
  /// scrolling reads no further, [keepLooking] does.
  bool stopped = false;

  List<VideoItem> items = const [];

  /// Set while the list is put away: it reads no further pages by itself.
  bool paused = false;

  /// Channels the listing found; only searches list them.
  List<ChannelResult> channels = const [];

  /// Playlists the listing found.
  List<PlaylistResult> playlists = const [];
  bool loading = false;
  bool hasMore = true;
  String? error;

  Listing? _listing;
  StreamSubscription<Object>? _subscription;
  final _seen = <String>{};

  /// Ranked candidates not shown yet.
  final _pool = <(VideoItem, double)>[];

  /// The rank of each video shown, so the ones a [loadMore] is still adding
  /// can be ordered again as better ones arrive.
  final _scores = <String, double>{};

  /// Where the videos the current [loadMore] adds begin.
  int _roundStart = 0;
  bool _disposed = false;
  Timer? _budgetTimer;
  bool _overBudget = false;

  /// Videos the current [loadMore] found, shown yet or not.
  int _roundFound = 0;

  /// How often finds show while a page is still being read, where each
  /// entry costs a lookup ([readAhead] off) or with [trickle].
  static Duration showEvery = const Duration(milliseconds: 300);

  /// Entries read from the listing so far, shown or not.
  int _read = 0;
  int get read => _read;
  int _emptyRetries = 0;

  /// Waits before reading an empty list again.
  static List<Duration> emptyRetryDelays = const [Duration(seconds: 3), Duration(seconds: 10)];

  /// Waits before each automatic retry after a failure, longer each time;
  /// once they are used up only the 重试 button tries again.
  static List<Duration> retryDelays = const [
    Duration(seconds: 5),
    Duration(seconds: 15),
    Duration(seconds: 45),
    Duration(minutes: 2)
  ];

  /// Loaders waiting to retry. When any loader gets an answer the network
  /// is back, so these retry at once instead of waiting their turn.
  static final _failing = <VideoListLoader>{};
  int _retries = 0;
  Timer? _retryTimer;

  /// Errors a retry would only make worse, or cannot fix.
  static final _noRetry = RegExp(
      r'429|Too Many Requests|Sign in to confirm|not a bot|Private video|unavailable',
      caseSensitive: false);

  /// The error as it came, which [error] shows in plainer words.
  String? _cause;

  void _scheduleRetry() {
    final message = error == null ? null : _cause ?? error;
    if (_disposed ||
        message == null ||
        _noRetry.hasMatch(message) ||
        _retries >= retryDelays.length) {
      return;
    }
    _failing.add(this);
    _retryTimer?.cancel();
    _retryTimer = Timer(retryDelays[_retries++], _retryNow);
  }

  void _retryNow() {
    _retryTimer?.cancel();
    _retryTimer = null;
    _failing.remove(this);
    if (!_disposed && error != null) loadMore(retry: true);
  }

  void _succeeded() {
    _retries = 0;
    if (_failing.isEmpty) return;
    for (final other in _failing.toList()) {
      if (other != this) other._retryNow();
    }
  }

  /// Fetches the next page. After a failure only [retry] fetches again, so
  /// scrolling does not hammer a failing source; a retry starts the listing
  /// over and skips what is already shown. Failures are retried a few
  /// times on their own, sooner when another list loads again.
  void loadMore({bool retry = false}) {
    if (loading || !hasMore || (error != null && !retry) || (stopped && !retry)) return;
    if (_ranked && _pool.isNotEmpty && error == null && (_listing == null || _listing!.done)) {
      _roundStart = items.length;
      _showFromPool();
      hasMore = _pool.isNotEmpty;
      _notify();
      return;
    }
    _retryTimer?.cancel();
    _retryTimer = null;
    _failing.remove(this);
    // A listing that ended with an error starts over and has to get past
    // everything already shown.
    var count = pageSize;
    if (_listing == null || _listing!.done) {
      if (_listing != null) count += _seen.length;
      _listing?.close();
      _listing = _open();
    }
    loading = true;
    stopped = false;
    error = null;
    _cause = null;
    _roundStart = items.length;
    _armBudget();
    _notify();
    _page(_listing!, count, 0, 0);
  }

  /// Reads on after a [loadMore] that ran out of [budget].
  void keepLooking() {
    if (!stopped) return;
    stopped = false;
    loadMore();
  }

  void _armBudget() {
    _budgetTimer?.cancel();
    _budgetTimer = null;
    _overBudget = false;
    _roundFound = 0;
    final limit = budget;
    if (limit == null) return;
    void stop() {
      _budgetTimer = null;
      if (_disposed || !loading) return;
      _overBudget = true;
      // The page being read ends at once with what it found.
      _listing?.interrupt();
    }

    _budgetTimer = Timer(limit, () {
      final longer = emptyBudget;
      if (_roundFound > 0 || longer == null || longer <= limit) return stop();
      _budgetTimer = Timer(longer - limit, stop);
    });
  }

  void _page(Listing listing, int count, int skipped, int shownBefore) {
    var fresh = 0;
    var shown = shownBefore;
    // A search page can contain dozens of entries.  Publishing each one used
    // to copy the whole accumulated list and rebuild the result sliver once
    // per entry.  Keep one page local and publish it together instead.
    final pendingVideos = <VideoItem>[];
    final pendingChannels = <ChannelResult>[];
    final pendingPlaylists = <PlaylistResult>[];
    final sinceShown = Stopwatch()..start();
    // Where each entry costs a lookup, finds show as they come rather than
    // once a page of them is together: a strict filter may take a minute
    // to fill a page, and the page sat on placeholders meanwhile.
    final streams = !readAhead || (trickle && !_ranked);
    Timer? flush;
    void publish() {
      flush = null;
      if (_disposed || pendingVideos.isEmpty) return;
      if (!_ranked) {
        items = [...items, ...pendingVideos];
      } else {
        _pool.addAll(_rankedOf(pendingVideos));
        _showFromPool();
      }
      pendingVideos.clear();
      _notify();
    }

    _subscription = listing.next(count).listen(
      (entry) {
        fresh++;
        _read++;
        final match = matches;
        // Channels and playlists show, but only videos count towards [fill]:
        // a page of channels alone is still a page without videos.
        if (entry is ChannelResult) {
          if (match != null || !_seen.add(entry.ref.id)) return;
          pendingChannels.add(entry);
        } else if (entry is PlaylistResult) {
          if ((match != null && !match(entry.title)) || !_seen.add(entry.id)) return;
          pendingPlaylists.add(entry);
        } else if (entry is VideoItem) {
          if (where?.call(entry) == false ||
              (match != null && !match(entry.title)) ||
              !_seen.add(entry.id)) {
            return;
          }
          if (limit != null && items.length + pendingVideos.length >= limit!) return;
          pendingVideos.add(entry);
          shown++;
          _roundFound++;
          if (streams) {
            if (sinceShown.elapsed >= showEvery) {
              sinceShown.reset();
              flush?.cancel();
              publish();
            } else {
              flush ??= Timer(showEvery - sinceShown.elapsed, () {
                sinceShown.reset();
                publish();
              });
            }
          }
        }
      },
      onError: (Object e) {
        _cause = '$e';
        error = friendlyError(e);
      },
      onDone: () {
        flush?.cancel();
        final ranked = _ranked;
        final overBudget = _overBudget;
        if (pendingVideos.isNotEmpty) {
          if (!ranked) {
            items = [...items, ...pendingVideos];
          } else {
            _pool.addAll(_rankedOf(pendingVideos));
          }
        }
        if (pendingChannels.isNotEmpty) channels = [...channels, ...pendingChannels];
        if (pendingPlaylists.isNotEmpty) playlists = [...playlists, ...pendingPlaylists];
        final full = limit != null && items.length >= limit!;
        // Stopped for the time it took, the listing still has more.
        final more = !full && !listing.done && (fresh > 0 || overBudget);
        // A filtered page with nothing to show would leave nothing to
        // scroll, so the next one is read straight away.
        // Ranked, a few pages more are read ahead, so the best of more
        // candidates shows first.
        // Where finds show as they come, the pool is drained as it fills:
        // what this round found counts, as unranked, or every round read
        // all its [pages] (500 videos looked up for one scroll).
        final wanting = !ranked || !readAhead
            ? (matches != null || where != null) && shown < fill
            : (_pool.length < fill && (matches != null || where != null)) ||
                (readAhead &&
                    _pool.length < (pageSize * gather).ceil() &&
                    skipped < (gather * 2).ceil());
        if (error == null &&
            more &&
            wanting &&
            !overBudget &&
            skipped < pages - 1 &&
            !_disposed &&
            !paused) {
          // What was found so far shows while the next page is read.
          if (pendingVideos.isNotEmpty && (!ranked || !readAhead)) {
            if (ranked) _showFromPool();
            _notify();
          }
          _page(listing, pageSize, skipped + 1, shown);
          return;
        }
        if (ranked) _showFromPool();
        // Nothing to show and the source failed part way: that failure is
        // what the page reports, not an empty list.
        final late = listing.lateError;
        if (items.isEmpty && _pool.isEmpty && error == null && late != null) {
          _cause = '$late';
          error = friendlyError(late);
        }
        if (items.isEmpty && error == null && !more && !_disposed) {
          final why = dropped == null || dropped!.isEmpty
              ? ''
              : ', dropped ${[
                  for (final e in dropped!.entries) '${e.value} (${e.key})'
                ].join(', ')}';
          if (name != null) logInfo('$name has no videos to show: read $_read entries$why');
          // Nothing came back at all, as happens for a while after the
          // first launch: tried again a little later before the list is
          // called empty.
          if (_read == 0 && _emptyRetries < emptyRetryDelays.length) {
            _retryTimer = Timer(emptyRetryDelays[_emptyRetries++], () {
              _retryTimer = null;
              if (_disposed) return;
              _listing?.close();
              _listing = _open();
              _page(_listing!, pageSize, 0, 0);
            });
            return;
          }
        }
        loading = false;
        _budgetTimer?.cancel();
        _budgetTimer = null;
        _overBudget = false;
        stopped = overBudget && more && error == null;
        if (stopped && name != null) {
          logInfo(
              '$name stopped looking after its time with $_roundFound found, read $_read entries');
        }
        hasMore = !full && (error != null || more || _pool.isNotEmpty);
        if (error == null) {
          if (fresh > 0) _succeeded();
        } else {
          _scheduleRetry();
        }
        _notify();
      },
    );
  }

  /// Shows the best page of the candidates gathered. Without [readAhead]
  /// finds show while a [loadMore] is still reading, so the videos it has
  /// added so far are ordered again with each new find: a better one found
  /// later moves up among them instead of landing below worse ones.
  void _showFromPool() {
    if (_pool.isEmpty) return;
    final reorder = !readAhead && _roundStart < items.length;
    if (reorder) {
      _pool.addAll([
        for (final item in items.sublist(_roundStart))
          (item, _scores[item.id] ?? double.negativeInfinity)
      ]);
      items = items.sublist(0, _roundStart);
    }
    _pool.sort((a, b) => b.$2.compareTo(a.$2));
    final page = reorder ? max(pageSize, _pool.length) : pageSize;
    final room = limit == null ? page : max(0, min(page, limit! - items.length));
    final shown = _pool.take(room).toList();
    _pool.removeRange(0, shown.length);
    if (limit != null && items.length + shown.length >= limit!) _pool.clear();
    for (final (item, score) in shown) {
      _scores[item.id] = score;
    }
    items = [...items, for (final (item, _) in shown) item];
  }

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    _retryTimer?.cancel();
    _budgetTimer?.cancel();
    _failing.remove(this);
    unawaited(_subscription?.cancel().catchError((Object _) {}));
    _listing?.close();
    super.dispose();
  }
}
