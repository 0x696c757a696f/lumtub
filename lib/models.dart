import 'dart:convert';

import 'explore_filters.dart' show ExploreRegion;
import 'l10n/l10n.dart';
import 'native_core.dart';
import 'translation.dart' show TranslationLanguage;

class VideoItem {
  const VideoItem({
    required this.id,
    required this.title,
    required this.channel,
    required this.url,
    this.duration,
    this.viewCount,
    this.watching,
    this.channelId,
    this.published,
    this.liveStatus,
    this.scheduledStart,
    this.width,
    this.height,
    this.description,
    this.isShortListing = false,
    this.membersOnly = false,
    this.age,
  });

  factory VideoItem.fromJson(Map<String, dynamic> map) {
    final raw = map['id']?.toString() ?? '';
    // yt-dlp flat playlist results normally expose an 11-character YouTube ID.
    final id = _videoId.hasMatch(raw)
        ? raw
        : (_watchUrlId.firstMatch(map['url']?.toString() ?? '')?.group(1) ?? '');
    if (id.isEmpty) throw const FormatException('Missing YouTube video ID');
    final name = map['channel'] ?? map['uploader'] ?? map['uploader_id'] ?? '';
    final value = map['duration'];
    // Streams list the people watching now instead.
    final views = map['view_count'];
    final watching = map['concurrent_view_count'];
    final channelId = map['channel_id']?.toString();
    final width = map['width'];
    final height = map['height'];
    final description = map['description'];
    final listed = '${map['original_url'] ?? ''} ${map['webpage_url'] ?? ''}';
    final liveStatus = const {'is_live', 'is_upcoming', 'was_live'}.contains(map['live_status'])
        ? map['live_status'] as String
        : null;
    DateTime? unixTime(Object? value) {
      final seconds = value is num ? value.toInt() : int.tryParse('${value ?? ''}');
      return seconds == null || seconds <= 0
          ? null
          : DateTime.fromMillisecondsSinceEpoch(seconds * 1000, isUtc: true).toLocal();
    }

    final savedScheduledStart =
        DateTime.tryParse(map['scheduled_start']?.toString() ?? '')?.toLocal();
    return VideoItem(
      id: id,
      title: map['title']?.toString() ?? 'Untitled video',
      channel: name.toString(),
      duration: value is num ? value.toInt() : null,
      url: 'https://www.youtube.com/watch?v=$id',
      viewCount: views is num ? views.toInt() : null,
      watching: watching is num ? watching.toInt() : null,
      channelId: channelId != null && ChannelRef.isValidId(channelId) ? channelId : null,
      // Lists give only about when ("3 days ago"); the core and yt-dlp's
      // approximate_date turn that into a timestamp.
      published: DateTime.tryParse(map['published']?.toString() ?? '') ??
          (liveStatus == null || liveStatus == 'was_live' ? unixTime(map['timestamp']) : null),
      liveStatus: liveStatus,
      scheduledStart: savedScheduledStart ??
          (liveStatus == 'is_upcoming'
              ? unixTime(map['release_timestamp']) ?? unixTime(map['timestamp'])
              : null),
      width: width is num ? width.toInt() : null,
      height: height is num ? height.toInt() : null,
      description: description is String && description.isNotEmpty
          ? description.substring(0, description.length < 120 ? description.length : 120)
          : null,
      isShortListing: map['is_short'] == true || listed.contains('/shorts/'),
      membersOnly: map['availability'] == 'subscriber_only',
      age: map['age'] is String ? map['age'] as String : null,
    );
  }

  final String id;
  final String title;
  final String channel;
  final int? duration;
  final String url;

  /// Views in all; a stream that is live lists [watching] instead.
  final int? viewCount;

  /// People watching a live stream now, when listed.
  final int? watching;

  /// The channel's `UC…` id, when the source listed it.
  final String? channelId;

  /// Upload time, known for subscription feed entries.
  final DateTime? published;

  /// yt-dlp's live_status: is_live, is_upcoming or was_live; null otherwise.
  final String? liveStatus;

  /// Scheduled local start time for an upcoming stream, reported by yt-dlp.
  final DateTime? scheduledStart;

  /// Frame size, when the source listed it; height over width is vertical.
  final int? width;
  final int? height;

  /// The start of the description, when listed: auto-generated music
  /// uploads say "Provided to YouTube by".
  final String? description;

  /// Listed as a Short (a /shorts/ address), whatever its length.
  final bool isShortListing;

  /// Listed with YouTube's members-only badge: only the channel's members
  /// can watch it.
  final bool membersOnly;

  /// How long ago it was published, as YouTube wrote it in the interface's
  /// language, for lists that give no time to work it out from.
  final String? age;

  bool get isLive => liveStatus == 'is_live';

  /// What a card shows: people watching for a live stream, else views.
  int? get audience => isLive ? watching ?? viewCount : viewCount;
  bool get isUpcoming => liveStatus == 'is_upcoming';

  /// This video credited to [ref], keeping the known name when [ref] has none.
  VideoItem withChannel(ChannelRef ref) => VideoItem(
        id: id,
        title: title,
        channel: channel.isNotEmpty ? channel : ref.name,
        duration: duration,
        url: url,
        viewCount: viewCount,
        watching: watching,
        channelId: ref.id,
        published: published,
        liveStatus: liveStatus,
        scheduledStart: scheduledStart,
        width: width,
        height: height,
        description: description,
        isShortListing: isShortListing,
        membersOnly: membersOnly,
        age: age,
      );

  /// This video with [status] as its `live_status`, such as `is_live`.
  VideoItem withLiveStatus(String? status) => VideoItem(
        id: id,
        title: title,
        channel: channel,
        duration: duration,
        url: url,
        viewCount: viewCount,
        watching: watching,
        channelId: channelId,
        published: published,
        liveStatus: status,
        scheduledStart: scheduledStart,
        width: width,
        height: height,
        description: description,
        isShortListing: isShortListing,
        membersOnly: membersOnly,
        age: age,
      );

  /// This video with [seconds] as its length.
  VideoItem withDuration(int seconds) => VideoItem(
        id: id,
        title: title,
        channel: channel,
        duration: seconds,
        url: url,
        viewCount: viewCount,
        watching: watching,
        channelId: channelId,
        published: published,
        liveStatus: liveStatus,
        scheduledStart: scheduledStart,
        width: width,
        height: height,
        description: description,
        isShortListing: isShortListing,
        membersOnly: membersOnly,
        age: age,
      );

  /// This video with what its listing left out: [length], [views] and
  /// [publishedAt], each used only where this one has none.
  VideoItem filledIn({int? length, int? views, DateTime? publishedAt, String? liveStatus}) =>
      VideoItem(
        id: id,
        title: title,
        channel: channel,
        duration: duration ?? length,
        url: url,
        viewCount: viewCount ?? (isLive ? null : views),
        watching: watching,
        channelId: channelId,
        published: published ?? (age == null ? publishedAt : null),
        liveStatus: this.liveStatus ?? liveStatus,
        scheduledStart: scheduledStart,
        width: width,
        height: height,
        description: description,
        isShortListing: isShortListing,
        membersOnly: membersOnly,
        age: age,
      );

  ChannelRef? get channelRef => channelId == null ? null : ChannelRef(channelId!, channel);

  /// The thumbnail size to load, a YouTube file name such as `hqdefault`;
  /// set from the appearance settings.
  static String thumbnailFile = 'hqdefault';

  String get thumbnail => 'https://i.ytimg.com/vi/$id/$thumbnailFile.jpg';

  String get durationLabel {
    if (duration == null) return '';
    final d = Duration(seconds: duration!);
    final hours = d.inHours;
    final minutes = d.inMinutes.remainder(60).toString().padLeft(2, '0');
    final seconds = d.inSeconds.remainder(60).toString().padLeft(2, '0');
    return hours > 0 ? '$hours:$minutes:$seconds' : '${d.inMinutes}:$seconds';
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'title': title,
        'channel': channel,
        'duration': duration,
        'url': url,
        if (viewCount != null) 'view_count': viewCount,
        if (watching != null) 'concurrent_view_count': watching,
        if (channelId != null) 'channel_id': channelId,
        if (published != null) 'published': published!.toUtc().toIso8601String(),
        if (liveStatus != null) 'live_status': liveStatus,
        if (scheduledStart != null) 'scheduled_start': scheduledStart!.toUtc().toIso8601String(),
        if (width != null) 'width': width,
        if (height != null) 'height': height,
        if (description != null) 'description': description,
        if (isShortListing) 'is_short': true,
        if (membersOnly) 'availability': 'subscriber_only',
        if (age != null) 'age': age,
      };

  // Compiled once: every listing entry and saved item comes through here.
  static final _videoId = RegExp(r'^[\w-]{11}$');
  static final _watchUrlId = RegExp(r'[?&]v=([\w-]{11})');

  static List<VideoItem> fromJsonLines(String stdout) {
    final results = <VideoItem>[];
    final seen = <String>{};
    for (final line in const LineSplitter().convert(stdout)) {
      final item = tryParseLine(line);
      if (item != null && seen.add(item.id)) results.add(item);
    }
    return results;
  }

  /// Parses one `--dump-json` line, or returns null for notices and
  /// non-video entries that yt-dlp may also print.
  static VideoItem? tryParseLine(String line) {
    try {
      final data = jsonDecode(line);
      return data is Map<String, dynamic> ? VideoItem.fromJson(data) : null;
    } catch (_) {
      return null;
    }
  }
}

/// A YouTube channel, identified by its `UC…` id.
class ChannelRef {
  const ChannelRef(this.id, this.name, [this.avatar]);
  final String id;
  final String name;

  /// The channel's picture, when a subscription import or search listed one.
  final String? avatar;

  String get url => 'https://www.youtube.com/channel/$id';

  static bool isValidId(String id) => _id.hasMatch(id);
  static final _id = RegExp(r'^UC[\w-]{22}$');

  /// [raw] as an https picture address, or null; the protocol-relative and
  /// plain http forms some responses use are upgraded.
  static String? avatarUrl(Object? raw) {
    if (raw is! String) return null;
    final url = raw.startsWith('//')
        ? 'https:$raw'
        : raw.startsWith('http://')
            ? 'https://${raw.substring(7)}'
            : raw;
    return url.startsWith('https://') ? url : null;
  }

  Map<String, dynamic> toJson() => {'id': id, 'name': name, if (avatar != null) 'avatar': avatar};

  static ChannelRef? fromJson(Object? raw) {
    if (raw is! Map) return null;
    final id = raw['id']?.toString() ?? '';
    return isValidId(id)
        ? ChannelRef(id, raw['name']?.toString() ?? '', avatarUrl(raw['avatar']))
        : null;
  }

  @override
  bool operator ==(Object other) => other is ChannelRef && other.id == id;

  @override
  int get hashCode => id.hashCode;
}

/// A channel found by a search, with what the result listed about it.
class ChannelResult {
  const ChannelResult(this.ref,
      {this.subscribers, this.handle, this.avatar, this.description = ''});
  final ChannelRef ref;

  /// YouTube's own subscriber text, such as "123万位订阅者"; search results
  /// often carry the handle in its place.
  final String? subscribers;
  final String? handle;
  final String? avatar;
  final String description;

  /// Reads a flat `--dump-json` channel entry, or returns null for
  /// anything else.
  static ChannelResult? tryParse(Map<String, dynamic> map) {
    final id = (map['channel_id'] ?? map['id'])?.toString() ?? '';
    if (!_isTab(map) || !ChannelRef.isValidId(id)) return null;
    final followers = map['channel_follower_count'];
    final thumbnails = map['thumbnails'];
    String? avatar;
    if (thumbnails is List) {
      for (final t in thumbnails.whereType<Map<String, Object?>>()) {
        final url = t['url']?.toString() ?? '';
        if (url.isNotEmpty) avatar = url;
      }
    }
    return ChannelResult(
      ChannelRef(id, (map['channel'] ?? map['title'] ?? '').toString()),
      subscribers:
          followers is num ? tr('{0} subscribers', [formatCount(followers.toInt())]) : null,
      handle: map['uploader_id']?.toString(),
      avatar: ChannelRef.avatarUrl(avatar),
      description: map['description']?.toString() ?? '',
    );
  }
}

/// A YouTube playlist found by a search or on a channel's playlists tab.
class PlaylistResult {
  const PlaylistResult(
      {required this.id, required this.title, this.channel = '', this.count, this.thumbnail});
  final String id;
  final String title;
  final String channel;
  final int? count;
  final String? thumbnail;

  String get url => 'https://www.youtube.com/playlist?list=$id';

  static bool isValidId(String id) => _id.hasMatch(id) && !ChannelRef.isValidId(id);
  static final _id = RegExp(r'^[\w-]{10,64}$');

  /// Reads a flat `--dump-json` playlist entry, or returns null.
  static PlaylistResult? tryParse(Map<String, dynamic> map) {
    if (!_isTab(map)) return null;
    final url = map['url']?.toString() ?? '';
    final id = Uri.tryParse(url)?.queryParameters['list'] ?? map['id']?.toString() ?? '';
    if (!url.contains('list=') || !isValidId(id)) return null;
    final count = map['playlist_count'];
    String? thumbnail;
    final thumbnails = map['thumbnails'];
    if (thumbnails is List) {
      for (final t in thumbnails.whereType<Map<String, Object?>>()) {
        final u = t['url']?.toString() ?? '';
        if (u.isNotEmpty) thumbnail = u.startsWith('//') ? 'https:$u' : u;
      }
    }
    return PlaylistResult(
      id: id,
      title: map['title']?.toString() ?? tr('Playlist'),
      channel: (map['channel'] ?? map['uploader'] ?? '').toString(),
      count: count is num ? count.toInt() : null,
      thumbnail: thumbnail != null && thumbnail.startsWith('https://') ? thumbnail : null,
    );
  }
}

/// Whether a flat entry is a channel or playlist page. yt-dlp now reports
/// `extractor_key`; older versions reported `ie_key`.
bool _isTab(Map<String, dynamic> map) => (map['extractor_key'] ?? map['ie_key']) == 'YoutubeTab';

/// One entry of a listing: a [VideoItem], [ChannelResult] or [PlaylistResult].
Object? parseListingEntry(String line) {
  final Object? data;
  try {
    data = jsonDecode(line);
  } catch (_) {
    return null;
  }
  if (data is! Map<String, dynamic>) return null;
  final channel = ChannelResult.tryParse(data);
  if (channel != null) return channel;
  final playlist = PlaylistResult.tryParse(data);
  if (playlist != null) return playlist;
  try {
    return VideoItem.fromJson(data);
  } catch (_) {
    return null;
  }
}

/// Formats a count the way YouTube does in the interface language: 1.2K
/// in most, 1.2万 / 3.4亿 in Chinese, 1.2万 / 3.4億 in Japanese, 1.2만 /
/// 3.4억 in Korean.
String formatCount(int value) {
  final (tenThousand, hundredMillion) = switch (currentLanguage.tag) {
    'zh-Hans' => ('万', '亿'),
    'zh-Hant' || 'zh-HK' => ('萬', '億'),
    'ja' => ('万', '億'),
    'ko' => ('만', '억'),
    _ => ('', ''),
  };
  if (tenThousand.isNotEmpty) {
    if (value < 10000) return '$value';
    if (value < 100000000) return '${_trim(value / 10000)}$tenThousand';
    return '${_trim(value / 100000000)}$hundredMillion';
  }
  if (value < 1000) return '$value';
  if (value < 1000000) return '${_trim(value / 1000)}K';
  if (value < 1000000000) return '${_trim(value / 1000000)}M';
  return '${_trim(value / 1000000000)}B';
}

String _trim(double value) => value >= 100
    ? value.toStringAsFixed(0)
    : value.toStringAsFixed(1).replaceFirst(RegExp(r'\.0$'), '');

/// Metadata shown on the watch page, fetched separately from playback.
/// A titled part of a video, from the uploader's chapter list.
class Chapter {
  const Chapter(this.start, this.end, this.title);
  final Duration start;

  /// [Duration.zero] when unknown; the next chapter's start then ends it.
  final Duration end;
  final String title;

  /// yt-dlp's `chapters`, in order, without unusable entries.
  static List<Chapter> listFrom(Object? raw) {
    if (raw is! List) return const [];
    Duration? seconds(Object? value) =>
        value is num && value >= 0 ? Duration(milliseconds: (value * 1000).round()) : null;
    final chapters = [
      for (final entry in raw.whereType<Map<String, Object?>>())
        if (seconds(entry['start_time']) case final start?)
          Chapter(start, seconds(entry['end_time']) ?? Duration.zero,
              entry['title']?.toString().trim() ?? ''),
    ]..sort((a, b) => a.start.compareTo(b.start));
    return chapters.length < 2 ? const [] : chapters;
  }

  /// The chapter [position] is in, or null before the first one.
  static Chapter? at(List<Chapter> chapters, Duration position) {
    final index = indexAt(chapters, position);
    return index < 0 ? null : chapters[index];
  }

  /// The index of the chapter [position] is in, or -1 before the first
  /// one; [chapters] are in order of their starts, as [listFrom] gives them.
  static int indexAt(List<Chapter> chapters, Duration position) {
    var low = 0, high = chapters.length;
    while (low < high) {
      final middle = (low + high) >> 1;
      if (chapters[middle].start > position) {
        high = middle;
      } else {
        low = middle + 1;
      }
    }
    return low - 1;
  }
}

class VideoDetails {
  const VideoDetails({
    required this.title,
    required this.channel,
    this.channelUrl,
    this.channelId,
    this.uploadDate,
    this.viewCount,
    this.likeCount,
    this.description = '',
    this.chapters = const [],
    this.subtitles = const [],
    this.scheduledStart,
    this.language,
    this.music = const MusicTags(),
  });

  factory VideoDetails.fromJson(Map<String, dynamic> map) {
    int? number(String key) => map[key] is num ? (map[key] as num).toInt() : null;
    final date = map['upload_date']?.toString() ?? '';
    final match = RegExp(r'^(\d{4})(\d{2})(\d{2})$').firstMatch(date);
    final title = map['title']?.toString() ?? '';
    final description = map['description']?.toString() ?? '';
    final subtitles = SubtitleOption.listFrom(map['subtitles'], map['automatic_captions']);
    return VideoDetails(
      title: title,
      channel: (map['channel'] ?? map['uploader'] ?? '').toString(),
      channelUrl: map['channel_url']?.toString(),
      channelId: ChannelRef.isValidId(map['channel_id']?.toString() ?? '')
          ? map['channel_id'].toString()
          : null,
      uploadDate: match == null
          ? null
          : DateTime(int.parse(match[1]!), int.parse(match[2]!), int.parse(match[3]!)),
      viewCount: number('view_count'),
      likeCount: number('like_count'),
      description: description,
      chapters: Chapter.listFrom(map['chapters']),
      subtitles: subtitles,
      scheduledStart: map['live_status'] == 'is_upcoming' && map['release_timestamp'] is num
          ? DateTime.fromMillisecondsSinceEpoch((map['release_timestamp'] as num).toInt() * 1000)
          : null,
      language: map['language'] is String && (map['language'] as String).isNotEmpty
          ? map['language'] as String
          : _spokenBySubtitles(subtitles, title, description),
      music: MusicTags.fromJson(map),
    );
  }

  /// The language of a video yt-dlp gave no `language` for, when only the
  /// uploader's subtitles are listed (no automatic captions, as on music):
  /// the one of them the title and description surely read as, decided in
  /// the core. Their order says nothing, so none is taken without that.
  static String? _spokenBySubtitles(
      List<SubtitleOption> subtitles, String title, String description) {
    if (subtitles.any((s) => s.kind == SubtitleKind.automatic)) return null;
    final uploaded = [
      for (final s in subtitles)
        if (s.kind == SubtitleKind.uploaded) s.language,
    ];
    return NativeCore.subtitleLanguage(uploaded, title, description);
  }

  final String title;
  final String channel;
  final String? channelUrl;
  final String? channelId;
  final DateTime? uploadDate;
  final int? viewCount;
  final int? likeCount;
  final String description;
  final List<Chapter> chapters;

  /// Every subtitle YouTube offers: uploaded ones, then automatic captions
  /// and their machine translations.
  final List<SubtitleOption> subtitles;

  /// When a live stream or premiere that has not started is scheduled to.
  final DateTime? scheduledStart;

  /// The language the video is in, as yt-dlp tags it, when known; for a
  /// video with only uploaded subtitles, the one its text surely reads as
  /// ([_spokenBySubtitles]).
  final String? language;

  /// What yt-dlp knows of it as music: its category and song tags.
  final MusicTags music;

  /// These details with YouTube's [title] and [description] in the
  /// interface language. Chapters come from the description's timestamps,
  /// so where the translated one lists the same times, theirs are renamed.
  VideoDetails localized(String title, String description, {int? likes}) {
    if (title.isEmpty ||
        (title == this.title &&
            description == this.description &&
            (likes == null || likeCount != null))) {
      return this;
    }
    final names = <int, String>{};
    for (final line in const LineSplitter().convert(description)) {
      final match = _chapterLine.firstMatch(line);
      if (match == null) continue;
      final seconds =
          int.parse(match[1] ?? '0') * 3600 + int.parse(match[2]!) * 60 + int.parse(match[3]!);
      names.putIfAbsent(seconds, () => match[4]!.trim());
    }
    return VideoDetails(
      title: title,
      channel: channel,
      channelUrl: channelUrl,
      channelId: channelId,
      uploadDate: uploadDate,
      viewCount: viewCount,
      likeCount: likeCount ?? likes,
      description: description.isEmpty ? this.description : description,
      chapters: [
        for (final c in chapters) Chapter(c.start, c.end, names[c.start.inSeconds] ?? c.title),
      ],
      subtitles: subtitles,
      scheduledStart: scheduledStart,
      language: language,
      music: music,
    );
  }

  /// These details with [speech] (语音识别) listed after the rest.
  VideoDetails withSpeechSubtitle(SubtitleOption speech) => VideoDetails(
        title: title,
        channel: channel,
        channelUrl: channelUrl,
        channelId: channelId,
        uploadDate: uploadDate,
        viewCount: viewCount,
        likeCount: likeCount,
        description: description,
        chapters: chapters,
        subtitles: [...subtitles.where((s) => s.kind != SubtitleKind.speech), speech],
        scheduledStart: scheduledStart,
        language: language,
        music: music,
      );

  /// These details with [chapters] in place of theirs, such as AI 概览's
  /// for a video that has none.
  VideoDetails withChapters(List<Chapter> chapters) => VideoDetails(
        title: title,
        channel: channel,
        channelUrl: channelUrl,
        channelId: channelId,
        uploadDate: uploadDate,
        viewCount: viewCount,
        likeCount: likeCount,
        description: description,
        chapters: chapters,
        subtitles: subtitles,
        scheduledStart: scheduledStart,
        language: language,
        music: music,
      );

  /// These details with the subtitles and spoken language of [online]: a
  /// download keeps neither, so a downloaded video played while online
  /// gets the same subtitles, translations too, as when it streams.
  VideoDetails withSubtitlesOf(VideoDetails online) =>
      withSubtitles(online.subtitles, language: online.language);

  /// These details with [options] as their subtitles, the speech
  /// recognition one kept.
  VideoDetails withSubtitles(List<SubtitleOption> options, {String? language}) => VideoDetails(
        title: title,
        channel: channel,
        channelUrl: channelUrl,
        channelId: channelId,
        uploadDate: uploadDate,
        viewCount: viewCount,
        likeCount: likeCount,
        description: description,
        chapters: chapters,
        subtitles: [...options, ...subtitles.where((s) => s.kind == SubtitleKind.speech)],
        scheduledStart: scheduledStart,
        language: this.language ?? language,
        music: music,
      );

  static final _chapterLine =
      RegExp(r'^\s*[\[(]?(?:(\d{1,2}):)?(\d{1,2}):(\d{2})[\])]?\s*[-–—:|·]?\s*(\S.*)$');
}

/// What yt-dlp read of a video as music: YouTube's category, and the song
/// tags YouTube Music gives its tracks.
class MusicTags {
  const MusicTags({this.categories = const [], this.track, this.artists = const [], this.album});

  factory MusicTags.fromJson(Map<String, dynamic> map) {
    String? text(Object? value) => value is String && value.trim().isNotEmpty ? value.trim() : null;
    final artists = <String>[];
    if (map['artists'] is List) {
      for (final a in map['artists'] as List) {
        if (text(a) case final name?) artists.add(name);
      }
    } else if (text(map['artist']) case final artist?) {
      artists.addAll(artist.split(RegExp(r',\s*')).where((name) => name.isNotEmpty));
    }
    return MusicTags(
      categories: [
        if (map['categories'] is List)
          for (final c in map['categories'] as List)
            if (c is String) c
      ],
      track: text(map['track']),
      artists: artists,
      album: text(map['album']),
    );
  }

  final List<String> categories;
  final String? track;
  final List<String> artists;
  final String? album;

  bool get inMusicCategory => categories.contains('Music');
}

/// A subtitle track of a video that can be added to the player by URL.
class SubtitleOption {
  const SubtitleOption(
      {required this.language,
      required this.name,
      required this.url,
      this.kind = SubtitleKind.uploaded});
  final String language;
  final String name;
  final String url;
  final SubtitleKind kind;

  /// The label shown in menus, such as "中文（简体） · zh-Hans".
  String get label => switch (kind) {
        SubtitleKind.uploaded => switch (_trackName(name)) {
            final track? => tr('{0} ({1})', [languageName(language, name), track]),
            null => languageName(language, name),
          },
        SubtitleKind.automatic => tr('{0} (auto-generated)', [languageName(language, name)]),
        SubtitleKind.translated => tr('{0} (auto-translated)', [languageName(language, name)]),
        SubtitleKind.speech => tr('{0} (speech recognition)', [languageName(language, name)]),
      };

  /// yt-dlp's `subtitles` and `automatic_captions` maps. Automatic
  /// captions in the video's own language (yt-dlp's "-orig" entries, or
  /// those named "(Original)") come before the machine translations.
  static List<SubtitleOption> listFrom(Object? uploaded, Object? automatic) {
    List<SubtitleOption> read(Object? raw, bool auto) {
      if (raw is! Map) return const [];
      return [
        for (final MapEntry(:key, :value) in raw.entries)
          if (key != 'live_chat' && value is List)
            if (_vtt(value) case (final url, final name))
              SubtitleOption(
                language: _tagOf('$key', url),
                name: name,
                url: url,
                kind: !auto
                    ? SubtitleKind.uploaded
                    : '$key'.endsWith('-orig') || name.contains('(Original)') || name.contains('原始')
                        ? SubtitleKind.automatic
                        : SubtitleKind.translated,
              ),
      ];
    }

    final auto = read(automatic, true);
    // The captions YouTube made in the language spoken ("xx-orig") come
    // before an entry in the same language named "(Original)".
    final original = auto.where((s) => s.kind == SubtitleKind.automatic).toList();
    // yt-dlp lists the original language twice: as "xx-orig" and as "xx".
    final originalLanguages = {for (final s in original) s.language};
    final byLanguage = <String, SubtitleOption>{};
    for (final s in original) {
      final listed = automatic is Map ? automatic['${s.language}-orig'] : null;
      final orig = listed is List && _vtt(listed)?.$1 == s.url;
      if (orig || !byLanguage.containsKey(s.language)) byLanguage[s.language] = s;
    }
    final options = [
      ...read(uploaded, false),
      ...byLanguage.values,
      ...auto.where(
          (s) => s.kind == SubtitleKind.translated && !originalLanguages.contains(s.language)),
    ];
    nameAll(options.map((o) => o.language));
    return options;
  }

  /// The language of yt-dlp's entry [key] for [url]. A language with more
  /// than one track gets the track's id after it ("en-uYU-mmqFLq8"), and a
  /// translation of such a track both ("zh-Hans-en-uYU-mmqFLq8"): the
  /// address says which language it is in.
  static String _tagOf(String key, String url) {
    final tag = key.replaceFirst(RegExp(r'-orig$'), '');
    final query = Uri.tryParse(url)?.queryParameters ?? const <String, String>{};
    final named = query['tlang'] ?? query['lang'];
    return named != null && named.isNotEmpty && tag.startsWith('$named-') ? named : tag;
  }

  /// The channel's own name for an uploaded track, after the language in
  /// YouTube's name ("English - CC1" gives "CC1"); null when it has none.
  static String? _trackName(String name) {
    final at = name.indexOf(' - ');
    if (at < 0) return null;
    final track = name.substring(at + 3).trim();
    return track.isEmpty ? null : track;
  }

  static (String, String)? _vtt(List<Object?> formats) {
    final maps = formats
        .whereType<Map<String, Object?>>()
        .where((f) => '${f['url'] ?? ''}'.startsWith('https://'))
        .toList();
    final pick = maps.where((f) => f['ext'] == 'vtt').firstOrNull ??
        maps.where((f) => f['ext'] == 'srt' || f['ext'] == 'ass').firstOrNull;
    return pick == null ? null : ('${pick['url']}', '${pick['name'] ?? ''}');
  }

  /// Names for when the core is missing; a getter, so each follows the
  /// interface language shown.
  static Map<String, String> get _names => {
        'zh-Hans': tr('Chinese (Simplified)'),
        'zh-CN': tr('Chinese (China)'),
        'zh-Hant': tr('Chinese (Traditional)'),
        'zh-TW': tr('Chinese (Taiwan)'),
        'zh-HK': tr('Chinese (Hong Kong)'),
        'en-US': tr('English (US)'),
        'en-GB': tr('English (UK)'),
        'pt-BR': tr('Portuguese (Brazil)'),
      };

  /// The names worked out so far, null for a tag none could name, all in
  /// the interface language [_namedIn].
  static final _named = <String, String?>{};
  static String _namedIn = '';

  /// Works out the names of [tags] together: one call to the core for a
  /// whole subtitle list, not one per row.
  static void nameAll(Iterable<String> tags) {
    final ui = currentLanguage.tag;
    if (ui != _namedIn) {
      _named.clear();
      _namedIn = ui;
    }
    final asked = {
      for (final t in tags)
        if (!_named.containsKey(t)) t
    }.toList();
    if (asked.isEmpty) return;
    // CLDR's names in the interface language; then Lumtub's own
    // translations; then CLDR's English (Latin has no CLDR names, and
    // Sundanese only a few).
    final names = NativeCore.languageNames(ui, asked);
    final unnamed = <String>[];
    for (final (i, tag) in asked.indexed) {
      final name = names[i] ?? _names[tag] ?? _translatedName(tag);
      _named[tag] = name;
      if (name == null) unnamed.add(tag);
    }
    if (unnamed.isEmpty || ui == 'en') return;
    for (final (i, name) in NativeCore.languageNames('en', unnamed).indexed) {
      _named[unnamed[i]] = name;
    }
  }

  /// [code]'s name in the interface language, else YouTube's own [name]
  /// with the code, else the code.
  static String languageName(String code, [String name = '']) {
    if (code.isEmpty) return code;
    // The first name asked for brings every translation language's with
    // it, so a menu of them is one call to the core.
    final fresh = _named.isEmpty || _namedIn != currentLanguage.tag;
    nameAll([code, if (fresh) ...TranslationLanguage.all.map((l) => l.youtube)]);
    if (_named[code] case final known?) return known;
    final cleaned = name.replaceAll(RegExp(r'\s*\((Original|原始)\)'), '').trim();
    return cleaned.isEmpty ? code : '$cleaned · $code';
  }

  /// The name TranslationLanguage gives [code], a region (es-419, fr-CA)
  /// after it; null when it has none.
  static String? _translatedName(String code) {
    final language = TranslationLanguage.ofTag(code);
    if (language == null) return null;
    final parts = code.replaceAll('_', '-').split('-');
    final name = tr(language.englishName);
    if (parts.length == 1) return name;
    final region = _regionName(parts.last);
    return region == null ? null : tr('{0} ({1})', [name, region]);
  }

  /// The translated name of a region subtag: 419 (Latin America) or one of
  /// explore's countries; null for a script or another subtag.
  static String? _regionName(String subtag) {
    if (subtag == '419') return tr('Latin America');
    final gl = subtag.toUpperCase();
    return ExploreRegion.values.where((r) => r.gl.isNotEmpty && r.gl == gl).firstOrNull?.label;
  }
}

/// [speech] is 语音识别's, made on this computer for a video with none.
enum SubtitleKind { uploaded, automatic, translated, speech }

String formatBytes(int bytes) {
  if (bytes < 1024 * 1024) return '${(bytes / 1024).toStringAsFixed(1)} KB';
  if (bytes < 1024 * 1024 * 1024) return '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB';
  return '${(bytes / (1024 * 1024 * 1024)).toStringAsFixed(2)} GB';
}
