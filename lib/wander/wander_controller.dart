import 'dart:async';
import 'dart:io';
import 'dart:isolate';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart' show rootBundle;

import '../app_log.dart';
import '../feed_quality.dart';
import '../models.dart';
import '../native_core.dart';
import 'wander_models.dart';

/// A collection as the pages show it, without its entries.
class WanderSummary {
  const WanderSummary({
    this.title = '',
    this.author = '',
    this.description = '',
    this.videos = 0,
    this.related = const [],
  });

  factory WanderSummary.fromJson(Map<String, dynamic>? json) => json == null
      ? const WanderSummary()
      : WanderSummary(
          title: json['title'] as String? ?? '',
          author: json['author'] as String? ?? '',
          description: json['description'] as String? ?? '',
          videos: (json['videos'] as num?)?.toInt() ?? 0,
          related: [
            for (final r in json['related'] as List? ?? const [])
              if (r is Map<String, dynamic>) WanderRelated.fromJson(r)
          ],
        );

  final String title;
  final String author;
  final String description;
  final int videos;
  final List<WanderRelated> related;
}

/// A collection the user added, from a file or subscribed to at an
/// address, as the core keeps it (wander_store.rs).
class WanderSource {
  const WanderSource({
    required this.id,
    required this.collection,
    this.url = '',
    this.origin = '',
    this.enabled = true,
  });

  factory WanderSource.fromJson(Map<String, dynamic> json) => WanderSource(
        id: json['id'] as String? ?? '',
        url: json['url'] as String? ?? '',
        origin: json['origin'] as String? ?? '',
        enabled: json['enabled'] != false,
        collection: WanderSummary.fromJson(json['collection'] as Map<String, dynamic>?),
      );

  final String id;

  /// The address it is subscribed at; empty for one imported from a file.
  final String url;

  /// The file name it was imported from, for the user to recognise.
  final String origin;
  final bool enabled;
  final WanderSummary collection;
}

/// A collection checked and waiting for the user to add it (W-F05): what
/// it holds is shown first.
class WanderPreview {
  const WanderPreview({
    required this.text,
    required this.collection,
    this.url = '',
    this.origin = '',
    this.etag = '',
    this.lastModified = '',
  });

  final String text;
  final WanderCollection collection;
  final String url;
  final String origin;
  final String etag;
  final String lastModified;

  String get host => Uri.tryParse(url)?.host ?? '';
}

/// How likely a pick comes from the most watched videos Wander found, the
/// little-known ones, and everything else (chosen by people, uploaded by
/// followed channels, live cameras and old videos Wander found). All equal
/// picks as without weights (wander.rs `HeatWeights`).
class WanderHeat {
  const WanderHeat({this.hot = 1, this.cold = 1, this.other = 1});

  factory WanderHeat.fromJson(Map<String, dynamic>? json) => json == null
      ? const WanderHeat()
      : WanderHeat(
          hot: (json['hot'] as num?)?.toInt() ?? 1,
          cold: (json['cold'] as num?)?.toInt() ?? 1,
          other: (json['other'] as num?)?.toInt() ?? 1,
        );

  final int hot;
  final int cold;
  final int other;

  WanderHeat copyWith({int? hot, int? cold, int? other}) =>
      WanderHeat(hot: hot ?? this.hot, cold: cold ?? this.cold, other: other ?? this.other);

  Map<String, int> toJson() => {'hot': hot, 'cold': cold, 'other': other};

  @override
  bool operator ==(Object other) =>
      other is WanderHeat && other.hot == hot && other.cold == cold && other.other == this.other;

  @override
  int get hashCode => Object.hash(hot, cold, other);
}

/// What the page shows.
enum WanderState { idle, loading, ready, exhausted, empty, error }

/// Wander's page state. The collections, the rule, the ways and every
/// pick live in the core (wander.rs, wander_store.rs); this keeps what the
/// page shows and applies the app's block rules and filters, which are
/// the app's own. The only thing kept about what the user saw is which
/// videos Wander showed lately, so the next wanders leave them out for a
/// while; it never weighs a pick.
class WanderController extends ChangeNotifier {
  WanderController({
    required this.dataFolder,
    required this.hidden,
    this.hiddenOnceAsked,
    this.search,
    this.spokenIn,
    Future<String> Function(String asset)? loadAsset,
    DateTime Function()? clock,
  })  : _loadAsset = loadAsset ?? rootBundle.loadString,
        _clock = clock ?? DateTime.now;

  /// Where the core keeps `wander.json`.
  final Directory dataFolder;

  /// The ids the app's block rules and settings hide among [items].
  final Set<String> Function(List<VideoItem> items) hidden;

  /// Whether a single video about to be shown is hidden, once whatever is
  /// not known about it yet (its AI label) has been asked; null to rely on
  /// [hidden] alone.
  final Future<bool> Function(VideoItem item)? hiddenOnceAsked;

  /// A YouTube search for [query] as asked in [language], its first
  /// videos, the most viewed of all time first when [byViews]; null when
  /// Wander should not search by itself.
  final Future<List<VideoItem>> Function(String query, String language, {bool live, bool byViews})?
      search;

  /// The title of a video a search found, as its uploader wrote it, when
  /// the video itself tells it is spoken in [language]; null when it is
  /// in another language or nothing tells. Listings show titles
  /// translated into the language searched in, so a video is filed under
  /// a language only once this says so. Null to file it as found.
  final Future<String?> Function(VideoItem item, String language)? spokenIn;
  final Future<String> Function(String asset) _loadAsset;
  final DateTime Function() _clock;

  /// Videos found hidden after they were picked, left out from then on.
  final _hiddenLate = <String>{};

  /// Videos cleared to show on their own; one check each.
  final _cleared = <String>{};
  final _checking = <String>{};

  /// The collections built into Lumtub, under `wander/` in the repository
  /// (wander_store.rs `BUILT_IN`).
  static const builtIn = [
    'daily-life',
    'windows',
    'radio',
    'poems',
    'curiosities',
    'cinema',
    'archive',
    'bottles',
  ];

  final Map<String, WanderSummary> official = {};
  final Set<String> disabledOfficial = {};
  List<WanderSource> sources = const [];
  int maxSources = 32;
  List<String> topics = const [];
  List<String> languages = const [];
  List<String> problems = const [];

  WanderMode mode = WanderMode.diverse;
  WanderHeat heat = const WanderHeat();
  int maxWeight = 10;

  /// Only videos published before generative AI spread (wander_store.rs
  /// `BEFORE_AI`), in every way but 世界之窗.
  bool beforeAi = false;
  List<WanderDimension> balance = const [WanderDimension.language, WanderDimension.topic];
  WanderWay way = WanderWay.surprise;
  String? topic;
  String? language;
  String? source;

  bool loaded = false;
  WanderState state = WanderState.idle;
  WanderCandidate? candidate;
  String? error;
  int left = 0;
  int videos = 0;
  int? _session;
  bool _changedOnce = false;

  /// Every video of the enabled collections, for the block rules; read
  /// again when the collections change.
  List<VideoItem> _all = const [];

  /// The day's picks, by kind, for the date they were made on.
  final Map<String, WanderCandidate?> _today = {};
  String _todayDate = '';

  /// One more for the card a pick replaced, once (no slot machine).
  bool get mayChange => !_changedOnce;

  /// The user's local date, as the core reads it.
  String get _date {
    final day = _clock();
    return '${day.year.toString().padLeft(4, '0')}-'
        '${day.month.toString().padLeft(2, '0')}-${day.day.toString().padLeft(2, '0')}';
  }

  Future<void>? _loading;

  /// Reads the collections once; a second call waits for the first.
  Future<void> load() => _loading ??= _load().catchError((Object e) {
        _loading = null;
        logWarn('Wander: the collections were not read: $e');
      });

  Future<void> _load() async {
    final shipped = <String, String>{};
    await Future.wait([
      for (final id in builtIn)
        _loadAsset('wander/$id.json').then((text) => shipped[id] = text, onError: (Object e) {
          logWarn('Wander: the built-in collection $id is missing: $e');
          return '';
        }),
    ]);
    final ask = {'folder': dataFolder.path, 'built_in': shipped};
    _take(await Isolate.run(() => NativeCore.jsonCall('lumtub_wander_open', ask)));
    loaded = true;
    notifyListeners();
    unawaited(follow());
  }

  bool _following = false;
  bool _closed = false;

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }

  /// Reads the public feeds of the channels the collections follow, when
  /// they are due, so their new videos join by themselves. Only the
  /// channels' public feeds are asked; nothing about the user goes out.
  Future<void> follow() async {
    if (_following || _closed) return;
    _following = true;
    try {
      final answer = await Isolate.run(() => NativeCore.jsonCall('lumtub_wander_follow', const {}));
      if (_closed) return;
      if (answer['error'] case final String e) {
        logWarn('Wander: the followed channels were not read: $e');
        return;
      }
      final failed = answer['failed'] as List? ?? const [];
      if (failed.isNotEmpty) logInfo('Wander: ${failed.length} channel feeds did not answer');
      if ((answer['read'] as num? ?? 0) > 0) {
        _take(answer['view'] as Map<String, dynamic>? ?? const {});
        notifyListeners();
      }
      await _discover();
    } finally {
      _following = false;
    }
  }

  /// Wander's own round of searches, when one is due (once a day): fixed
  /// words over topics and languages the core chooses, never anything
  /// about the user. Shorts, live streams, members-only videos and what
  /// the block rules hide are left out here; every pick is checked again.
  Future<void> _discover() async {
    final search = this.search;
    if (search == null || _closed) return;
    final plan =
        await Isolate.run(() => NativeCore.jsonCall('lumtub_wander_search_plan', const {}));
    final searches = plan['searches'] as List? ?? const [];
    if (searches.isEmpty || _closed) return;
    final found = <Map<String, Object?>>[];
    var failed = 0;
    for (final s in searches.whereType<Map<String, dynamic>>()) {
      final query = s['query'] as String? ?? '';
      final topic = s['topic'] as String? ?? '';
      final language = s['language'] as String? ?? '';
      // Live cameras for 世界之窗, and old videos for 时光胶囊.
      final live = s['live'] == true;
      final years = (s['older_than_years'] as num?)?.toInt() ?? 0;
      // The most watched of all time, or little-known ones; the core
      // keeps only those whose views fit.
      final heat = s['heat'] as String? ?? '';
      final minViews = (s['min_views'] as num?)?.toInt();
      final maxViews = (s['max_views'] as num?)?.toInt();
      final minSeconds = (s['min_seconds'] as num?)?.toInt();
      final minAge = (s['min_age'] as num?)?.toInt();
      final publishedBy = minAge == null ? null : _clock().subtract(Duration(seconds: minAge));
      final before = years == 0 ? null : _clock().subtract(Duration(days: 365 * years));
      List<VideoItem> items;
      try {
        items = await search(query, language, live: live, byViews: heat == 'hot');
      } catch (e) {
        failed++;
        continue;
      }
      if (_closed) return;
      final usable = [
        for (final item in items)
          if (item.isLive == live &&
              !item.isShortListing &&
              !item.membersOnly &&
              !isVertical(item) &&
              item.liveStatus != 'is_upcoming' &&
              (live || (item.duration ?? 0) >= 90) &&
              (before == null || (item.published?.isBefore(before) ?? false)) &&
              // What the search's heat keeps, so nothing more is asked
              // about the rest.
              (minViews == null || (item.viewCount ?? -1) >= minViews) &&
              (maxViews == null || (item.viewCount ?? maxViews + 1) <= maxViews) &&
              (minSeconds == null || (item.duration ?? -1) >= minSeconds) &&
              (publishedBy == null || (item.published?.isBefore(publishedBy) ?? false)))
            item
      ];
      final hide = hidden(usable);
      final shown = [
        for (final item in usable)
          if (!hide.contains(item.id)) item
      ];
      final spokenIn = this.spokenIn;
      // A camera is filed under no language: it rarely speaks.
      final titles = spokenIn == null || live
          ? [for (final item in shown) item.title]
          : await Future.wait([
              for (final item in shown) spokenIn(item, language).catchError((_) => null),
            ]);
      if (_closed) return;
      for (final (index, item) in shown.indexed) {
        final title = titles[index];
        if (title == null) continue;
        found.add({
          'video_id': item.id,
          'title': title.isEmpty ? item.title : title,
          if (item.published case final p?) 'published_at': p.toUtc().toIso8601String(),
          'channel': item.channel,
          'channel_id': item.channelId ?? '',
          'topic': topic,
          'language': live ? '' : language,
          if (live) 'live': true,
          if (item.viewCount case final views?) 'views': views,
          if (item.duration case final seconds?) 'seconds': seconds,
          if (heat.isNotEmpty) 'heat': heat,
        });
      }
    }
    if (failed == searches.length) {
      logInfo('Wander: none of its $failed searches answered; trying again later');
      return;
    }
    final ask = {'videos': found};
    final answer = await Isolate.run(() => NativeCore.jsonCall('lumtub_wander_found', ask));
    if (_closed) return;
    if (answer['error'] case final String e) {
      logWarn('Wander: what its searches found was not kept: $e');
      return;
    }
    logInfo('Wander: ${found.length} videos found by ${searches.length} searches');
    _take(answer['view'] as Map<String, dynamic>? ?? const {});
    notifyListeners();
  }

  /// Takes in the core's view of the collections; null with the error
  /// when the core refused the change.
  String? _take(Map<String, dynamic> view) {
    if (view['error'] case final String e) return e;
    official.clear();
    disabledOfficial.clear();
    for (final b in view['built_in'] as List? ?? const []) {
      if (b is! Map<String, dynamic>) continue;
      final id = b['id'] as String? ?? '';
      official[id] = WanderSummary.fromJson(b['collection'] as Map<String, dynamic>?);
      if (b['enabled'] == false) disabledOfficial.add(id);
    }
    sources = [
      for (final s in view['sources'] as List? ?? const [])
        if (s is Map<String, dynamic>) WanderSource.fromJson(s)
    ];
    maxSources = (view['max_sources'] as num?)?.toInt() ?? maxSources;
    topics = [for (final t in view['topics'] as List? ?? const []) '$t'];
    languages = [for (final l in view['languages'] as List? ?? const []) '$l'];
    problems = [for (final p in view['problems'] as List? ?? const []) '$p'];
    for (final p in problems) {
      logWarn('Wander: $p');
    }
    heat = WanderHeat.fromJson(view['heat'] as Map<String, dynamic>?);
    maxWeight = (view['max_weight'] as num?)?.toInt() ?? maxWeight;
    beforeAi = view['before_ai'] == true;
    if (view['mode'] case final Map<String, dynamic> m) {
      mode = WanderMode.values.asNameMap()[m['kind']] ?? WanderMode.diverse;
      final dimensions = [
        for (final d in m['balance'] as List? ?? const [])
          if (WanderDimension.values.asNameMap()[d] case final dimension?) dimension
      ];
      if (mode == WanderMode.free) balance = dimensions;
    }
    final answer = NativeCore.jsonCall('lumtub_wander_videos', const {});
    _all = [
      for (final v in answer['videos'] as List? ?? const [])
        if (v is Map<String, dynamic>) WanderEntry.fromJson(v).item
    ];
    _today.clear();
    _session = null;
    state = WanderState.idle;
    candidate = null;
    return null;
  }

  /// What the user chose on the page, and what the app hides now.
  Map<String, Object?> _choices() => {
        'way': switch (way) {
          WanderWay.surprise => 'surprise',
          WanderWay.daily => 'daily',
          WanderWay.timeCapsule => 'time_capsule',
          WanderWay.window => 'window',
          WanderWay.radio => 'radio',
          WanderWay.cinema => 'cinema',
          WanderWay.bottles => 'bottles',
        },
        if (topic != null) 'topic': topic,
        if (language != null) 'language': language,
        if (source != null) 'source': source,
        'today': _date,
        'exclude': _hiddenNow().toList(),
      };

  Set<String> _hiddenNow() => {...hidden(_all), ..._hiddenLate};

  /// The pool under the current choices: how it is spread and the chance
  /// of each group at the next pick.
  Future<Map<String, dynamic>> spread() {
    final ask = {'choices': _choices()};
    return Isolate.run(() => NativeCore.jsonCall('lumtub_wander_spread', ask));
  }

  void setWay(WanderWay value) {
    if (way == value) return;
    way = value;
    _endSession();
  }

  void setTopic(String? value) {
    topic = value;
    _endSession();
  }

  void setLanguage(String? value) {
    language = value;
    _endSession();
  }

  void setSource(String? value) {
    source = value;
    _endSession();
  }

  Future<void> setMode(WanderMode value, {List<WanderDimension>? dimensions}) async {
    final ask = {
      'mode': {
        'kind': value.name,
        if (value == WanderMode.free) 'balance': [for (final d in dimensions ?? balance) d.name],
      }
    };
    _take(NativeCore.jsonCall('lumtub_wander_set_mode', ask));
    notifyListeners();
  }

  /// Sets how likely each heat is and whether only videos from before
  /// generative AI come; answers the core's reason when it refused.
  Future<String?> setPicking({WanderHeat? heat, bool? beforeAi}) async {
    final ask = {
      'heat': (heat ?? this.heat).toJson(),
      'before_ai': beforeAi ?? this.beforeAi,
    };
    final problem = _take(NativeCore.jsonCall('lumtub_wander_set_picking', ask));
    notifyListeners();
    return problem;
  }

  /// Lets every video come again, also those shown lately.
  Future<void> forgetShown() async {
    final answer =
        await Isolate.run(() => NativeCore.jsonCall('lumtub_wander_forget_shown', const {}));
    if (answer['error'] case final String e) logWarn('Wander: $e');
  }

  /// Notes that [videoId] was shown, so the next wanders leave it out.
  void _noteShown(String videoId) {
    unawaited(Isolate.run(() => NativeCore.jsonCall('lumtub_wander_shown', {'video_id': videoId}))
        .then((answer) {
      if (answer['error'] case final String e) logWarn('Wander: $e');
    }));
  }

  void _endSession() {
    final session = _session;
    if (session != null) {
      NativeCore.jsonCall('lumtub_wander_close', {'session': session});
    }
    _session = null;
    state = WanderState.idle;
    candidate = null;
    _changedOnce = false;
    notifyListeners();
  }

  /// Leaves the page: the session and its memory of what came go.
  void leave() => _endSession();

  /// The first pick, when the user asks for one (W-F02).
  Future<void> begin() async {
    unawaited(follow());
    state = WanderState.loading;
    notifyListeners();
    final started = NativeCore.jsonCall('lumtub_wander_begin', {'choices': _choices()});
    if (started['error'] case final String e) return _fail(e);
    _session = (started['session'] as num).toInt();
    videos = (started['videos'] as num?)?.toInt() ?? 0;
    _changedOnce = false;
    await _next();
  }

  /// Another pick, when the user asks.
  Future<void> another() async {
    if (_session == null) return begin();
    _changedOnce = true;
    await _next();
  }

  /// The most picks passed over in a row for being hidden before the
  /// wander says it found nothing.
  static const _passes = 50;

  Future<void> _next() async {
    final session = _session;
    if (session == null) return;
    for (var pass = 0; pass < _passes; pass++) {
      final answer = NativeCore.jsonCall('lumtub_wander_next', {'session': session});
      if (_session != session) return;
      if (answer['error'] case final String e) return _fail(e);
      left = (answer['left'] as num?)?.toInt() ?? 0;
      if (answer['kind'] == 'exhausted') {
        candidate = null;
        state = videos == 0 ? WanderState.empty : WanderState.exhausted;
        error = null;
        notifyListeners();
        return;
      }
      final picked = WanderCandidate.fromJson(answer);
      if (await _hides(picked)) {
        if (_session != session) return;
        // Never again in this wander, repeating rule or not.
        final dropped = NativeCore.jsonCall(
            'lumtub_wander_drop', {'session': session, 'video_id': picked.videoId});
        left = (dropped['left'] as num?)?.toInt() ?? left;
        continue;
      }
      if (_session != session) return;
      candidate = picked;
      _noteShown(picked.videoId);
      state = WanderState.ready;
      error = null;
      notifyListeners();
      return;
    }
    candidate = null;
    state = WanderState.empty;
    notifyListeners();
  }

  /// Whether [picked] must not be shown: the block rules and filters as
  /// they are now, then its AI label once known.
  Future<bool> _hides(WanderCandidate picked) async {
    final id = picked.videoId;
    if (_hiddenLate.contains(id)) return true;
    final item = picked.entry.item;
    var hide = hidden([item]).contains(id);
    if (!hide && !_cleared.contains(id)) hide = await hiddenOnceAsked?.call(item) ?? false;
    if (hide) {
      _hiddenLate.add(id);
      logDebug(() => 'Wander passes over $id: hidden by the block rules or filters');
    } else {
      _cleared.add(id);
    }
    return hide;
  }

  void _fail(String message) {
    error = message;
    state = WanderState.error;
    candidate = null;
    logWarn('Wander: $message');
    notifyListeners();
  }

  /// Starts again after every video has come once.
  Future<void> restart() async {
    _endSession();
    await begin();
  }

  /// The pick of the day of [kind] (`poem`, `music`, `curiosity`, or
  /// `cinema` for the week's film), the same for everyone on that date,
  /// with nothing the user hides; null when there is none, or while the
  /// pick is still being checked ([isChecking]).
  WanderCandidate? today(String kind) {
    final date = _date;
    if (date != _todayDate) {
      _today.clear();
      _todayDate = date;
    }
    if (_today.containsKey(kind)) return _today[kind];
    final answer = NativeCore.jsonCall(
        'lumtub_wander_today', {'kind': kind, 'today': date, 'exclude': _hiddenNow().toList()});
    if (answer['none'] == true || answer['error'] != null) {
      if (answer['error'] case final String e) logWarn('Wander: $e');
      return _today[kind] = null;
    }
    final picked = WanderCandidate.fromJson(answer);
    if (_cleared.contains(picked.videoId)) return _today[kind] = picked;
    if (_checking.add(picked.videoId)) {
      unawaited(_hides(picked).whenComplete(() {
        _checking.remove(picked.videoId);
        // Asked again: the pick stands, or the day's next one is drawn.
        _today.remove(kind);
        notifyListeners();
      }));
    }
    return null;
  }

  /// Whether a pick of the day or week is still being checked.
  bool get isChecking => _checking.isNotEmpty;

  /// Checks a collection's text; a [WanderPreview] or the reason it was
  /// refused.
  static (WanderPreview?, String?) check(String text,
      {String url = '', String origin = '', String etag = '', String lastModified = ''}) {
    final answer = NativeCore.jsonCall('lumtub_wander_check', {'text': text});
    if (answer['error'] case final String e) return (null, e);
    final collection = answer['collection'] as Map<String, dynamic>;
    return (
      WanderPreview(
        text: text,
        collection: WanderCollection.fromJson(collection),
        url: url,
        origin: origin,
        etag: etag,
        lastModified: lastModified,
      ),
      null
    );
  }

  /// Fetches the collection at [url] for the user to look at before adding
  /// it. Nothing is kept yet.
  static Future<(WanderPreview?, String?)> fetchPreview(String url) async {
    final answer =
        await Isolate.run(() => NativeCore.jsonCall('lumtub_wander_fetch', {'url': url.trim()}));
    if (answer['error'] case final String e) return (null, e);
    if (answer['status'] != 'ok') return (null, 'the server sent nothing');
    return check(answer['text'] as String,
        url: url.trim(),
        etag: answer['etag'] as String? ?? '',
        lastModified: answer['last_modified'] as String? ?? '');
  }

  /// Whether the user may add another collection.
  bool get isFull => sources.length >= maxSources;

  /// Adds a previewed collection. An address already subscribed is
  /// updated instead. Answers the core's reason when it refused.
  Future<String?> add(WanderPreview preview) => _change('lumtub_wander_add', {
        'text': preview.text,
        'url': preview.url,
        'origin': preview.origin,
        'etag': preview.etag,
        'last_modified': preview.lastModified,
      });

  Future<String?> remove(WanderSource source) => _change('lumtub_wander_remove', {'id': source.id});

  Future<String?> setEnabled(WanderSource source, bool enabled) =>
      _change('lumtub_wander_enable', {'id': source.id, 'enabled': enabled});

  Future<String?> setOfficialEnabled(String id, bool enabled) =>
      _change('lumtub_wander_enable', {'id': id, 'enabled': enabled});

  Future<String?> _change(String symbol, Map<String, Object?> ask) async {
    final problem = _take(await Isolate.run(() => NativeCore.jsonCall(symbol, ask)));
    notifyListeners();
    return problem;
  }

  /// Asks the servers of [ids] once for newer versions (W-F05); a failed
  /// or refused update keeps the last good one (W-N02). Answers the
  /// problems met.
  Future<List<String>> _refresh(List<String> ids) async {
    final answer =
        await Isolate.run(() => NativeCore.jsonCall('lumtub_wander_refresh', {'ids': ids}));
    if (answer['error'] case final String e) return [e];
    _take(answer['view'] as Map<String, dynamic>? ?? const {});
    notifyListeners();
    return [for (final f in answer['failed'] as List? ?? const []) '$f'];
  }

  /// Asks a subscribed collection's server for a newer version; null when
  /// it went well, else why the last version was kept.
  Future<String?> refresh(WanderSource source) async {
    final failed = await _refresh([source.id]);
    return failed.isEmpty ? null : failed.join('\n');
  }

  /// Asks GitHub for the built-in collections as they are now in the
  /// repository; only when the user asks.
  Future<List<String>> refreshOfficial() => _refresh(builtIn);

  /// [items] as a collection file to share (W-F05): only the videos, and
  /// what the user wrote. No history, account, device or address goes in.
  static String? export(
      {required String title,
      required String author,
      required List<VideoItem> items,
      String description = '',
      Map<String, String> notes = const {}}) {
    final request = {
      'schema_version': 1,
      'title': title,
      'author': author,
      if (description.isNotEmpty) 'description': description,
      'entries': [
        for (final item in items.take(500))
          WanderEntry(
            videoId: item.id,
            title: item.title.isEmpty ? item.id : item.title,
            note: notes[item.id] ?? '',
            publishedAt: item.published,
            channel: item.channel,
            channelId: item.channelId ?? '',
          ).toJson()
      ],
    };
    final answer = NativeCore.jsonCall('lumtub_wander_export', request);
    return answer['text'] as String?;
  }

  /// A postcard link for [item] from the moment [at] as the user wrote it
  /// (`1:23`), with [message]; null with the reason when it cannot be made.
  static (String?, String?) postcard(VideoItem item, String at, String message, String from) {
    final answer = NativeCore.jsonCall('lumtub_postcard_make',
        {'id': item.id, 'at': at, 'm': message, 'n': item.title, 'f': from});
    return (answer['link'] as String?, answer['error'] as String?);
  }

  /// The postcard in [link] and its moment written out, or the reason it
  /// does not read.
  static (Map<String, dynamic>?, String?) readPostcard(String link) {
    final answer = NativeCore.jsonCall('lumtub_postcard_read', {'link': link});
    if (answer['error'] case final String e) return (null, e);
    final card = answer['card'] as Map<String, dynamic>? ?? const {};
    return ({...card, 'at': answer['at']}, null);
  }

  /// A moment as the core writes it, `m:ss` or `h:mm:ss`.
  static String moment(Duration at) {
    final answer = NativeCore.jsonCall('lumtub_postcard_moment', {'t': at.inSeconds});
    return answer['at'] as String? ?? '${at.inSeconds}';
  }

  @visibleForTesting
  int? get session => _session;
}
