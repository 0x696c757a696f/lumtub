import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:isolate';

import 'package:http/http.dart' as http;

import 'app_directories.dart';
import 'app_log.dart';
import 'background_json.dart';
import 'channel_sort.dart';
import 'l10n/l10n.dart';
import 'library_store.dart';
import 'live_chat_repository.dart';
import 'local_db.dart';
import 'models.dart';
import 'native_core.dart';
import 'process_priority.dart';
import 'process_runner.dart';
import 'stream_resolver.dart';
import 'youtube_listing.dart';

enum SearchFilter {
  all('All', null),
  videos('Videos', 'EgIQAQ%253D%253D'),
  shorts('Shorts', 'EgIQCQ%253D%253D'),
  live('Live', 'EgJAAQ%253D%253D'),
  channels('Channel', 'EgIQAg%253D%253D'),
  playlists('Playlist', 'EgIQAw%253D%253D');

  const SearchFilter(this._label, this.sp);
  final String _label;
  String get label => tr(_label);

  /// YouTube's own filter parameter, as its results page URL carries it.
  final String? sp;
}

/// The tabs of a channel page; [path] is the channel URL's tab, null for
/// posts, which yt-dlp does not list.
enum ChannelTab {
  videos('Videos', '/videos'),
  shorts('Shorts', '/shorts'),
  live('Live', '/streams'),
  releases('Releases', '/releases'),
  playlists('Playlist', '/playlists'),
  podcasts('Podcasts', '/podcasts'),
  posts('Community', null);

  const ChannelTab(this._label, this.path);
  final String _label;
  String get label => tr(_label);
  final String? path;
}

/// A listing read a page at a time from one source, such as one yt-dlp
/// process. Each page continues where the last stopped, so scrolling through
/// n results costs O(n) instead of re-fetching earlier pages.
class Listing {
  Listing(this._open, {this.channel, this.timeout = const Duration(seconds: 60)});

  final Stream<String> Function() _open;

  /// Filled in on videos, for listings that leave the channel out.
  final ChannelRef? channel;
  final Duration timeout;

  // A source left unread stays open: a page of YouTube's web API waits as
  // a paused reader holding one page, and a yt-dlp process ends by itself
  // when left unread ([VideoRepository.listingIdle]). Closing the source
  // here instead made every later page read all the earlier ones again: a
  // signed-in playlist of 1,700 videos asked YouTube for up to 17 pages on
  // each scroll (discussion #465): O(k) pages for the k-th page, O(n²) in
  // all for n entries. Each page is now read once: O(n) in all.

  StreamIterator<String>? _lines;

  /// Lines read from the source so far, kept or not.
  int _read = 0;
  int _found = 0;
  bool _done = false;

  bool get done => _done;

  /// The error that ended the listing after its first entries, which
  /// otherwise reads as its end: a list with nothing left to show after
  /// its filters reports it instead of calling itself empty.
  Object? lateError;

  /// A listing made once [make] has what it needs, such as search words
  /// to translate first.
  static Listing deferred(Future<Listing> Function() make) => Listing(() async* {
        yield* (await make())._open();
      });

  /// This listing with its lines passed through [refine] first, such as
  /// to keep only videos in one language.
  Listing refined(Stream<String> Function(Stream<String> lines) refine) =>
      Listing(() => refine(_open()), channel: channel, timeout: timeout);

  /// This listing, then [then]'s once this one ends, such as a wider
  /// search after a narrow one ran out; [switched] is called between.
  Listing followedBy(Listing Function() then, {void Function()? switched}) => Listing(() async* {
        yield* _open();
        switched?.call();
        yield* then()._open();
      }, channel: channel, timeout: timeout);

  /// This listing, or [other]'s when this one fails with an [E] before its
  /// first line, such as an order the source does not offer.
  Listing onFailure<E extends Object>(Listing Function() other) => Listing(() async* {
        var any = false;
        try {
          await for (final line in _open()) {
            any = true;
            yield line;
          }
        } on E {
          if (any) rethrow;
          yield* other()._open();
        }
      }, channel: channel, timeout: timeout);

  /// Up to [count] more entries, each a [VideoItem] or [ChannelResult].
  /// Fails when the source ends with an error before listing anything or
  /// stalls; other errors after the first entries end the listing.
  Stream<Object> next(int count) async* {
    if (_done) return;
    var lines = _lines;
    if (lines == null) {
      lines = _lines = StreamIterator(_open());
      // Reopened after [interrupt]: past what was already shown.
      for (var skip = _read; skip > 0; skip--) {
        if (!await _move(lines)) return;
      }
    }
    var taken = 0;
    while (taken < count) {
      if (!await _move(lines)) return;
      _read++;
      var entry = parseListingEntry(lines.current);
      if (entry == null) continue;
      final ref = channel;
      if (entry is VideoItem && ref != null) entry = entry.withChannel(ref);
      _found++;
      taken++;
      yield entry;
    }
  }

  /// The next line, false at the end; see [next] for which errors fail.
  Future<bool> _move(StreamIterator<String> lines) async {
    final bool more;
    try {
      more = await lines.moveNext().timeout(timeout,
          onTimeout: () => throw TimeoutException(tr('yt-dlp timed out loading')));
    } catch (e) {
      close();
      if (_found == 0 || e is TimeoutException) rethrow;
      lateError = e;
      return false;
    }
    // Ended by [interrupt], which leaves the listing to go on later.
    if (!more && identical(lines, _lines)) _done = true;
    return more;
  }

  /// Stops reading now: the source is closed (a language check stops
  /// asking about further videos) and the next [next] opens it again past
  /// what was already read. A [next] still reading ends at once.
  void interrupt() {
    final lines = _lines;
    _lines = null;
    unawaited(lines?.cancel().catchError(_unread));
  }

  void close() {
    _done = true;
    unawaited(_lines?.cancel().catchError(_unread));
  }

  /// An error the source ends with after it was closed, such as a channel
  /// yt-dlp could not find while it was being waited for: nobody reads
  /// the listing any more, and left alone it would be an unhandled error.
  static void _unread(Object _) {}
}

class VideoRepository {
  VideoRepository(String ytDlpPath,
      {this.cacheDirectory,
      this.deno,
      this.toolDirectories = const [],
      this.proxy,
      http.Client? client})
      : _ytDlpPath = ytDlpPath,
        web = client == null ? null : YoutubeListing(client);

  /// The yt-dlp run for each request. Set to a newer one installed while
  /// the app runs, it takes over everywhere from the next request on.
  String get ytDlpPath => _ytDlpPath;
  String _ytDlpPath;
  set ytDlpPath(String path) {
    _ytDlpPath = path;
    streams.ytDlpPath = path;
    liveChat.ytDlpPath = path;
  }

  final String? cacheDirectory;

  /// Deno for YouTube's JavaScript challenges.
  final String? deno;

  /// Put before PATH for yt-dlp, so it finds Deno even though
  /// [Platform.environment] still holds the PATH from before the app
  /// added them.
  final List<String> toolDirectories;

  /// yt-dlp's `--proxy` value at the time of each call, see
  /// `NetworkProxy.ytDlpValue`.
  final String? Function()? proxy;

  /// Reads search results and channel tabs from YouTube's web API, with
  /// yt-dlp as the fallback; null lists everything with yt-dlp.
  final YoutubeListing? web;

  List<String> get _proxyArguments {
    final value = proxy?.call();
    return value == null ? const [] : ['--proxy', value];
  }

  /// Resolves videos for playback ahead of libmpv.
  late final StreamResolver streams = StreamResolver(
    ytDlpPath,
    cacheDirectory: cacheDirectory,
    deno: deno,
    proxy: proxy,
    infoDirectory: Directory(cacheDirectory == null
        ? '${Directory.systemTemp.path}${Platform.pathSeparator}lumtub-info'
        : '${cacheDirectory!}${Platform.pathSeparator}..${Platform.pathSeparator}temp${Platform.pathSeparator}info'),
    environment: _environment,
  );

  /// Read-only chat replay, written under this repository's configured cache.
  late final LiveChatRepository liveChat = LiveChatRepository(
    ytDlpPath,
    cacheDirectory: cacheDirectory,
    deno: deno,
    proxy: proxy,
    environment: _environment,
  );

  static const pageSize = 20;

  /// [text] with the words of any search address in it left out, for the
  /// log, which never holds search terms (REQUIREMENTS.md section 19).
  /// Linear in the length of [text].
  static String withoutSearchWords(String text) => text.replaceAll(_searchWords, r'search_query=…');
  static final _searchWords = RegExp(r'search_query=[^&\s"\x27:]*');

  /// YouTube's results page for [query], which lists channels as well as
  /// videos; `sp` is YouTube's own filter parameter.
  static String searchUrl(String query, {SearchFilter filter = SearchFilter.all, String? sp}) {
    final params = sp ?? filter.sp;
    return 'https://www.youtube.com/results?search_query=${Uri.encodeQueryComponent(query)}${params == null ? '' : '&sp=$params'}';
  }

  /// yt-dlp arguments that print a listing's entries one per line as they
  /// arrive. `--lazy-playlist` matters: without it yt-dlp collects the whole
  /// listing before printing anything.
  List<String> listingArguments(String url, {String? cookies}) => [
        '--no-warnings',
        '--skip-download',
        if (cacheDirectory != null) ...['--cache-dir', cacheDirectory!],
        if (cookies != null) ...['--cookies', cookies],
        ..._proxyArguments,
        '--extractor-retries',
        '3',
        '--flat-playlist',
        '--lazy-playlist',
        '--extractor-args',
        'youtubetab:approximate_date',
        '--dump-json',
        '--',
        url,
      ];

  /// Search results; one yt-dlp process serves every page. [region] is
  /// YouTube's country code (`gl`) to search as from, if not the one the
  /// connection gives.
  Listing search(String query,
      {SearchFilter filter = SearchFilter.all, String? sp, String? region, String? hl}) {
    final url = searchUrl(query.trim(), filter: filter, sp: sp);
    Stream<String> ytDlp() => region == null || region.isEmpty
        ? _lines(listingArguments(url))
        : _regionLines(url, region);
    final web = this.web;
    if (web == null || !YoutubeListing.available) return Listing(ytDlp);
    return Listing(() => YoutubeListing.orElse(
        () => web.search(query.trim(), sp: sp ?? filter.sp, region: region, hl: hl), ytDlp,
        videos: true));
  }

  /// The upcoming live streams of country [region], named in [hl]
  /// ([YoutubeListing.upcomingLive]); none where YouTube's pages cannot be
  /// read, as yt-dlp lists no such page.
  Listing upcomingLive({String? region, String? hl}) {
    final web = this.web;
    return Listing(() => web == null || !YoutubeListing.available
        ? const Stream<String>.empty()
        : web.upcomingLive(region: region, hl: hl));
  }

  /// The videos [first] finds, or a search for [query] when it finds none
  /// or fails.
  Listing videosOr(Future<List<VideoItem>> Function() first, String query) =>
      Listing(() => YoutubeListing.orElse(() async* {
            for (final item in await first()) {
              yield jsonEncode(item.toJson());
            }
          }, () => search(query, filter: SearchFilter.videos)._open()));

  /// Several searches at once, a few results of each in turn, for a mix
  /// of zones. A search that fails drops out; the mix fails only if all do.
  Listing searchMix(List<String> queries, {String? sp, String? region, String? hl}) =>
      Listing(() => interleave(
          [for (final q in queries) () => search(q, sp: sp, region: region, hl: hl)._open()]));

  /// Lines from each of [sources] in turn, up to [run] at a time from each.
  /// Up to [parallel] sources are read at once and a source with nothing
  /// ready yet is passed over, so one slow search holds back no other;
  /// the next source starts when one ends. Each source reads at most
  /// [ahead] lines before it waits to be taken from.
  static Stream<String> interleave(List<Stream<String> Function()> sources,
      {int run = 3, int parallel = 4, int ahead = 40}) async* {
    final pending = [...sources];
    final feeds = <_Feed>[];
    var signal = Completer<void>();
    void wake() {
      if (!signal.isCompleted) signal.complete();
    }

    void start() {
      while (feeds.length < parallel && pending.isNotEmpty) {
        feeds.add(_Feed(pending.removeAt(0)(), ahead, wake));
      }
    }

    Object? lastError;
    var yielded = false;
    var i = 0;
    try {
      start();
      while (feeds.isNotEmpty) {
        _Feed? ready;
        for (var k = 0; k < feeds.length; k++) {
          final feed = feeds[(i + k) % feeds.length];
          if (feed.lines.isNotEmpty || feed.ended) {
            i = (i + k) % feeds.length;
            ready = feed;
            break;
          }
        }
        if (ready == null) {
          await signal.future;
          signal = Completer<void>();
          continue;
        }
        var taken = 0;
        while (taken < run && ready.lines.isNotEmpty) {
          taken++;
          yielded = true;
          yield ready.take();
        }
        if (ready.ended && ready.lines.isEmpty) {
          lastError = ready.error ?? lastError;
          feeds.removeAt(i);
          start();
        } else {
          i++;
        }
        if (feeds.isNotEmpty) i %= feeds.length;
      }
      if (!yielded && lastError != null) Error.throwWithStackTrace(lastError, StackTrace.current);
    } finally {
      for (final feed in feeds) {
        await feed.cancel();
      }
    }
  }

  /// YouTube takes the country from the PREF cookie, as its own location
  /// setting saves it. Each process gets a cookie file of its own with
  /// nothing else in it, removed afterwards, so no visitor id is kept.
  Stream<String> _regionLines(String url, String region) async* {
    final directory = Directory(cacheDirectory == null
        ? '${Directory.systemTemp.path}${Platform.pathSeparator}lumtub-region'
        : '${cacheDirectory!}${Platform.pathSeparator}..${Platform.pathSeparator}temp${Platform.pathSeparator}region');
    await directory.create(recursive: true);
    final file = File(
        '${directory.path}${Platform.pathSeparator}${DateTime.now().microsecondsSinceEpoch}-${_cookieFiles++}.txt');
    await file.writeAsString(regionCookies(region));
    try {
      yield* _lines(listingArguments(url, cookies: file.path));
    } finally {
      try {
        await file.delete();
      } on FileSystemException {
        // Left for 清理缓存.
      }
    }
  }

  static int _cookieFiles = 0;

  /// A Netscape cookie file holding only YouTube's PREF with country [gl].
  static String regionCookies(String gl) =>
      '# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t2147483647\tPREF\tgl=${gl.toUpperCase()}&hl=en\n';

  /// [channel]'s uploads, newest first.
  Listing channelVideos(ChannelRef channel) => channelTab(channel, ChannelTab.videos);

  /// The uploads of the channel with YouTube handle [handle] (without
  /// the @), newest first, through yt-dlp: no channel id needed.
  Listing handleVideos(String handle) =>
      _listing('https://www.youtube.com/@${Uri.encodeComponent(handle)}/videos');

  /// Searches for [queries] and the uploads of [channels] (by id when
  /// known, else by handle), a few of each in turn: a search and a
  /// channel alternate while both last. One that fails drops out.
  Listing searchAndChannels(List<String> queries, List<({String handle, String? id})> channels,
      {String? sp, String? region, String? hl}) {
    final searches = [
      for (final q in queries) () => search(q, sp: sp, region: region, hl: hl)._open()
    ];
    final uploads = [
      for (final c in channels)
        switch (c.id) {
          final id? => () => channelVideos(ChannelRef(id, c.handle))._open(),
          null => () => handleVideos(c.handle)._open(),
        }
    ];
    return Listing(() => interleave([
          for (var i = 0; i < searches.length || i < uploads.length; i++) ...[
            if (i < uploads.length) uploads[i],
            if (i < searches.length) searches[i],
          ]
        ]));
  }

  /// One tab of [channel]: uploads, Shorts, live streams, releases,
  /// playlists or podcasts. [onTabs] hears which tabs the channel has, when
  /// YouTube's answer says. A [sort] the tab does not offer, or any but
  /// the newest first when yt-dlp lists the tab, ends in
  /// [MissingChannelSort] before the first line.
  Listing channelTab(ChannelRef channel, ChannelTab tab,
      {ChannelSort sort = ChannelSort.latest, void Function(Set<ChannelTab>)? onTabs}) {
    final url = '${channel.url}${tab.path ?? '/videos'}';
    final web = this.web;
    final name = sort.youtubeName;
    // yt-dlp lists a tab newest first only; another order is then made by
    // the caller from that.
    final unordered = sort != ChannelSort.latest && name != null;
    Stream<String> ytDlp() =>
        unordered ? Stream.error(MissingChannelSort(name)) : _lines(listingArguments(url));
    if (web != null && YoutubeListing.available && YoutubeListing.hasTab(tab)) {
      return Listing(
          () => YoutubeListing.orElse(
              () => web.channelTab(channel.id, tab, sort: sort, onTabs: onTabs), ytDlp),
          channel: channel);
    }
    if (unordered) return Listing(ytDlp, channel: channel);
    if (tab != ChannelTab.playlists && tab != ChannelTab.podcasts) {
      return _listing(url, channel: channel);
    }
    return Listing(() => _expandingLines(url), channel: channel);
  }

  /// A playlists tab split into shelves ("Created playlists", "Saved
  /// playlists") lists each shelf only as a link to its own page, which
  /// --flat-playlist does not follow; those pages are listed in their turn.
  Stream<String> _expandingLines(String url) async* {
    final followed = <String>{};
    await for (final line in _lines(listingArguments(url))) {
      final shelf = shelfUrl(line);
      if (shelf == null) {
        yield line;
      } else if (followed.add(shelf)) {
        yield* _lines(listingArguments(shelf));
      }
    }
  }

  /// The URL of a channel tab shelf that a flat listing line links to, or
  /// null when the line is an entry itself.
  static String? shelfUrl(String line) {
    try {
      final data = jsonDecode(line);
      if (data is! Map) return null;
      final url = data['url']?.toString() ?? '';
      final uri = Uri.tryParse(url);
      if (uri == null || uri.host != 'www.youtube.com' || uri.queryParameters.containsKey('list')) {
        return null;
      }
      final path = uri.path;
      return (path.endsWith('/playlists') || path.endsWith('/podcasts')) &&
              uri.queryParameters.isNotEmpty
          ? url
          : null;
    } catch (_) {
      return null;
    }
  }

  /// The videos of a YouTube playlist; read through [signedIn] first when
  /// given, and signed out when that finds nothing.
  Listing playlist(String id, {Stream<String> Function()? signedIn}) {
    final url = 'https://www.youtube.com/playlist?list=$id';
    final web = this.web;
    Stream<String> signedOut() => web == null || !YoutubeListing.available
        ? _lines(listingArguments(url))
        : YoutubeListing.orElse(() => web.playlist(id), () => _lines(listingArguments(url)));
    return Listing(signedIn == null ? signedOut : () => _signedInOr(id, signedIn, signedOut));
  }

  /// The lines of [signedIn], or of [signedOut] when it fails or ends
  /// before its first line: the account's page can come back empty, or the
  /// cookies stay shut, while the list itself is public or unlisted.
  static Stream<String> _signedInOr(
      String id, Stream<String> Function() signedIn, Stream<String> Function() signedOut) async* {
    var any = false;
    try {
      await for (final line in signedIn()) {
        any = true;
        yield line;
      }
    } catch (e) {
      if (any) rethrow;
      logWarn('Signed-in playlist $id failed, reading it signed out: $e');
    }
    if (!any) {
      logInfo('Signed-in playlist $id gave no videos, reading it signed out');
      yield* signedOut();
    }
  }

  /// Videos of [channel] matching [query].
  Listing channelSearch(ChannelRef channel, String query) =>
      _listing('${channel.url}/search?query=${Uri.encodeQueryComponent(query.trim())}',
          channel: channel);

  /// Whether yt-dlp's [error] says a channel has no such tab.
  static bool missingTab(String error) =>
      RegExp(r'This channel does not have an? \w+ tab').hasMatch(error);

  Listing _listing(String url, {ChannelRef? channel}) =>
      Listing(() => _lines(listingArguments(url)), channel: channel);

  /// How long a yt-dlp listing may wait unread before its process ends.
  /// A process waiting for the next page holds ~40 MB, and every list the
  /// user has looked at would keep one; the next page then starts it again
  /// past the lines already given. A start again costs O(n) for the n lines
  /// given (yt-dlp lists them again to get past them), at most once per
  /// [listingIdle] of the user leaving the list alone; reading on without a
  /// pause costs O(1) per line. Settable for tests.
  static Duration listingIdle = const Duration(seconds: 20);

  Stream<String> _lines(List<String> arguments) async* {
    // Lines given so far, which a process started again skips.
    var given = 0;
    while (true) {
      final process = await ProcessTree.start(ytDlpPath, arguments, environment: _environment);
      lowerPriority(process.pid);
      // The last 64 KiB of stderr: enough for the error, bounded however
      // often a warning repeats.
      final stderr = StringBuffer();
      final errors = process.stderr.transform(utf8.decoder).listen((piece) {
        stderr.write(piece);
        if (stderr.length > 128 << 10) {
          final text = stderr.toString();
          stderr
            ..clear()
            ..write(text.substring(text.length - (64 << 10)));
        }
      });
      // Set when the process was ended for sitting unread.
      var parked = false;
      Timer? idle;
      try {
        // Reading pauses while the page is full, which pauses yt-dlp through
        // the pipe until the next page is asked for.
        var lines = 0;
        await for (final line
            in process.stdout.transform(utf8.decoder).transform(const LineSplitter())) {
          if (lines++ < given) continue;
          given++;
          idle = Timer(listingIdle, () {
            parked = true;
            process.kill();
          });
          yield line;
          idle.cancel();
          // What the ended process still had in the pipe may be cut off.
          if (parked) break;
        }
        if (parked) {
          await errors.cancel();
          continue;
        }
        final exitCode = await process.exitCode;
        await errors.cancel();
        if (lines == 0 && exitCode == 0) {
          // An empty list says nothing on the page; the warnings may say why.
          final err = stderr.toString().trim();
          logInfo(withoutSearchWords(
              'yt-dlp listed nothing for ${arguments.isEmpty ? '?' : arguments.last}${err.isEmpty ? '' : ': ${err.length > 500 ? err.substring(err.length - 500) : err}'}'));
        }
        if (exitCode != 0) {
          final err = stderr.toString().trim();
          // A channel without that tab (no videos, no Shorts) has nothing to
          // list; it is not a failure.
          if (missingTab(err)) return;
          throw StateError(
              err.isEmpty ? 'yt-dlp exited with code $exitCode' : withoutSearchWords(err));
        }
        return;
      } finally {
        idle?.cancel();
        process.kill();
      }
    }
  }

  /// The `lang` values yt-dlp accepts; any other stops the extraction.
  static const _metadataLanguages = {
    'af',
    'az',
    'id',
    'ms',
    'bs',
    'ca',
    'cs',
    'da',
    'de',
    'et',
    'en-IN',
    'en-GB',
    'en',
    'es',
    'es-419',
    'es-US',
    'eu',
    'fil',
    'fr',
    'fr-CA',
    'gl',
    'hr',
    'zu',
    'is',
    'it',
    'sw',
    'lv',
    'lt',
    'hu',
    'nl',
    'no',
    'uz',
    'pl',
    'pt-PT',
    'pt',
    'ro',
    'sq',
    'sk',
    'sl',
    'sr-Latn',
    'fi',
    'sv',
    'vi',
    'tr',
    'be',
    'bg',
    'ky',
    'kk',
    'mk',
    'mn',
    'ru',
    'sr',
    'uk',
    'el',
    'hy',
    'iw',
    'ur',
    'ar',
    'fa',
    'ne',
    'mr',
    'hi',
    'as',
    'bn',
    'pa',
    'gu',
    'or',
    'ta',
    'te',
    'kn',
    'ml',
    'si',
    'th',
    'lo',
    'my',
    'ka',
    'am',
    'km',
    'zh-CN',
    'zh-TW',
    'zh-HK',
    'ja',
    'ko',
  };

  /// yt-dlp arguments for watch-page metadata. Skipping the player JS keeps
  /// this cheaper than the extraction libmpv runs for playback; formats are
  /// not needed here. The title and description come in the app's language
  /// when the uploader translated them, else as written.
  List<String> detailsArguments(String videoId) => [
        '--no-warnings',
        '--skip-download',
        if (cacheDirectory != null) ...['--cache-dir', cacheDirectory!],
        '--no-playlist',
        ..._proxyArguments,
        '--ignore-no-formats-error',
        '--extractor-args',
        ['youtube:player_skip=js', if (_metadataLanguages.contains(youtubeHl)) 'lang=$youtubeHl']
            .join(';'),
        '--dump-json',
        '--',
        'https://www.youtube.com/watch?v=$videoId',
      ];

  Future<VideoDetails> details(String videoId) async {
    final result = await runWithTimeout(ytDlpPath, detailsArguments(videoId),
        timeout: const Duration(seconds: 45), environment: _environment);
    final output = result.stdout.toString().trim();
    if (result.exitCode != 0 || output.isEmpty) {
      final err = result.stderr.toString().trim();
      throw StateError(err.isEmpty ? 'yt-dlp exited with code ${result.exitCode}' : err);
    }
    final data = await decodeJsonInBackground(const LineSplitter().convert(output).last);
    if (data is! Map<String, dynamic>) throw const FormatException('Unexpected yt-dlp output');
    return VideoDetails.fromJson(data);
  }

  /// The environment yt-dlp runs in, for downloads started elsewhere.
  Map<String, String> get processEnvironment => _environment;

  Map<String, String> get _environment {
    // Windows names it "Path"; keep one entry under its own spelling.
    final pathKey = Platform.environment.keys
        .firstWhere((key) => key.toUpperCase() == 'PATH', orElse: () => 'PATH');
    return {
      ...Platform.environment,
      if (toolDirectories.isNotEmpty)
        pathKey: [...toolDirectories, Platform.environment[pathKey] ?? '']
            .join(Platform.isWindows ? ';' : ':'),
      // yt-dlp prints paths and titles in UTF-8, not the Windows code page.
      'PYTHONUTF8': '1',
      'PYTHONIOENCODING': 'utf-8',
      if (cacheDirectory != null) ...{
        'TMP': '${cacheDirectory!}${Platform.pathSeparator}..${Platform.pathSeparator}temp',
        'TEMP': '${cacheDirectory!}${Platform.pathSeparator}..${Platform.pathSeparator}temp',
      },
    };
  }
}

/// How many watched videos the history keeps.
const historyLimit = 5000;

class HistoryStore {
  HistoryStore(this.directories);
  final AppDirectories directories;

  late File file;
  final List<VideoItem> items = [];

  /// When each video in [items] was last played, by id; entries saved by
  /// an older Lumtub have none.
  final Map<String, DateTime> watched = {};
  final _writes = WriteQueue();
  Timer? _saveTimer;

  /// With the Rust core the history is kept in `data/lumtub.db`; a
  /// watch_history.json from an earlier version is read into it once and
  /// then left as it was.
  LocalDb? _db;

  /// Each entry's body as last made, with the time it carries.
  final _bodies = Expando<(DateTime?, String)>('history');

  /// Where each id is in [items], made again after [items] moved.
  final _positions = <String, int>{};
  bool _moved = true;

  /// Counts every change to [items], so a view of them knows when to look again.
  int revision = 0;

  /// Where [id] is in [items], or -1.
  int indexOf(String id) {
    if (_moved) {
      _positions.clear();
      for (final (i, item) in items.indexed) {
        _positions.putIfAbsent(item.id, () => i);
      }
      _moved = false;
    }
    return _positions[id] ?? -1;
  }

  /// The entry for [id], if it is in the history.
  VideoItem? byId(String id) {
    final at = indexOf(id);
    return at < 0 ? null : items[at];
  }

  Future<void> initialize() async {
    file = File('${directories.data.path}${Platform.pathSeparator}watch_history.json');
    final db = _db = LocalDb.enabled ? LocalDb.beside(file) : null;
    if (db == null) return _readJson();
    try {
      final found = await db.read(const ['history']);
      if (found.meta['history'] == '1') {
        for (final (_, body) in found.lists['history'] ?? const <(String, Object?)>[]) {
          _add(body);
        }
        if (items.length > historyLimit) items.removeRange(historyLimit, items.length);
        return;
      }
    } on LocalDbException catch (e) {
      if (e.setAside == null) {
        logError('Could not read the history database, using watch_history.json for now', e);
        _db = null;
        return _readJson();
      }
      logError('The history database was damaged, reading watch_history.json again', e);
    }
    await _readJson();
    try {
      await _writeDb(db);
      logInfo('The watch history is now kept in lumtub.db');
    } on LocalDbException catch (e) {
      logError('Could not move the watch history into lumtub.db', e);
    }
  }

  void _add(Object? value) {
    try {
      if (value is Map<String, dynamic>) {
        final item = VideoItem.fromJson(value);
        items.add(item);
        _moved = true;
        revision++;
        if (DateTime.tryParse('${value['watched_at'] ?? ''}') case final at?) {
          watched[item.id] = at.toLocal();
        }
      }
    } catch (e) {
      logWarn('Skipped an unreadable history entry: $e');
    }
  }

  Future<void> _writeDb(LocalDb db) {
    String body(VideoItem item) {
      final at = watched[item.id];
      final made = _bodies[item];
      if (made != null && made.$1 == at) return made.$2;
      final text = at == null
          ? encodedItem(item)
          : jsonEncode({...item.toJson(), 'watched_at': at.toUtc().toIso8601String()});
      _bodies[item] = (at, text);
      return text;
    }

    return db.write({
      'history': [for (final item in items) (item.id, body(item))],
    }, meta: const {
      'history': '1'
    });
  }

  Future<void> _readJson() async {
    if (!await file.exists()) return;
    try {
      final data = await decodeJsonInBackground(await file.readAsString());
      if (data is! List) throw const FormatException('The history is not a list');
      for (final value in data) {
        _add(value);
      }
      if (items.length > historyLimit) items.removeRange(historyLimit, items.length);
    } catch (e) {
      items.clear();
      watched.clear();
      _moved = true;
      revision++;
      await setBrokenFileAside(file, e);
    }
  }

  Future<void> clear() {
    items.clear();
    _moved = true;
    revision++;
    watched.clear();
    return _saveNow();
  }

  /// Forgets the videos with these ids.
  Future<void> remove(Set<String> ids) {
    items.removeWhere((item) => ids.contains(item.id));
    _moved = true;
    revision++;
    watched.removeWhere((id, _) => ids.contains(id));
    return _saveNow();
  }

  /// Sets the live status of the videos with these ids.
  Future<void> setLiveStatus(Map<String, String?> states) {
    for (final (i, item) in items.indexed) {
      if (states.containsKey(item.id)) items[i] = item.withLiveStatus(states[item.id]);
    }
    revision++;
    return _saveNow();
  }

  /// Puts [item] first. The file follows after a moment, so videos played
  /// one after another are one write; [flush] writes it at once.
  Future<void> record(VideoItem item) {
    items.removeWhere((other) => other.id == item.id);
    items.insert(0, item);
    _moved = true;
    revision++;
    watched[item.id] = DateTime.now();
    if (items.length > historyLimit) {
      for (final old in items.skip(historyLimit)) {
        watched.remove(old.id);
      }
      items.removeRange(historyLimit, items.length);
    }
    _saveTimer?.cancel();
    _saveTimer = Timer(const Duration(milliseconds: 300), () => unawaited(_saveNow()));
    return Future.value();
  }

  /// Puts what is now known of a remembered video, such as the title and
  /// channel of one opened from a link, in its place in the history.
  Future<void> update(VideoItem item) {
    final at = indexOf(item.id);
    if (at < 0) return Future.value();
    items[at] = item;
    revision++;
    _saveTimer?.cancel();
    _saveTimer = Timer(const Duration(milliseconds: 300), () => unawaited(_saveNow()));
    return Future.value();
  }

  /// Gives a remembered video the length its player found, when the list
  /// it came from had none.
  Future<void> fillDuration(String id, int seconds) {
    final at = indexOf(id);
    if (at < 0 || items[at].duration != null) return Future.value();
    items[at] = items[at].withDuration(seconds);
    revision++;
    _saveTimer?.cancel();
    _saveTimer = Timer(const Duration(milliseconds: 300), () => unawaited(_saveNow()));
    return Future.value();
  }

  /// Completes when every change so far is on disk.
  Future<void> flush() => _saveNow();

  /// The text is made when the write's turn comes, so it is the latest state.
  Future<void> _saveNow() {
    _saveTimer?.cancel();
    _saveTimer = null;
    return _writes.run(() async {
      if (_db case final db?) {
        try {
          await _writeDb(db);
        } on LocalDbException catch (e) {
          logError('Could not save the watch history', e);
        }
        return;
      }
      try {
        final data = [
          for (final item in items)
            {
              ...item.toJson(),
              if (watched[item.id] case final at?) 'watched_at': at.toUtc().toIso8601String()
            },
        ];
        // A long history is megabytes of text: made away from the UI.
        await writeFileAtomic(file, data.length > 200 ? await _encodeAway(data) : jsonEncode(data));
      } catch (e) {
        logError('Could not save the watch history', e);
      }
    });
  }
}

/// [data] as JSON, made on another isolate; a function of its own so the
/// closure sent there holds nothing but the list.
Future<String> _encodeAway(List<Map<String, dynamic>> data) => Isolate.run(() => jsonEncode(data));

/// One source of [VideoRepository.interleave], read ahead into [lines].
class _Feed {
  _Feed(Stream<String> source, this._ahead, this._wake) {
    _subscription = source.listen(
      (line) {
        lines.add(line);
        if (lines.length >= _ahead) _subscription.pause();
        _wake();
      },
      onError: (Object e) => error = e,
      onDone: () {
        ended = true;
        _wake();
      },
    );
  }

  final int _ahead;
  final void Function() _wake;
  late final StreamSubscription<String> _subscription;
  final lines = <String>[];
  bool ended = false;
  Object? error;

  String take() {
    final line = lines.removeAt(0);
    if (_subscription.isPaused && lines.length < _ahead) _subscription.resume();
    return line;
  }

  // A source closed while it waits can still end with its error, which
  // comes back here: nobody reads it any more.
  Future<void> cancel() => _subscription.cancel().catchError((Object _) {});
}
