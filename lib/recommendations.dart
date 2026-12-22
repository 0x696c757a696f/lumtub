import 'dart:convert';
import 'dart:ffi';
import 'dart:io';

import 'app_directories.dart';
import 'app_log.dart';
import 'background_json.dart';
import 'feed_quality.dart';
import 'library_store.dart' show WatchProgress;
import 'models.dart';
import 'native_core.dart';

/// Where a recommended video came from.
enum RecommendSource {
  /// Suggested by YouTube next to a video watched or kept.
  related(1.0),

  /// New from a followed channel.
  subscription(0.9),

  /// New from a channel watched often but not followed.
  channel(0.7),

  /// Popular in a topic the history is about.
  topic(0.5);

  const RecommendSource(this.weight);
  final double weight;
}

class Candidate {
  const Candidate(this.item, this.source, {this.seedWeight = 1, this.reason = ''});
  final VideoItem item;
  final RecommendSource source;

  /// How much the video it came from counts: recent and finished videos
  /// count more.
  final double seedWeight;

  /// Why it is suggested, shown on its card.
  final String reason;
}

/// A picked video and why.
class Recommendation {
  const Recommendation(this.item, this.reason);
  final VideoItem item;
  final String reason;
}

/// What the history says about taste, worked out on this computer only by
/// lumtub_core (crates/lumtub-discover/src/taste.rs): how much each channel is
/// watched (skipped videos count against it) and which words matter,
/// weighted TF-IDF style so words in every title count for little. Without
/// the library it knows nothing, and [recommend] keeps the sources' order.
class TasteProfile implements Finalizable {
  /// [searches] are the words typed into search, newest first.
  factory TasteProfile.from({
    required List<VideoItem> history,
    WatchProgress? Function(String id)? progressOf,
    List<VideoItem> favorites = const [],
    Set<String> followed = const {},
    List<String> searches = const [],
    double decay = 0.93,
  }) {
    final core = NativeCore.instance;
    if (core == null) return TasteProfile._(null, nullptr);
    final json = jsonEncode({
      'decay': decay,
      'history': [
        for (final item in history.take(maxHistory))
          {
            'k': channelKey(item),
            't': item.title,
            if (progressOf?.call(item.id) case final progress?
                when progress.duration > Duration.zero) ...{
              'f': progress.fraction,
              // Left within the first seconds.
              'skip': progress.fraction < 0.15 && progress.position < const Duration(seconds: 45),
            },
          },
      ],
      'favorites': [
        for (final item in favorites) {'k': channelKey(item), 't': item.title}
      ],
      'followed': followed.toList(),
      'searches': searches,
    });
    final handle = core.withText(json, core.tasteNew);
    if (handle == nullptr) return TasteProfile._(null, nullptr);
    final taste = TasteProfile._(core, handle);
    core.tasteFinalizer.attach(taste, handle, detach: taste);
    return taste;
  }

  TasteProfile._(this._core, this._handle);

  NativeCore? _core;
  Pointer<Void> _handle;

  /// Whether [close] was called; a closed profile knows nothing.
  bool get isClosed => _core == null;

  /// Frees the native profile now instead of when Dart collects it. Safe to
  /// call twice; a closed profile answers like one without the library.
  void close() {
    final core = _core;
    if (core == null) return;
    final handle = _handle;
    _core = null;
    _handle = nullptr;
    core.tasteFinalizer.detach(this);
    core.tasteFree(handle);
  }

  /// Older entries weigh next to nothing at the decays used, so only this
  /// many of the history, newest first, are read.
  static const maxHistory = 600;

  /// -1 to 1: how much [item]'s channel is watched, below 0 when mostly
  /// skipped.
  double channelAffinity(VideoItem item) {
    final core = _core;
    return core == null
        ? 0
        : core.withText(
            channelKey(item), (bytes, length) => core.tasteAffinity(_handle, bytes, length));
  }

  /// 0 to 1: how close [item]'s title is to the history's words.
  double titleMatch(VideoItem item) {
    final core = _core;
    return core == null
        ? 0
        : core.withText(item.title, (bytes, length) => core.tasteMatch(_handle, bytes, length));
  }

  /// The history's interest [item] belongs to most: its title word that
  /// weighs most in the history, if any weighs enough.
  String? interestOf(VideoItem item) {
    final core = _core;
    return core?.take(
        core.withText(item.title, (bytes, length) => core.tasteInterest(_handle, bytes, length)));
  }

  /// The channels watched most, most first.
  List<String> topChannels(int count) => _top(false, count);

  /// The words the history is most about, most first.
  List<String> topWords(int count) => _top(true, count);

  List<String> _top(bool words, int count) {
    final core = _core;
    final json = core?.take(core.tasteTop(_handle, words, count));
    return json == null ? [] : (jsonDecode(json) as List).cast<String>();
  }

  /// [index, reason index] pairs from lumtub_recommend, or null.
  List<(int, int)>? _rank(String json) {
    final core = _core;
    final answer =
        core?.take(core.withText(json, (bytes, length) => core.recommend(_handle, bytes, length)));
    if (answer == null) return null;
    return [
      for (final pair in jsonDecode(answer) as List) ((pair as List)[0] as int, pair[1] as int)
    ];
  }

  static String channelKey(VideoItem item) => item.channelId ?? 'name:${item.channel}';

  /// Latin words of three letters or more, and pairs of neighbouring
  /// Chinese, Japanese or Korean characters, which stand in for words.
  static Set<String> titleWords(String title) {
    final core = NativeCore.instance;
    final json = core?.take(core.withText(title, core.titleWords));
    return json == null ? {} : (jsonDecode(json) as List).cast<String>().toSet();
  }
}

/// The four parts of the home feed, B 站-style, and their share of it.
/// Each ranks its videos with its own weights.
enum FeedLane {
  /// What the whole history keeps coming back to.
  longTerm(0.35, RankWeights(fresh: 0.3)),

  /// What the last few videos were about; follows the latest watch.
  recent(0.30, RankWeights(channel: 0.5, title: 0.9, fresh: 0.3, views: 0.2)),

  /// Near the interests but from channels not watched yet.
  explore(0.20, RankWeights(channel: 0, title: 0.3, fresh: 0.2, views: 0.5, novelty: 0.5)),

  /// New and popular now.
  fresh(0.15, RankWeights(channel: 0.3, title: 0.2, fresh: 1.2, views: 0.6));

  const FeedLane(this.share, this.weights);
  final double share;
  final RankWeights weights;
}

/// How much each signal counts when ranking.
class RankWeights {
  const RankWeights(
      {this.channel = 0.8, this.title = 0.6, this.fresh = 0.5, this.views = 0.3, this.novelty = 0});
  final double channel;
  final double title;
  final double fresh;
  final double views;

  /// For channels the history has never seen.
  final double novelty;
}

/// Takes from [lanes] in proportion to their [FeedLane.share]: each slot
/// goes to the lane furthest behind its share, skipping empty ones and
/// videos already taken. Returns at most [count]; the lanes are consumed.
/// The native core picks, in one call a page
/// (crates/lumtub-discover/src/feed_mix.rs); without it the page is empty.
List<Recommendation> mixLanes(Map<FeedLane, List<Recommendation>> lanes, int count,
    {Set<String>? taken, Map<FeedLane, int>? placed}) {
  final seen = taken ?? <String>{};
  final counts = placed ?? {for (final lane in FeedLane.values) lane: 0};
  final answer = NativeCore.instance?.feedMix({
    'shares': [for (final lane in FeedLane.values) lane.share],
    'lanes': [
      for (final lane in FeedLane.values)
        [for (final r in lanes[lane] ?? const <Recommendation>[]) r.item.id]
    ],
    'count': count,
    // Only the taken ids the lanes hold matter: the feed's whole history
    // is not sent again for each page.
    'taken': [
      for (final lane in lanes.values)
        for (final r in lane)
          if (seen.contains(r.item.id)) r.item.id
    ],
    'placed': [for (final lane in FeedLane.values) counts[lane] ?? 0],
  });
  final picks = answer?['picks'], heads = answer?['heads'];
  if (picks is! List || heads is! List || heads.length != FeedLane.values.length) return [];
  final result = <Recommendation>[];
  for (final pick in picks) {
    if (pick case [final int l, final int at] when l < FeedLane.values.length) {
      final lane = FeedLane.values[l];
      final queue = lanes[lane];
      if (queue == null || at >= queue.length) continue;
      final chosen = queue[at];
      seen.add(chosen.item.id);
      counts.update(lane, (v) => v + 1, ifAbsent: () => 1);
      result.add(chosen);
    }
  }
  for (final (l, read) in heads.indexed) {
    final queue = lanes[FeedLane.values[l]];
    if (queue != null && read is int && read > 0) queue.removeRange(0, read.clamp(0, queue.length));
  }
  return result;
}

/// Videos and channels marked 不感兴趣, kept on this computer.
class NotInterested {
  NotInterested(this.file);
  final File? file;
  final videos = <String>{};
  final channels = <String, int>{};
  bool _dirty = false;

  /// Counts changes, so a save only clears [_dirty] when nothing changed while it wrote.
  int _revision = 0;
  final _writes = WriteQueue();

  Future<void> load() async {
    final file = this.file;
    if (file == null) return;
    try {
      final data = await decodeJsonInBackground(await file.readAsString());
      if (data is! Map) return;
      for (final id in data['videos'] is List ? data['videos'] as List : const []) {
        if (id is String) videos.add(id);
      }
      final map = data['channels'];
      if (map is Map) {
        for (final entry in map.entries) {
          if (entry.key is String && entry.value is int) {
            channels[entry.key as String] = entry.value as int;
          }
        }
      }
    } catch (e) {
      logDebug(() => 'The recommendation history could not be read: $e');
    }
  }

  Future<void> add(VideoItem item) async {
    videos.add(item.id);
    final key = TasteProfile.channelKey(item);
    channels.update(key, (v) => v + 1, ifAbsent: () => 1);
    // Keep the newest few hundred.
    while (videos.length > 500) {
      videos.remove(videos.first);
    }
    _dirty = true;
    _revision++;
    await _save();
  }

  Future<void> clear() async {
    videos.clear();
    channels.clear();
    _dirty = true;
    _revision++;
    await _save();
  }

  /// Writes in order; the JSON is built when the write runs, so the last one holds the latest state.
  Future<void> _save() {
    final file = this.file;
    if (file == null) return Future.value();
    return _writes.run(() async {
      if (!_dirty) return;
      final written = _revision;
      try {
        await writeFileAtomic(file, jsonEncode({'videos': videos.toList(), 'channels': channels}));
        if (written == _revision) _dirty = false;
      } catch (e) {
        logWarn('Could not save the recommendation history: $e');
      }
    });
  }
}

/// Orders [candidates] for the home page, like a video site's feed: videos
/// near what was watched, from channels watched often, fresh and popular.
/// Near the top no channel and no interest repeats much, and a little
/// chance is mixed in so the feed does not narrow. [seed] changes the
/// chance for 换一批. [mix] drops or ranks down the kinds of video the
/// settings want less of.
List<Recommendation> recommend(
  List<Candidate> candidates, {
  required TasteProfile taste,
  Set<String> exclude = const {},
  NotInterested? notInterested,
  int count = 24,
  int seed = 0,
  DateTime? now,
  RankWeights weights = const RankWeights(),
  FeedMix mix = const FeedMix(),
}) {
  final clock = now ?? DateTime.now();
  final kept = <Candidate>[];
  final rows = <Map<String, Object>>[];
  for (final candidate in candidates) {
    final item = candidate.item;
    if (exclude.contains(item.id) ||
        (notInterested?.videos.contains(item.id) ?? false) ||
        item.isUpcoming) {
      continue;
    }
    final penalty = mix.penaltyOf(item);
    if (penalty == null) continue;
    final key = TasteProfile.channelKey(item);
    kept.add(candidate);
    rows.add({
      'id': item.id,
      'k': key,
      't': item.title,
      's': candidate.source.weight * candidate.seedWeight,
      'p': penalty + 0.6 * (notInterested?.channels[key] ?? 0),
      if (item.published case final published?) 'a': clock.difference(published).inHours,
      if (item.viewCount ?? item.watching case final views?) 'v': views,
      if (item.duration case final duration?) 'd': duration,
    });
  }
  final picks = taste._rank(jsonEncode({
    'candidates': rows,
    'weights': {
      'channel': weights.channel,
      'title': weights.title,
      'fresh': weights.fresh,
      'views': weights.views,
      'novelty': weights.novelty
    },
    'count': count,
    'seed': seed,
  }));
  if (picks != null) {
    return [
      for (final (video, reason) in picks) Recommendation(kept[video].item, kept[reason].reason)
    ];
  }
  final seen = <String>{};
  return [
    for (final candidate in kept)
      if (seen.add(candidate.item.id)) Recommendation(candidate.item, candidate.reason),
  ].take(count).toList();
}
