import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:isolate';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart' show rootBundle;

import '../app_directories.dart';
import '../app_log.dart';
import '../models.dart';
import '../native_core.dart';
import 'wander_models.dart';

/// A collection the user added: from a file, or subscribed to at an
/// address. Kept in `wander.json` in the data folder.
class WanderSource {
  WanderSource({
    required this.id,
    required this.text,
    this.url = '',
    this.origin = '',
    this.enabled = true,
    this.etag = '',
    this.lastModified = '',
    this.checked,
  });

  factory WanderSource.fromJson(Map<String, dynamic> json) => WanderSource(
        id: json['id'] as String? ?? '',
        text: json['text'] as String? ?? '',
        url: json['url'] as String? ?? '',
        origin: json['origin'] as String? ?? '',
        enabled: json['enabled'] != false,
        etag: json['etag'] as String? ?? '',
        lastModified: json['last_modified'] as String? ?? '',
        checked: DateTime.tryParse(json['checked'] as String? ?? ''),
      );

  final String id;

  /// The collection as the core last accepted it.
  String text;

  /// The address it is subscribed at; empty for one imported from a file.
  final String url;

  /// The file name it was imported from, for the user to recognise.
  final String origin;
  bool enabled;
  String etag;
  String lastModified;
  DateTime? checked;

  WanderCollection? _read;
  WanderCollection get collection =>
      _read ??= WanderCollection.fromJson(jsonDecode(text) as Map<String, dynamic>);

  Map<String, Object?> toJson() => {
        'id': id,
        'text': text,
        if (url.isNotEmpty) 'url': url,
        if (origin.isNotEmpty) 'origin': origin,
        'enabled': enabled,
        if (etag.isNotEmpty) 'etag': etag,
        if (lastModified.isNotEmpty) 'last_modified': lastModified,
        if (checked != null) 'checked': checked!.toUtc().toIso8601String(),
      };
}

/// A collection checked and waiting for the user to add it (W-F05): what
/// it holds is shown first.
class WanderPreview {
  const WanderPreview({
    required this.text,
    required this.collection,
    required this.spread,
    this.url = '',
    this.origin = '',
    this.etag = '',
    this.lastModified = '',
  });

  final String text;
  final WanderCollection collection;
  final Map<String, dynamic> spread;
  final String url;
  final String origin;
  final String etag;
  final String lastModified;

  String get host => Uri.tryParse(url)?.host ?? '';
}

/// What the page shows.
enum WanderState { idle, loading, ready, exhausted, empty, error }

/// Wander's state: the collections, the choices the user made and the
/// current pick. Nothing about what the user watched is kept or used; the
/// videos already met live only in the session, in the core's memory.
class WanderController extends ChangeNotifier {
  WanderController({
    required this.dataFolder,
    required this.hidden,
    this.hiddenOnceAsked,
    Future<String> Function(String asset)? loadAsset,
  }) : _loadAsset = loadAsset ?? rootBundle.loadString;

  /// Where `wander.json` is kept.
  final Directory dataFolder;

  /// The ids the app's block rules and settings hide among [items].
  final Set<String> Function(List<VideoItem> items) hidden;

  /// Whether a single video about to be shown is hidden, once whatever is
  /// not known about it yet (its AI label) has been asked; null to rely on
  /// [hidden] alone.
  final Future<bool> Function(VideoItem item)? hiddenOnceAsked;

  /// Videos found hidden after they were picked, left out from then on.
  final _hiddenLate = <String>{};

  /// Videos cleared to show on their own; one check each.
  final _cleared = <String>{};
  final _checking = <String>{};
  final Future<String> Function(String asset) _loadAsset;

  /// The collections built into Lumtub, under `wander/` in the repository.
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

  /// Where the built-in collections are published, to update them by hand.
  static const officialBase = 'https://raw.githubusercontent.com/0x696c757a696f/lumtub/main/wander/';

  /// The most collections the user may add (docs/WANDER-DESIGN.md §3).
  static const maxSources = 32;

  File get _file => File('${dataFolder.path}${Platform.pathSeparator}wander.json');

  final Map<String, WanderCollection> official = {};
  final Map<String, String> _officialText = {};

  /// Updates of built-in collections the user fetched, newer than the app.
  final Map<String, WanderSource> _officialUpdates = {};
  final List<WanderSource> sources = [];

  /// Built-in collections the user turned off.
  final Set<String> disabledOfficial = {};

  WanderMode mode = WanderMode.diverse;
  List<WanderDimension> balance = const [WanderDimension.language, WanderDimension.topic];
  WanderWay way = WanderWay.surprise;
  String? topic;
  String? language;
  String? source;

  bool loaded = false;
  List<String> problems = const [];
  WanderState state = WanderState.idle;
  WanderCandidate? candidate;
  String? error;
  int left = 0;
  int videos = 0;
  int? _session;
  bool _changedOnce = false;

  /// One more for the card a pick replaced, once (no slot machine).
  bool get mayChange => !_changedOnce;

  Future<void> load() async {
    for (final id in builtIn) {
      try {
        _officialText[id] = await _loadAsset('wander/$id.json');
      } catch (e) {
        logWarn('Wander: the built-in collection $id is missing: $e');
      }
    }
    try {
      if (await _file.exists()) {
        final json = jsonDecode(await _file.readAsString()) as Map<String, dynamic>;
        for (final s in json['sources'] as List? ?? const []) {
          if (s is Map<String, dynamic>) sources.add(WanderSource.fromJson(s));
        }
        for (final s in json['official_updates'] as List? ?? const []) {
          if (s is Map<String, dynamic>) {
            final update = WanderSource.fromJson(s);
            _officialUpdates[update.id] = update;
          }
        }
        disabledOfficial.addAll([for (final d in json['disabled'] as List? ?? const []) '$d']);
        mode = WanderMode.values.asNameMap()[json['mode']] ?? mode;
        balance = [
          for (final d in json['balance'] as List? ?? const [])
            if (WanderDimension.values.asNameMap()[d] case final dimension?) dimension
        ];
      }
    } catch (e) {
      await setBrokenFileAside(_file, e);
    }
    await _reload();
    loaded = true;
    notifyListeners();
  }

  Future<void> _save() => writeFileAtomic(
      _file,
      jsonEncode({
        'version': 1,
        'sources': [for (final s in sources) s.toJson()],
        'official_updates': [for (final s in _officialUpdates.values) s.toJson()],
        'disabled': disabledOfficial.toList(),
        'mode': mode.name,
        'balance': [for (final d in balance) d.name],
      }));

  /// Hands every enabled collection to the core again; open sessions end.
  Future<void> _reload() async {
    final list = <Map<String, Object?>>[];
    for (final id in builtIn) {
      final text = _officialUpdates[id]?.text ?? _officialText[id];
      if (text == null || disabledOfficial.contains(id)) continue;
      list.add({'id': id, 'official': true, 'text': text});
    }
    for (final s in sources) {
      if (s.enabled) list.add({'id': s.id, 'official': false, 'text': s.text});
    }
    final answer = await Isolate.run(() => NativeCore.jsonCall('lumtub_wander_load', {'sources': list}));
    problems = [
      for (final p in answer['problems'] as List? ?? const [])
        if (p is Map) '${p['id']}: ${p['error']}'
    ];
    for (final p in problems) {
      logWarn('Wander: $p');
    }
    official.clear();
    for (final id in builtIn) {
      final text = _officialUpdates[id]?.text ?? _officialText[id];
      if (text == null) continue;
      try {
        official[id] = WanderCollection.fromJson(jsonDecode(text) as Map<String, dynamic>);
      } catch (_) {}
    }
    _session = null;
    state = WanderState.idle;
    candidate = null;
  }

  /// Every entry of the enabled collections.
  List<WanderEntry> get _allEntries => [
        for (final id in builtIn)
          if (!disabledOfficial.contains(id)) ...?official[id]?.entries,
        for (final s in sources)
          if (s.enabled) ...s.collection.entries,
      ];

  /// The topics the enabled collections use, in a fixed order.
  List<String> get topics => {for (final e in _allEntries) ...e.topics}.toList()..sort();

  /// The primary languages the enabled collections use.
  List<String> get languages =>
      {for (final e in _allEntries) ...e.languages.map((l) => l.split('-').first.toLowerCase())}
          .toList()
        ..sort();

  /// The filters [way] and the user's choices make, as the core reads them.
  Map<String, Object?> filters({WanderWay? forWay, DateTime? now}) {
    final w = forWay ?? way;
    final today = now ?? DateTime.now();
    final tenYearsAgo = DateTime.utc(today.year - 10, today.month, today.day);
    return {
      if (topic != null) 'topics': [topic],
      if (language != null) 'languages': [language],
      'sources': switch (w) {
        WanderWay.window => ['windows'],
        WanderWay.radio => ['radio'],
        WanderWay.bottles => ['bottles'],
        _ => [if (source != null) source],
      },
      if (w == WanderWay.window) 'live': true,
      if (w == WanderWay.timeCapsule)
        'published_before': tenYearsAgo.toIso8601String().substring(0, 10),
      'exclude': {...hidden([for (final e in _allEntries) e.item]), ..._hiddenLate}.toList(),
    };
  }

  Map<String, Object?> get _mode => switch (mode) {
        WanderMode.pure => {'kind': 'pure'},
        WanderMode.diverse => {'kind': 'diverse'},
        WanderMode.free => {
            'kind': 'free',
            'balance': [for (final d in balance) d.name],
          },
      };

  /// The pool under the current choices: how it is spread and the chance
  /// of each group at the next pick.
  Future<Map<String, dynamic>> spread() {
    final ask = {'filters': filters(), 'mode': _mode};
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

  void setMode(WanderMode value, {List<WanderDimension>? dimensions}) {
    mode = value;
    if (dimensions != null) balance = dimensions;
    unawaited(_save());
    _endSession();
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
    state = WanderState.loading;
    notifyListeners();
    final started =
        NativeCore.jsonCall('lumtub_wander_start', {'filters': filters(), 'mode': _mode});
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
        final dropped =
            NativeCore.jsonCall('lumtub_wander_drop', {'session': session, 'video_id': picked.videoId});
        left = (dropped['left'] as num?)?.toInt() ?? left;
        continue;
      }
      if (_session != session) return;
      candidate = picked;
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

  /// Today's pick of [kind] from [sourceId], the same for everyone with
  /// the same collection and nothing hidden from it; null when there is
  /// none, or while the pick is still being checked ([isChecking]).
  WanderCandidate? daily(String sourceId, String kind, {DateTime? on}) {
    final day = on ?? DateTime.now();
    final date = '${day.year.toString().padLeft(4, '0')}-'
        '${day.month.toString().padLeft(2, '0')}-${day.day.toString().padLeft(2, '0')}';
    final entries = [
      ...?official[sourceId]?.entries,
      for (final s in sources)
        if (s.id == sourceId) ...s.collection.entries,
    ];
    final exclude = {...hidden([for (final e in entries) e.item]), ..._hiddenLate};
    final answer = NativeCore.jsonCall('lumtub_wander_daily',
        {'source': sourceId, 'date': date, 'kind': kind, 'exclude': exclude.toList()});
    if (answer['none'] == true || answer['error'] != null) return null;
    final picked = WanderCandidate.fromJson(answer);
    if (_cleared.contains(picked.videoId)) return picked;
    if (_checking.add(picked.videoId)) {
      unawaited(_hides(picked).whenComplete(() {
        _checking.remove(picked.videoId);
        notifyListeners();
      }));
    }
    return null;
  }

  /// Whether a pick of the day or week is still being checked.
  bool get isChecking => _checking.isNotEmpty;

  /// This week's film: the pick of the week's Sunday.
  WanderCandidate? weekly({DateTime? now}) {
    final day = now ?? DateTime.now();
    final sunday = day.subtract(Duration(days: day.weekday % 7));
    return daily('cinema', 'cinema', on: sunday);
  }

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
        spread: answer['spread'] as Map<String, dynamic>? ?? const {},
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

  String? get _full => sources.length >= maxSources
      ? 'You can add up to $maxSources collections; remove one first.'
      : null;

  /// Adds a previewed collection. An address already subscribed is
  /// updated instead.
  Future<String?> add(WanderPreview preview) async {
    final same = preview.url.isEmpty
        ? null
        : sources.where((s) => s.url == preview.url).firstOrNull;
    if (same != null) {
      same
        ..text = preview.text
        ..etag = preview.etag
        ..lastModified = preview.lastModified
        ..checked = DateTime.now()
        .._read = null;
    } else {
      if (_full case final full?) return full;
      sources.add(WanderSource(
        id: 'user-${DateTime.now().microsecondsSinceEpoch}',
        text: preview.text,
        url: preview.url,
        origin: preview.origin,
        etag: preview.etag,
        lastModified: preview.lastModified,
        checked: DateTime.now(),
      ));
    }
    await _save();
    await _reload();
    notifyListeners();
    return null;
  }

  Future<void> remove(WanderSource source) async {
    sources.remove(source);
    await _save();
    await _reload();
    notifyListeners();
  }

  Future<void> setEnabled(WanderSource source, bool enabled) async {
    source.enabled = enabled;
    await _save();
    await _reload();
    notifyListeners();
  }

  Future<void> setOfficialEnabled(String id, bool enabled) async {
    enabled ? disabledOfficial.remove(id) : disabledOfficial.add(id);
    await _save();
    await _reload();
    notifyListeners();
  }

  /// Asks a subscribed collection's server once for a newer version
  /// (W-F05). A failed or refused update keeps the last good one (W-N02).
  Future<String?> refresh(WanderSource source) async {
    final ask = {'url': source.url, 'etag': source.etag, 'last_modified': source.lastModified};
    final answer = await Isolate.run(() => NativeCore.jsonCall('lumtub_wander_fetch', ask));
    if (answer['error'] case final String e) return e;
    source.checked = DateTime.now();
    if (answer['status'] == 'ok') {
      source
        ..text = answer['text'] as String
        ..etag = answer['etag'] as String? ?? ''
        ..lastModified = answer['last_modified'] as String? ?? ''
        .._read = null;
    }
    await _save();
    await _reload();
    notifyListeners();
    return null;
  }

  /// Asks GitHub for the built-in collections as they are now in the
  /// repository; only when the user asks. Answers the problems met.
  Future<List<String>> refreshOfficial() async {
    final failed = <String>[];
    for (final id in builtIn) {
      final kept = _officialUpdates[id];
      final ask = {
        'url': '$officialBase$id.json',
        'etag': kept?.etag ?? '',
        'last_modified': kept?.lastModified ?? '',
      };
      final answer = await Isolate.run(() => NativeCore.jsonCall('lumtub_wander_fetch', ask));
      if (answer['error'] case final String e) {
        failed.add('$id: $e');
        continue;
      }
      if (answer['status'] == 'ok') {
        _officialUpdates[id] = WanderSource(
          id: id,
          text: answer['text'] as String,
          url: ask['url']!,
          etag: answer['etag'] as String? ?? '',
          lastModified: answer['last_modified'] as String? ?? '',
          checked: DateTime.now(),
        );
      }
    }
    await _save();
    await _reload();
    notifyListeners();
    return failed;
  }

  /// [items] as a collection file to share (W-F05): only the videos, and
  /// what the user wrote. No history, account, device or address goes in.
  static String? export(
      {required String title,
      required String author,
      String description = '',
      required List<VideoItem> items,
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

  /// A postcard link for [item] at [at] with [message]; null with the
  /// reason when it cannot be made.
  static (String?, String?) postcard(VideoItem item, Duration at, String message, String from) {
    final answer = NativeCore.jsonCall('lumtub_postcard_make', {
      'id': item.id,
      't': at.inSeconds,
      'm': message,
      'n': item.title.length > 120 ? item.title.substring(0, 120) : item.title,
      'f': from,
    });
    return (answer['link'] as String?, answer['error'] as String?);
  }

  /// The postcard in [link], or the reason it does not read.
  static (Map<String, dynamic>?, String?) readPostcard(String link) {
    final answer = NativeCore.jsonCall('lumtub_postcard_read', {'link': link});
    if (answer['error'] case final String e) return (null, e);
    return (answer, null);
  }

  @visibleForTesting
  int? get session => _session;
}
