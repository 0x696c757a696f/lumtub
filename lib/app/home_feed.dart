import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';

import '../app_log.dart';
import '../feed_quality.dart';
import '../feed_reason.dart';
import '../friendly_error.dart';
import '../l10n/l10n.dart';
import '../library_store.dart' show WatchProgress;
import '../models.dart';
import '../recommendations.dart';

/// What [HomeFeed._refresh] calls to read one source into a lane.
typedef _Gather = Future<void> Function(FeedLane lane, Future<List<VideoItem>> Function() load,
    RecommendSource source, double weight, int limit, String Function(VideoItem item) reason);

/// Where [HomeFeed] gathers videos from; each may fail on its own.
class HomeFeedSources {
  const HomeFeedSources({
    required this.history,
    required this.related,
    required this.channelUploads,
    required this.search,
    this.progressOf,
    this.favorites = const [],
    this.followed = const [],
    this.subscriptions = const [],
    this.searches = const [],
    this.youtubeHome,
    this.source = FeedSource.mixed,
  });

  final List<VideoItem> history;
  final WatchProgress? Function(String id)? progressOf;
  final List<VideoItem> favorites;
  final List<ChannelRef> followed;

  /// The followed channels' newest videos, already loaded.
  final List<VideoItem> subscriptions;

  /// Words searched for, newest first; they count as interests.
  final List<String> searches;

  /// The signed-in account's own YouTube home feed; null when signed out.
  final Future<List<VideoItem>> Function()? youtubeHome;

  /// Which of the sources the feed is made from. [FeedSource.youtube]
  /// without [youtubeHome] falls back to Lumtub's own picks.
  final FeedSource source;

  /// Whether the feed is YouTube's home feed alone, in YouTube's order.
  bool get youtubeOnly => source == FeedSource.youtube && youtubeHome != null;

  /// YouTube's suggestions next to a video.
  final Future<List<VideoItem>> Function(String videoId) related;

  /// A channel's newest videos.
  final Future<List<VideoItem>> Function(ChannelRef channel) channelUploads;

  /// This week's popular videos about a few words.
  final Future<List<VideoItem>> Function(String query) search;
}

/// The home page's 为你推荐, a B 站-style feed: four lanes (long-term
/// interests, recent interests, exploration, new and popular) gathered from
/// YouTube's suggestions, channels and searches, each ranked by
/// [recommend] and mixed by [mixLanes] in their shares. It scrolls on
/// without end, and a video watched a while ago changes what comes next.
/// All of it is worked out on this computer; nothing about the history
/// leaves it beyond the requests a watch page would make anyway.
class HomeFeed extends ChangeNotifier {
  HomeFeed(this.notInterested, {this.cacheFile});

  final NotInterested notInterested;

  /// Where the last first pages are kept, to show at once on the next launch.
  final File? cacheFile;

  /// How many sources load at once.
  static const maxConcurrentSources = 3;

  /// The first page is shown once this many sources answered, or after
  /// [firstPageWait], instead of after the slowest search.
  static const firstPageSources = 4;
  static const firstPageWait = Duration(seconds: 3);

  /// Videos kept in [cacheFile].
  static const cachedItems = pageSize * 2;

  /// Which kinds of video to show less of; set from the settings.
  FeedMix mix = const FeedMix();

  /// The feed so far, newest page last.
  List<VideoItem> items = const [];

  /// Why each of [items] is suggested, by video id.
  Map<String, String> reasons = const {};

  /// The first video seen before the last refresh with `ahead`, where
  /// 上次看到这里 goes; null when the feed was not refreshed that way.
  String? seenFrom;

  /// Videos seen before such a refresh that stay below the new ones.
  static const seenKept = pageSize * 2;
  bool loading = false;

  /// The first page is shown but slower sources are still answering.
  bool gathering = false;

  /// Gathering more for the end of the feed.
  bool loadingMore = false;
  String? error;
  DateTime? loadedAt;

  static const pageSize = 24;

  /// How many of YouTube's picks a feed of them alone keeps.
  static const youtubeOnlyLimit = 200;

  final _candidates = <FeedLane, List<Candidate>>{};

  /// Ranked videos not shown yet, per lane.
  final _queues = <FeedLane, List<Recommendation>>{};
  final _placed = <FeedLane, int>{};

  /// Every video shown, watched or dismissed: never shown again.
  final _taken = <String>{};

  /// Videos whose suggestions were already asked for.
  final _expanded = <String>{};
  TasteProfile? _longTaste;
  TasteProfile? _recentTaste;
  HomeFeedSources? _sources;
  List<VideoItem> Function(List<VideoItem>)? _filter;
  int _seed = 0;
  int _generation = 0;

  /// Sources being read, across refreshes: searches each start a yt-dlp
  /// process, and a dozen at once peg the CPU. A refresh begun while an
  /// older one still waits for its turn drops the older one's waiting
  /// sources.
  int _running = 0;
  final _waiting = <Completer<void>>[];

  void _wakeNext() {
    if (_waiting.isNotEmpty && _running < maxConcurrentSources) _waiting.removeAt(0).complete();
  }

  /// Runs [work] once fewer than [maxConcurrentSources] sources are being
  /// read, so going on down the feed shares the same limit.
  Future<T> _inTurn<T>(Future<T> Function() work) async {
    while (_running >= maxConcurrentSources) {
      final turn = Completer<void>();
      _waiting.add(turn);
      await turn.future;
    }
    _running++;
    try {
      return await work();
    } finally {
      _running--;
      _wakeNext();
    }
  }

  bool _disposed = false;

  /// Whether the last refresh found every source failing and is trying
  /// once more: right after start-up or a network change (a VPN still
  /// connecting) the first requests can all fail.
  bool _retrying = false;

  /// How long to wait before that second try.
  @visibleForTesting
  static Duration retryAfter = const Duration(seconds: 4);

  /// Whether this launch gathered the feed, rather than only restoring
  /// the last one, which has nothing more to show.
  bool get gathered => _longTaste != null;

  /// How long a feed is shown again as it was: after this, opening the
  /// home page or starting the app gathers again.
  static const staleAfter = Duration(minutes: 30);

  bool get stale => loadedAt == null || DateTime.now().difference(loadedAt!) > staleAfter;

  /// Shows the feed saved by the last launch while a new one is gathered;
  /// [filter] drops what was hidden since.
  Future<void> restore({List<VideoItem> Function(List<VideoItem>)? filter}) async {
    final file = cacheFile;
    if (file == null || items.isNotEmpty) return;
    try {
      final data = jsonDecode(await file.readAsString()) as Map<String, dynamic>;
      final saved = [
        for (final entry in data['items'] as List? ?? const [])
          if (entry is Map<String, dynamic>) VideoItem.fromJson(entry),
      ].where((item) => !notInterested.videos.contains(item.id)).toList();
      if (_disposed || items.isNotEmpty || saved.isEmpty) return;
      items = filter?.call(saved) ?? saved;
      reasons = {
        for (final MapEntry(:key, :value) in (data['reasons'] as Map? ?? const {}).entries)
          '$key': '$value'
      };
      // Counted from when it was last on screen: a feed the system ended
      // the app under a minute ago is the same feed, not an old one.
      if (data['shownAt'] case final String at) {
        loadedAt = DateTime.tryParse(at);
      }
      _notify();
    } catch (_) {
      // No feed saved yet, or an unreadable one: gather as usual.
    }
  }

  /// Keeps the feed shown now for the next launch, as the app goes to the
  /// background, where the system may end it without notice.
  Future<void> keepShown() => _save();

  Future<void> _save() async {
    final file = cacheFile;
    if (file == null || items.isEmpty) return;
    final kept = items.take(cachedItems).toList();
    final shownAt = DateTime.now().toUtc().toIso8601String();
    try {
      await file.parent.create(recursive: true);
      final partial = File('${file.path}.partial');
      await partial.writeAsString(jsonEncode({
        'shownAt': shownAt,
        'items': [for (final item in kept) item.toJson()],
        'reasons': {
          for (final item in kept)
            if (reasons[item.id] != null) item.id: reasons[item.id]
        },
      }));
      await partial.rename(file.path);
    } catch (e) {
      logWarn('Could not save the recommendation cache: $e');
    }
  }

  /// Deletes the feed kept for the next launch.
  Future<void> forgetSaved() async {
    try {
      await cacheFile?.delete();
    } on FileSystemException {
      // None kept.
    }
  }

  /// Gathers everything again; [filter] drops blocked or hidden videos.
  /// With [keep], the videos shown stay and new ones follow them; with
  /// [ahead], a new page comes first and the videos seen before follow it,
  /// below [seenFrom].
  Future<void> refresh(HomeFeedSources sources,
      {List<VideoItem> Function(List<VideoItem>)? filter,
      bool keep = false,
      bool ahead = false}) async {
    final done = _refresh(sources, filter: filter, keep: keep, ahead: ahead);
    final generation = _generation;
    try {
      await done;
    } catch (e) {
      // Not left loading for good: the next refresh would wait on it.
      logWarn('The home feed could not be made: $e');
      if (generation == _generation && !_disposed) {
        loading = false;
        gathering = false;
        _retrying = false;
        error = friendlyError(e);
        _notify();
      }
    }
  }

  Future<void> _refresh(HomeFeedSources sources,
      {List<VideoItem> Function(List<VideoItem>)? filter,
      bool keep = false,
      bool ahead = false}) async {
    final generation = ++_generation;
    _dryUntil = null;
    _sources = sources;
    _filter = filter;
    // A refresh that finds nothing new leaves these on the page.
    final before = items;
    final beforeReasons = reasons;
    _hidden = 0;
    loading = true;
    error = null;
    _notify();
    _learnTastes(sources);
    final long = _longTaste!;
    final followed = {for (final c in sources.followed) c.id};
    final candidates = <FeedLane, List<Candidate>>{for (final lane in FeedLane.values) lane: []};
    final jobs = <Future<void>>[];
    var failures = 0;
    Object? firstFailure;
    var answered = 0;
    final enough = Completer<void>();
    Future<void> gather(
        FeedLane lane,
        Future<List<VideoItem>> Function() load,
        RecommendSource source,
        double weight,
        int limit,
        String Function(VideoItem item) reason) async {
      while (_running >= maxConcurrentSources) {
        final turn = Completer<void>();
        _waiting.add(turn);
        await turn.future;
      }
      // A newer refresh began while this waited: it is not started at all.
      if (generation != _generation || _disposed) {
        answered++;
        if (answered >= firstPageSources && !enough.isCompleted) enough.complete();
        _wakeNext();
        return;
      }
      _running++;
      try {
        final found = await load();
        candidates[lane]!.addAll(found
            .take(limit)
            .map((item) => Candidate(item, source, seedWeight: weight, reason: reason(item))));
      } catch (e) {
        failures++;
        firstFailure ??= e;
        logWarn('Recommendation source failed: $e');
      } finally {
        _running--;
        answered++;
        if (answered >= firstPageSources && !enough.isCompleted) enough.complete();
        _wakeNext();
      }
    }

    // What YouTube itself suggests to the signed-in account.
    if (sources.youtubeHome case final home? when sources.source != FeedSource.local) {
      jobs.add(gather(
          FeedLane.longTerm,
          home,
          RecommendSource.related,
          1,
          sources.youtubeOnly ? youtubeOnlyLimit : 40,
          (_) => FeedReason.of(ReasonKind.youtube, tr('Recommended by YouTube'))));
    }
    if (!sources.youtubeOnly) _gatherOwn(sources, long, followed, candidates, jobs, gather);
    final all = Future.wait(jobs);
    // Show a first page as soon as there is enough for one; the rest of the
    // sources are ranked in as they answer and fill the pages after it.
    final wait = Timer(firstPageWait, () {
      if (!enough.isCompleted) enough.complete();
    });
    await Future.any([all, enough.future]);
    wait.cancel();
    if (generation != _generation || _disposed) return;
    if (candidates.values.every((list) => list.isEmpty)) await all;
    if (generation != _generation || _disposed) return;
    // The same lists keep filling from the sources still running.
    _candidates
      ..clear()
      ..addAll(candidates);
    _taken
      ..clear()
      ..addAll(sources.history.take(200).map((item) => item.id));
    _placed.clear();
    _seed = 0;
    final seen = ahead && !keep ? items.take(seenKept).toList() : const <VideoItem>[];
    final seenReasons = reasons;
    if (keep || ahead) _taken.addAll(items.map((item) => item.id));
    if (!keep) {
      items = const [];
      reasons = const {};
    }
    seenFrom = null;
    _rankAll();
    _appendPage();
    if (seen.isNotEmpty) {
      final fresh = {for (final item in items) item.id};
      final rest = [
        for (final item in seen)
          if (!fresh.contains(item.id)) item
      ];
      if (items.isNotEmpty && rest.isNotEmpty) seenFrom = rest.first.id;
      items = [...items, ...rest];
      reasons = {...seenReasons, ...reasons};
    }
    loading = false;
    loadedAt = DateTime.now();
    gathering = true;
    _notify();
    await all;
    if (generation != _generation || _disposed) return;
    gathering = false;
    _rankAll();
    if (items.length < pageSize) _appendPage();
    if (items.isEmpty && failures > 0 && failures == jobs.length) {
      if (!_retrying) {
        _retrying = true;
        loading = true;
        _notify();
        logInfo('Every recommendation source failed; trying again in ${retryAfter.inSeconds} s');
        await Future<void>.delayed(retryAfter);
        if (generation != _generation || _disposed) return;
        return refresh(sources, filter: filter, keep: keep, ahead: ahead);
      }
      error =
          '${tr('None of the recommendation sources responded')}: ${friendlyError(firstFailure!)}';
    }
    if (items.isEmpty && error == null) {
      final found = [for (final lane in FeedLane.values) _candidates[lane]?.length ?? 0];
      final ranked = [for (final lane in FeedLane.values) _queues[lane]?.length ?? 0];
      logWarn('The home feed came out empty: found ${found.join('/')} by lane, '
          'ranked ${ranked.join('/')}, $_hidden hidden by the filters, '
          '$failures of ${jobs.length} sources failed, ${sources.history.length} watched'
          '${before.isEmpty ? '' : '; the ${before.length} videos shown before stay'}');
      if (before.isNotEmpty) {
        items = before;
        reasons = beforeReasons;
      }
    }
    _retrying = false;
    _notify();
    unawaited(_save());
    // Explore a step further from what was just shown.
    unawaited(_expand());
  }

  /// Lumtub's own sources: the follows, the related videos of the history
  /// and favourites, the channels watched most and a few searches.
  void _gatherOwn(HomeFeedSources sources, TasteProfile long, Set<String> followed,
      Map<FeedLane, List<Candidate>> candidates, List<Future<void>> jobs, _Gather gather) {
    final now = DateTime.now();
    for (final item in sources.subscriptions.take(80)) {
      final isNew =
          item.published != null && now.difference(item.published!) < const Duration(hours: 48);
      candidates[isNew ? FeedLane.fresh : FeedLane.longTerm]!.add(Candidate(
          item, RecommendSource.subscription,
          reason: isNew
              ? FeedReason.of(
                  ReasonKind.justPosted, tr('{0} you follow just posted', [item.channel]))
              : FeedReason.of(ReasonKind.following, tr('{0} you follow', [item.channel]))));
    }
    // Recent: what the last few videos and the newest search were about.
    for (final (i, seed) in sources.history.take(3).indexed) {
      _expanded.add(seed.id);
      jobs.add(gather(
          FeedLane.recent,
          () => sources.related(seed.id),
          RecommendSource.related,
          1 - i * 0.1,
          15,
          (_) => FeedReason.of(
              ReasonKind.related, tr('Viewers of "{0}" also watched', [_short(seed.title)]))));
    }
    // Long-term: older favourites and the channels watched most.
    final kept = <VideoItem>[...sources.favorites.take(3), ...sources.history.skip(3).take(3)];
    for (final seed in kept) {
      if (!_expanded.add(seed.id)) continue;
      jobs.add(gather(
          FeedLane.longTerm,
          () => sources.related(seed.id),
          RecommendSource.related,
          0.8,
          10,
          (_) => FeedReason.of(
              ReasonKind.similar, tr('Similar to "{0}", which you liked', [_short(seed.title)]))));
    }
    var channels = 0;
    for (final key in long.topChannels(10)) {
      if (channels >= 3 || key.startsWith('name:') || followed.contains(key)) continue;
      final name =
          sources.history.where((item) => item.channelId == key).firstOrNull?.channel ?? '';
      channels++;
      jobs.add(gather(
          FeedLane.longTerm,
          () => sources.channelUploads(ChannelRef(key, name)),
          RecommendSource.channel,
          1,
          8,
          (item) => FeedReason.of(ReasonKind.oftenWatched,
              tr('You often watch {0}', [item.channel.isEmpty ? name : item.channel]))));
    }
    // Searches each start yt-dlp and take seconds: after the HTTP sources.
    if (sources.searches.isNotEmpty) {
      final query = sources.searches.first;
      jobs.add(gather(FeedLane.recent, () => sources.search(query), RecommendSource.topic, 0.9, 10,
          (_) => FeedReason.of(ReasonKind.searched, tr('You recently searched "{0}"', [query]))));
    }
    // Explore: the interests past the strongest few.
    final words = long.topWords(10);
    for (var i = 4; i + 1 < words.length && i < 8; i += 2) {
      final query = '${words[i]} ${words[i + 1]}';
      jobs.add(gather(FeedLane.explore, () => sources.search(query), RecommendSource.topic, 1, 10,
          (_) => FeedReason.of(ReasonKind.explore, tr('Explore: "{0}"', [query]))));
    }
    // New and popular: this week's most watched about the main interest,
    // and in general.
    if (words.length >= 2) {
      final query = '${words[0]} ${words[1]}';
      jobs.add(gather(FeedLane.fresh, () => sources.search(query), RecommendSource.topic, 1, 10,
          (_) => FeedReason.of(ReasonKind.popular, tr('Popular this week: "{0}"', [query]))));
    }
    jobs.add(gather(FeedLane.fresh, () => sources.search(tr('Popular')), RecommendSource.topic, 0.8,
        12, (_) => FeedReason.of(ReasonKind.popular, tr('Popular this week'))));
  }

  /// The next page at the end of the feed, gathering more first when the
  /// lanes run low. A round of suggestions can bring only videos already
  /// shown, so up to [_expandRounds] are asked for (4 requests each, at
  /// most [maxConcurrentSources] at once) before the call gives up; one
  /// that brought no page waits [_dryPause] before the next try, so a
  /// source that keeps failing is not asked on every frame.
  /// The list scrolling near its end calls this on every frame, so once
  /// nothing is left to show or to gather from it changes nothing and
  /// rebuilds nothing.
  Future<void> loadMore() async {
    if (loading || loadingMore || _longTaste == null) return;
    final dry = _dryUntil;
    if (dry != null && DateTime.now().isBefore(dry)) return;
    var expanded = false;
    for (var round = 0;
        round < _expandRounds && _remaining < pageSize && _sources != null && _hasSeeds;
        round++) {
      if (!expanded) {
        loadingMore = expanded = true;
        _notify();
      }
      await _expand();
      if (_disposed) return;
    }
    loadingMore = false;
    final added = _appendPage();
    _dryUntil = added ? null : DateTime.now().add(_dryPause);
    if (added || expanded) _notify();
  }

  /// Whether fewer than two pages are ranked and not shown yet.
  bool get runningLow => _remaining < pageSize * 2;

  /// Rounds of suggestions one [loadMore] asks for at most.
  static const _expandRounds = 3;

  /// How long [loadMore] waits after a call that found nothing new.
  static const _dryPause = Duration(seconds: 10);
  DateTime? _dryUntil;

  /// Whether more videos may still come at the end of the feed: a list
  /// shows only whole rows while they may, so the last row is not left
  /// half empty until the next page comes.
  bool get canGrow {
    if (loading || gathering || loadingMore) return true;
    // Kept from the last launch: reaching its end gathers more.
    if (!gathered) return items.isNotEmpty;
    if (_dryUntil != null) return false;
    return _remaining > 0 || (_hasSeeds && !(_sources?.youtubeOnly ?? false));
  }

  /// 换一批: a new first page, picked with different chance, without the
  /// videos just shown.
  void shuffle({List<VideoItem> Function(List<VideoItem>)? filter}) {
    if (_longTaste == null) return;
    _filter = filter ?? _filter;
    _taken.addAll(items.map((item) => item.id));
    _dryUntil = null;
    _seed++;
    _placed.clear();
    seenFrom = null;
    items = const [];
    reasons = const {};
    _rankAll();
    _appendPage();
    if (items.isEmpty) {
      // Out of new videos: start over with all of them.
      _taken.clear();
      _rankAll();
      _appendPage();
    }
    _notify();
    if (_remaining < pageSize) unawaited(_expand());
  }

  /// Learns from a video just watched for a while: its suggestions go to
  /// the top of the recent lane, and the next videos shown follow it. A
  /// video left within seconds counts against its channel instead.
  Future<void> learn(VideoItem watched, HomeFeedSources sources, {required bool skipped}) async {
    if (_longTaste == null) return;
    _sources = sources;
    _taken.add(watched.id);
    _learnTastes(sources);
    if (!skipped && !sources.youtubeOnly && _expanded.add(watched.id)) {
      try {
        final found = await sources.related(watched.id);
        if (_disposed) return;
        final list = _candidates.putIfAbsent(FeedLane.recent, () => []);
        list.insertAll(
            0,
            found.take(15).map((item) => Candidate(item, RecommendSource.related,
                seedWeight: 1.2,
                reason: FeedReason.of(ReasonKind.nextUp,
                    tr('Just watched "{0}", up next', [_short(watched.title)])))));
        _trim(list, newestFirst: true);
      } catch (e) {
        logWarn('Recommendation source failed: $e');
      }
    }
    _rankAll();
    // Put a few of the newest suggestions at the top of the feed.
    if (!skipped) {
      final next = (_queues[FeedLane.recent] ?? [])
          .where((r) => !_taken.contains(r.item.id))
          .take(4)
          .toList();
      if (next.isNotEmpty) {
        final videos =
            _filter?.call(next.map((r) => r.item).toList()) ?? next.map((r) => r.item).toList();
        _taken.addAll(next.map((r) => r.item.id));
        items = [...videos, ...items];
        reasons = {...reasons, for (final r in next) r.item.id: r.reason};
      }
    }
    _notify();
  }

  /// Hides [item] now and counts against its channel from now on.
  Future<void> dismiss(VideoItem item) async {
    items = items.where((other) => other.id != item.id).toList();
    _taken.add(item.id);
    _notify();
    await notInterested.add(item);
  }

  /// The ranked videos not shown yet. Counted again only when a ranking,
  /// a page or a video shown changed it: [loadMore] asks on every frame.
  int get _remaining {
    var queued = 0;
    for (final queue in _queues.values) {
      queued += queue.length;
    }
    final key = (_ranks, _taken.length, queued);
    if (key != _remainingFor) {
      _remainingFor = key;
      _remainingCount = _queues.values
          .fold(0, (sum, queue) => sum + queue.where((r) => !_taken.contains(r.item.id)).length);
    }
    return _remainingCount;
  }

  (int, int, int)? _remainingFor;
  int _remainingCount = 0;

  /// Rankings made so far.
  int _ranks = 0;

  /// Whether [_seeds] has any, worked out again only when [items] or
  /// [_expanded] changed.
  bool get _hasSeeds {
    if (!identical(_seedsOf, items) || _seedsExpanded != _expanded.length) {
      _seedsOf = items;
      _seedsExpanded = _expanded.length;
      _seedsLeft = _seeds.isNotEmpty;
    }
    return _seedsLeft;
  }

  List<VideoItem>? _seedsOf;
  int _seedsExpanded = -1;
  bool _seedsLeft = false;

  /// Older entries weigh next to nothing at the decay used, so the long-term
  /// taste reads only this many of the history.
  static const _tasteHistory = 600;

  void _learnTastes(HomeFeedSources sources) {
    final followed = {for (final c in sources.followed) c.id};
    _longTaste?.close();
    _recentTaste?.close();
    _longTaste = TasteProfile.from(
      history: sources.history.take(_tasteHistory).toList(),
      progressOf: sources.progressOf,
      favorites: sources.favorites,
      followed: followed,
      searches: sources.searches,
      decay: 0.97,
    );
    _recentTaste = TasteProfile.from(
      history: sources.history.take(10).toList(),
      progressOf: sources.progressOf,
      searches: sources.searches.take(3).toList(),
      decay: 0.7,
    );
  }

  void _rankAll() {
    _ranks++;
    // YouTube's picks alone keep YouTube's order: Lumtub ranks nothing,
    // and only leaves out what was shown, dismissed or set to be dropped.
    // Linear in the candidates.
    if (_sources?.youtubeOnly ?? false) {
      for (final lane in FeedLane.values) {
        _queues[lane] = [
          for (final candidate in _candidates[lane] ?? const <Candidate>[])
            if (!_taken.contains(candidate.item.id) &&
                !notInterested.videos.contains(candidate.item.id) &&
                mix.penaltyOf(candidate.item) != null)
              Recommendation(candidate.item, candidate.reason),
        ];
      }
      return;
    }
    for (final lane in FeedLane.values) {
      final taste = lane == FeedLane.recent ? _recentTaste! : _longTaste!;
      _queues[lane] = recommend(
        _candidates[lane] ?? const [],
        taste: taste,
        exclude: _taken,
        notInterested: notInterested,
        count: 200,
        seed: _seed * 31 + lane.index,
        weights: lane.weights,
        mix: mix,
      );
    }
  }

  /// Videos the filters left out of the pages of the last refresh.
  int _hidden = 0;

  /// Whether a page came: an empty one leaves [items] as they were. A page
  /// the filters hide entirely is followed by the next one, so hidden
  /// videos never leave the feed empty while more are ranked.
  bool _appendPage() {
    for (var tries = 0; tries < _pagesTried; tries++) {
      final page = mixLanes(_queues, pageSize, taken: _taken, placed: _placed);
      if (page.isEmpty) return tries > 0;
      final videos = page.map((r) => r.item).toList();
      final shown = _filter?.call(videos) ?? videos;
      _hidden += videos.length - shown.length;
      if (shown.isEmpty) continue;
      final kept = {for (final item in shown) item.id};
      items = [...items, ...shown];
      reasons = {
        ...reasons,
        for (final r in page)
          if (kept.contains(r.item.id)) r.item.id: r.reason
      };
      return true;
    }
    return true;
  }

  /// The most pages [_appendPage] reads past those hidden entirely.
  static const _pagesTried = 8;

  /// Videos whose neighbours [_expand] has not asked for yet: the newest
  /// shown and the watch history in turn, so the feed goes on when the
  /// suggestions next to those shown bring only videos already shown.
  /// Linear in the two lists.
  Iterable<VideoItem> get _seeds sync* {
    final shown = items.reversed.iterator;
    final watched = (_sources?.history.take(_tasteHistory) ?? const <VideoItem>[]).iterator;
    for (var more = true; more;) {
      more = false;
      for (final list in [shown, watched]) {
        if (!list.moveNext()) continue;
        more = true;
        if (!_expanded.contains(list.current.id)) yield list.current;
      }
    }
  }

  /// Asks for the suggestions next to a few videos already shown, so the
  /// feed can go on: close ones feed the recent lane, the rest explore.
  Future<void> _expand() async {
    final sources = _sources;
    // A feed of YouTube's picks alone takes in no suggestions of its own.
    if (sources == null || sources.youtubeOnly) return;
    final seeds = _seeds.take(4).toList();
    if (seeds.isEmpty) return;
    final generation = _generation;
    await Future.wait(seeds.map((seed) async {
      _expanded.add(seed.id);
      try {
        final found = await _inTurn(() => generation == _generation && !_disposed
            ? sources.related(seed.id)
            : Future.value(const <VideoItem>[]));
        if (generation != _generation) return;
        final close = (_recentTaste?.titleMatch(seed) ?? 0) > 0.3;
        final list = _candidates.putIfAbsent(close ? FeedLane.recent : FeedLane.explore, () => []);
        list.addAll(found.take(12).map(
              (item) => Candidate(item, RecommendSource.related,
                  seedWeight: 0.7,
                  reason: FeedReason.of(
                      ReasonKind.related, tr('More like "{0}"', [_short(seed.title)]))),
            ));
        _trim(list);
      } catch (e) {
        logWarn('Recommendation source failed: $e');
      }
    }));
    if (generation != _generation || _disposed) return;
    _rankAll();
  }

  /// The most candidates a lane keeps; every ranking reads them all.
  static const _laneKept = 300;

  /// Keeps [list] within [_laneKept]: the videos already shown go first,
  /// then the oldest found (at its end when [newestFirst]).
  void _trim(List<Candidate> list, {bool newestFirst = false}) {
    if (list.length <= _laneKept) return;
    list.removeWhere((candidate) => _taken.contains(candidate.item.id));
    final over = list.length - _laneKept;
    if (over <= 0) return;
    newestFirst ? list.removeRange(_laneKept, list.length) : list.removeRange(0, over);
  }

  static String _short(String title) => title.length > 24 ? '${title.substring(0, 24)}…' : title;

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    _longTaste?.close();
    _recentTaste?.close();
    // The waiting sources see the feed is gone and end without starting.
    for (final turn in _waiting) {
      turn.complete();
    }
    _waiting.clear();
    super.dispose();
  }
}
