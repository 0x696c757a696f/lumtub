import '../l10n/l10n.dart';
import '../models.dart';

/// One curator's entry for a video, as the core read it (wander.rs).
class WanderEntry {
  const WanderEntry({
    required this.videoId,
    required this.title,
    this.note = '',
    this.languages = const [],
    this.topics = const [],
    this.regions = const [],
    this.publishedAt,
    this.live = false,
    this.channel = '',
    this.channelId = '',
  });

  factory WanderEntry.fromJson(Map<String, dynamic> json) => WanderEntry(
        videoId: json['video_id'] as String? ?? '',
        title: json['title'] as String? ?? '',
        note: json['note'] as String? ?? '',
        languages: _strings(json['languages']),
        topics: _strings(json['topics']),
        regions: _strings(json['regions']),
        publishedAt: DateTime.tryParse(json['published_at'] as String? ?? ''),
        live: json['live'] == true,
        channel: json['channel'] as String? ?? '',
        channelId: json['channel_id'] as String? ?? '',
      );

  final String videoId;
  final String title;
  final String note;
  final List<String> languages;
  final List<String> topics;
  final List<String> regions;
  final DateTime? publishedAt;
  final bool live;
  final String channel;
  final String channelId;

  Map<String, Object?> toJson() => {
        'video_id': videoId,
        'title': title,
        if (note.isNotEmpty) 'note': note,
        if (languages.isNotEmpty) 'languages': languages,
        if (topics.isNotEmpty) 'topics': topics,
        if (regions.isNotEmpty) 'regions': regions,
        if (publishedAt != null) 'published_at': publishedAt!.toUtc().toIso8601String(),
        if (live) 'live': true,
        if (channel.isNotEmpty) 'channel': channel,
        if (channelId.isNotEmpty) 'channel_id': channelId,
      };

  /// The video as the rest of the app lists it, for block rules, the
  /// player and favorites. The title is the curator's snapshot; the player
  /// shows the real one.
  VideoItem get item => VideoItem(
        id: videoId,
        title: title,
        channel: channel,
        channelId: channelId.isEmpty ? null : channelId,
        url: 'https://www.youtube.com/watch?v=$videoId',
        published: publishedAt,
        liveStatus: live ? 'is_live' : null,
      );
}

List<String> _strings(Object? value) => value is List
    ? [
        for (final v in value)
          if (v is String) v
      ]
    : const [];

/// A related collection a curator points to (the webring); nothing follows
/// it until the user subscribes.
class WanderRelated {
  const WanderRelated({required this.url, this.title = '', this.note = ''});

  factory WanderRelated.fromJson(Map<String, dynamic> json) => WanderRelated(
        url: json['url'] as String? ?? '',
        title: json['title'] as String? ?? '',
        note: json['note'] as String? ?? '',
      );

  final String url;
  final String title;
  final String note;
}

/// A collection as the core read it.
class WanderCollection {
  const WanderCollection({
    required this.title,
    required this.author,
    this.description = '',
    this.entries = const [],
    this.related = const [],
  });

  factory WanderCollection.fromJson(Map<String, dynamic> json) => WanderCollection(
        title: json['title'] as String? ?? '',
        author: json['author'] as String? ?? '',
        description: json['description'] as String? ?? '',
        entries: [
          for (final e in json['entries'] as List? ?? const [])
            if (e is Map<String, dynamic>) WanderEntry.fromJson(e)
        ],
        related: [
          for (final r in json['related'] as List? ?? const [])
            if (r is Map<String, dynamic>) WanderRelated.fromJson(r)
        ],
      );

  final String title;
  final String author;
  final String description;
  final List<WanderEntry> entries;
  final List<WanderRelated> related;
}

/// Why a video is in front of the user: one collection's entry for it.
class WanderReference {
  const WanderReference({
    required this.source,
    required this.sourceTitle,
    required this.author,
    required this.official,
    required this.entry,
  });

  factory WanderReference.fromJson(Map<String, dynamic> json) => WanderReference(
        source: json['source'] as String? ?? '',
        sourceTitle: json['source_title'] as String? ?? '',
        author: json['author'] as String? ?? '',
        official: json['official'] == true,
        entry: WanderEntry.fromJson(json['entry'] as Map<String, dynamic>? ?? const {}),
      );

  final String source;
  final String sourceTitle;
  final String author;
  final bool official;
  final WanderEntry entry;
}

/// A video picked, with every curator who chose it.
class WanderCandidate {
  const WanderCandidate({required this.videoId, required this.references});

  factory WanderCandidate.fromJson(Map<String, dynamic> json) => WanderCandidate(
        videoId: json['video_id'] as String? ?? '',
        references: [
          for (final r in json['references'] as List? ?? const [])
            if (r is Map<String, dynamic>) WanderReference.fromJson(r)
        ],
      );

  final String videoId;
  final List<WanderReference> references;

  WanderEntry get entry => references.first.entry;

  /// The first curator's note that says something.
  String get note =>
      references.map((r) => r.entry.note).firstWhere((n) => n.isNotEmpty, orElse: () => '');

  Set<String> get languages => {for (final r in references) ...r.entry.languages};
  Set<String> get topics => {for (final r in references) ...r.entry.topics};
}

/// The ways to set out, each a fixed rule over the collections.
enum WanderWay {
  surprise('Surprise'),
  daily('Today'),
  timeCapsule('Time capsule'),
  window('Window on the world'),
  radio('World radio'),
  cinema('Sunday cinema'),
  bottles('Drift bottles');

  const WanderWay(this._label);
  final String _label;
  String get label => tr(_label);

  String get description => switch (this) {
        surprise => tr('One video from the collections, then you can stop.'),
        daily =>
          tr('A poem, a piece of music and something worth knowing. The same for everyone today.'),
        timeCapsule => tr('Videos published more than ten years ago.'),
        window => tr('A camera somewhere in the world, live right now.'),
        radio => tr('Music, readings and radio from around the world. Turn the dial for another.'),
        cinema => tr('One film a week, the same for everyone.'),
        bottles =>
          tr('Videos strangers sent in with a few words, reviewed before they were added.'),
      };
}

/// The rule a session picks by (wander.rs `Mode`); shown to the user as
/// written there.
enum WanderMode {
  pure('Pure chance'),
  diverse('Diverse wander'),
  free('Free wander');

  const WanderMode(this._label);
  final String _label;
  String get label => tr(_label);

  String get rule => switch (this) {
        pure => tr('Every video is equally likely at every pick, and one may come again.'),
        diverse => tr(
            'First a language, every language equally likely; then a topic within it; then a channel; then a video. Each video comes once per wander.'),
        free => tr(
            'Like Diverse wander, along the dimensions you choose, in your order. With none, every video is equally likely. Each video comes once per wander.'),
      };
}

/// What Diverse and Free wander can balance (wander.rs `Dimension`).
enum WanderDimension {
  language('Language'),
  region('Region'),
  creator('Channel'),
  decade('Decade'),
  topic('Topic'),
  curator('Collection'),
  heat('Popularity');

  const WanderDimension(this._label);
  final String _label;
  String get label => tr(_label);
}

/// A group of [WanderDimension.heat]'s name.
String wanderHeatLabel(String group) => switch (group) {
      'hot' => tr('Popular of all time'),
      'cold' => tr('Little known'),
      _ => tr('Everything else'),
    };

/// A topic slug's name; unknown slugs are shown as written.
String wanderTopicLabel(String slug) => switch (slug) {
      'daily-life' => tr('Daily life'),
      'travel' => tr('Travel'),
      'nature' => tr('Nature'),
      'animals' => tr('Animals'),
      'live-cam' => tr('Live cameras'),
      'space' => tr('Space'),
      'music' => tr('Music'),
      'jazz' => tr('Jazz'),
      'radio' => tr('Radio'),
      'literature' => tr('Literature'),
      'poetry' => tr('Poetry'),
      'audiobook' => tr('Audiobooks'),
      'science' => tr('Science'),
      'technology' => tr('Technology'),
      'mathematics' => tr('Mathematics'),
      'history' => tr('History'),
      'culture' => tr('Culture'),
      'film' => tr('Film'),
      'documentary' => tr('Documentary'),
      'animation' => tr('Animation'),
      'craft' => tr('Crafts'),
      'archive' => tr('Archives'),
      'old-internet' => tr('Old internet'),
      'curiosity' => tr('Curiosities'),
      'none' => tr('No topic'),
      _ => slug,
    };
