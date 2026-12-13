import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;

import '../app_log.dart';
import '../friendly_error.dart';
import '../google_auth.dart';
import '../l10n/l10n.dart';
import '../models.dart';
import '../secure_store.dart';
import '../youtube_account.dart';
import '../youtube_account_feed.dart';
import '../youtube_web_account.dart';
import '../youtube_web_sign_in.dart';
import 'library_controller.dart';

enum AccountState { signedOut, signingIn, signedIn }

/// The YouTube account: copies its subscriptions and playlists into the
/// local library, and makes the likes, comments, playlist saves and
/// subscriptions the user asks for. It acts with the browser sign-in
/// ([web]) when there is one, else with the optional Google sign-in.
/// Playback never uses it, and without it everything else works the same.
class AccountController extends ChangeNotifier {
  AccountController({
    required this.clientFile,
    required this.credentials,
    required http.Client client,
    required this.library,
    required this.notice,
    Future<void> Function(Uri)? openBrowser,
  })  : _client = client,
        _openBrowser = openBrowser;

  /// The user's own OAuth client, when they entered one in settings.
  final File clientFile;

  /// The refresh token and account name, encrypted for this Windows user.
  final SecureJsonFile credentials;
  final LibraryController library;
  final void Function(String message) notice;
  final http.Client _client;
  final Future<void> Function(Uri)? _openBrowser;

  AccountState state = AccountState.signedOut;
  OAuthClientConfig? customClient;
  String? name;

  /// The account's channel picture, an https address.
  String? avatar;
  DateTime? lastSync;
  bool syncing = false;
  String? error;

  /// The scopes of the sign-in; older sign-ins were read-only.
  String? scope;

  /// The account's "liked videos" playlist.
  String? likesPlaylist;

  String? _refreshToken;
  OAuthTokens? _tokens;
  GoogleAuth? _auth;

  /// The client in use: the user's own, else the one built into this copy.
  OAuthClientConfig? get client =>
      customClient ?? (OAuthClientConfig.builtIn.isValid ? OAuthClientConfig.builtIn : null);

  /// Signed in with Google.
  bool get signedIn => state == AccountState.signedIn;

  /// The browser sign-in, which the account acts with first.
  WebInnerTube? web;

  /// The browser sign-in's account name and picture, once read.
  String? webName;
  String? webAvatar;
  bool _webRead = false;

  /// Whether the account acts with the browser sign-in.
  bool get viaWeb => web?.signedIn ?? false;

  /// Whether either sign-in is there to act with.
  bool get active => viaWeb || signedIn;

  /// Whether likes, comments, saves and subscriptions can be made.
  bool get canAct => viaWeb || canWrite;

  /// The name and picture of the account acted with.
  String? get accountName => viaWeb ? webName ?? name : name;
  String? get accountAvatar => viaWeb ? webAvatar ?? avatar : avatar;

  AccountApi get _actor => viaWeb ? WebAccountApi(web!) : _api;

  /// The browser sign-in changed: it reads the account's name and picture,
  /// and a [fresh] sign-in copies the account into the library, as a Google
  /// sign-in does.
  void webChanged({bool fresh = false}) {
    if (!viaWeb) {
      webName = webAvatar = null;
      _webRead = false;
      _ratings.clear();
      _loadedRatings.clear();
      notifyListeners();
      return;
    }
    if (_webRead && !fresh) return;
    _webRead = true;
    _ratings.clear();
    _loadedRatings.clear();
    unawaited(() async {
      try {
        final me = await WebAccountApi(web!).me();
        webName = me.name;
        webAvatar = me.avatar;
        notifyListeners();
        if (fresh) await sync(likes: me.likes);
      } catch (e) {
        logWarn('Could not read the browser sign-in\'s account: $e');
      }
    }());
  }

  /// Makes the browser sign-in act as another channel of the account, by
  /// [change], then reads its name and picture and copies it into the
  /// library. With [dropPrevious], the subscriptions of the channel acted
  /// as until now leave the library, except those the new one has too; on
  /// YouTube nothing changes.
  Future<void> switchChannel(void Function() change, {bool dropPrevious = true}) async {
    if (!viaWeb || syncing) return;
    List<ChannelRef>? previous;
    if (dropPrevious) {
      try {
        previous = await _actor.subscriptions();
      } catch (e) {
        logWarn("Could not read the previous channel's subscriptions: $e");
      }
    }
    change();
    if (!viaWeb) return;
    _webRead = true;
    _ratings.clear();
    _loadedRatings.clear();
    try {
      final me = await WebAccountApi(web!).me();
      webName = me.name;
      webAvatar = me.avatar;
      notifyListeners();
      await sync(likes: me.likes, replacing: previous);
    } catch (e) {
      logWarn("Could not read the browser sign-in's channel: $e");
    }
  }

  /// Signed in with the permission to like, comment, save and subscribe.
  bool get canWrite => signedIn && canWriteWith(scope);

  Future<void> load() async {
    try {
      if (await clientFile.exists()) {
        customClient = OAuthClientConfig.fromJson(jsonDecode(await clientFile.readAsString()));
      }
    } catch (_) {
      customClient = null;
    }
    final saved = await credentials.read();
    final token = saved?['refresh_token'];
    if (token is String && token.isNotEmpty) {
      _refreshToken = token;
      name = saved?['name']?.toString();
      avatar = saved?['avatar']?.toString();
      lastSync = DateTime.tryParse(saved?['last_sync']?.toString() ?? '');
      scope = saved?['scope']?.toString();
      likesPlaylist = saved?['likes']?.toString();
      state = AccountState.signedIn;
    }
    notifyListeners();
  }

  /// Uses the user's own Google Cloud client; a different client cannot use
  /// the current sign-in, so it signs out first.
  Future<void> setCustomClient(OAuthClientConfig? config) async {
    if (signedIn) await signOut();
    customClient = config;
    if (config == null) {
      if (await clientFile.exists()) await clientFile.delete();
    } else {
      await clientFile.writeAsString(jsonEncode(config.toJson()));
    }
    notifyListeners();
  }

  Future<void> signIn() async {
    final config = client;
    if (config == null || state == AccountState.signingIn) return;
    final auth = _auth = GoogleAuth(config, _client, openBrowser: _openBrowser);
    state = AccountState.signingIn;
    error = null;
    notifyListeners();
    try {
      final tokens = await auth.signIn();
      if (tokens.refreshToken == null) {
        throw OAuthException(tr("Google didn't return long-term credentials. Please try again."));
      }
      _tokens = tokens;
      _refreshToken = tokens.refreshToken;
      scope = tokens.scope ?? youtubeScope;
      final me = await _api.me();
      name = me.name;
      avatar = me.avatar;
      likesPlaylist = me.likes;
      state = AccountState.signedIn;
      await _save();
      notifyListeners();
      notice(tr('Signed in as {0}', [me.name]));
      unawaited(sync(likes: me.likes));
    } catch (e) {
      logError('Google sign-in failed', e);
      _tokens = null;
      _refreshToken = null;
      state = AccountState.signedOut;
      error = '$e';
      notifyListeners();
    } finally {
      if (_auth == auth) _auth = null;
    }
  }

  Future<void> cancelSignIn() async => _auth?.cancel();

  /// Revokes the grant at Google when reachable and deletes the local
  /// credentials. Imported channels and playlists stay in the library.
  /// [reason] is shown as why it is signed out.
  Future<void> signOut({String? reason}) async {
    final token = _refreshToken;
    _refreshToken = null;
    _tokens = null;
    name = null;
    avatar = null;
    lastSync = null;
    scope = null;
    likesPlaylist = null;
    error = reason;
    state = AccountState.signedOut;
    notifyListeners();
    await credentials.delete();
    final config = client;
    if (token != null && config != null) await GoogleAuth(config, _client).revoke(token);
  }

  /// Follows every subscribed channel and mirrors the account's playlists,
  /// including liked videos, into the local library.
  /// With [replacing], the subscriptions of another channel copied before,
  /// those of them the account no longer has leave the library.
  Future<void> sync({String? likes, List<ChannelRef>? replacing}) async {
    if (!active || syncing) return;
    syncing = true;
    error = null;
    notifyListeners();
    try {
      final web = viaWeb;
      final api = _actor;
      final channels = await api.subscriptions();
      final added = library.followAll(channels);
      if (replacing != null) {
        final kept = {for (final c in channels) c.id};
        final removed = library.unfollowAll({for (final c in replacing) c.id}.difference(kept));
        logInfo('YouTube sync: $removed subscriptions of the previous channel removed');
      }
      var likesId = likes;
      // Sign-ins from before the picture was kept learn it at their next sync.
      if (web) {
        likesId ??= YoutubeAccountFeed.likedId;
      } else if (likesId == null || avatar == null) {
        final me = await api.me();
        likesId ??= me.likes;
        name = me.name;
        avatar = me.avatar;
        notifyListeners();
      }
      likesPlaylist = likesId;
      // A playlist page YouTube refuses leaves the subscriptions and Liked
      // videos synced all the same.
      List<RemotePlaylist>? remote;
      try {
        remote = await api.playlists();
      } catch (e) {
        logWarn('YouTube sync: could not read the playlists: $e');
      }
      final mirrored = <String, ({String name, List<VideoItem> items})>{};
      if (likesId != null) {
        mirrored[likesId] = (name: tr('Liked videos'), items: await api.playlistItems(likesId));
      }
      for (final playlist in remote ?? const <RemotePlaylist>[]) {
        mirrored[playlist.id] = (
          name: playlist.title,
          items: playlist.count == 0 ? const [] : await api.playlistItems(playlist.id)
        );
      }
      if (remote != null) {
        library.mirrorRemotePlaylists(mirrored);
      } else {
        // The copies made at earlier syncs stay while the list is unread.
        for (final MapEntry(key: id, value: (:name, :items)) in mirrored.entries) {
          library.mirrorRemotePlaylist(id, name, items);
        }
      }
      lastSync = DateTime.now();
      if (!web) await _save();
      logInfo('YouTube sync done: ${channels.length} subscriptions, ${mirrored.length} playlists');
      notice(tr('Sync complete: {0} subscriptions ({1} new), {2} playlists',
          [channels.length, added, mirrored.length]));
    } catch (e) {
      logError('YouTube sync failed', e);
      if (!(e is OAuthException && e.revoked)) error = '$e';
    } finally {
      syncing = false;
      notifyListeners();
    }
  }

  /// Deletes the copies of the account's playlists, Liked videos among
  /// them, that syncing made in the library; the user's own lists stay.
  void forgetSynced() {
    likesPlaylist = null;
    library.mirrorRemotePlaylists(const {});
    notifyListeners();
  }

  /// The liked videos copied from YouTube, for recommendations.
  List<VideoItem> get likedVideos {
    final id = likesPlaylist;
    if (id == null) return const [];
    return library.playlists
            .where((p) => p.id == '${LibraryController.remotePrefix}$id')
            .firstOrNull
            ?.items ??
        const [];
  }

  final _ratings = <String, VideoRating>{};
  final _loadedRatings = <String, VideoRating>{};

  /// How the account rated [videoId], once [loadRating] has asked.
  VideoRating? ratingOf(String videoId) => _ratings[videoId];

  /// What [videoId]'s [rating] count gains or loses from the rating
  /// pressed here since the count was read.
  /// Videos whose uploader turned rating off, learned when rating failed.
  final _ratingOff = <String>{};
  bool ratingOff(String videoId) => _ratingOff.contains(videoId);

  int ratingChange(String videoId, VideoRating rating) {
    final now = _ratings[videoId] ?? VideoRating.none;
    final loaded = _loadedRatings[videoId] ?? VideoRating.none;
    return (now == rating ? 1 : 0) - (loaded == rating ? 1 : 0);
  }

  Future<void> loadRating(String videoId) async {
    if (!canAct || _ratings.containsKey(videoId)) return;
    try {
      _ratings[videoId] = _loadedRatings[videoId] = await _actor.rating(videoId);
      notifyListeners();
    } catch (e) {
      logWarn('Could not read the like status: $e');
    }
  }

  /// Likes or dislikes [item], or takes the rating back when it is already
  /// [rating].
  Future<void> rate(VideoItem item, VideoRating rating) async {
    if (!_writable()) return;
    final previous = _ratings[item.id] ?? VideoRating.none;
    final next = previous == rating ? VideoRating.none : rating;
    _ratings[item.id] = next;
    notifyListeners();
    try {
      await _actor.rate(item.id, next);
      _mirrorLike(item, next == VideoRating.like);
      notice(switch (next) {
        VideoRating.like => tr('Liked'),
        VideoRating.dislike => tr('Disliked. YouTube will show fewer similar recommendations'),
        VideoRating.none => tr('Canceled'),
      });
    } catch (e) {
      _ratings[item.id] = previous;
      if (e is YouTubeApiException && e.reason == 'videoRatingDisabled') {
        _ratingOff.add(item.id);
        notice('$e');
        notifyListeners();
        return;
      }
      _failed(tr('Action failed'), e);
    }
  }

  /// Keeps the local copy of 喜欢的视频 in step with a like.
  void _mirrorLike(VideoItem item, bool liked) {
    final id = likesPlaylist;
    if (id == null) return;
    final playlist =
        library.playlists.where((p) => p.id == '${LibraryController.remotePrefix}$id').firstOrNull;
    if (playlist == null) return;
    final others = playlist.items.where((v) => v.id != item.id).toList();
    library.mirrorRemotePlaylist(id, playlist.name, liked ? [item, ...others] : others);
  }

  /// Posts [text] under [videoId], or as a reply to [parentId]. Returns
  /// whether it was posted. The browser sign-in writes in the comment box
  /// the comments page named: [createParams] for the video's,
  /// [replyParams] for the comment's.
  Future<bool> postComment(
      {required String videoId,
      required String text,
      String? parentId,
      String? createParams,
      String? replyParams}) async {
    if (!_writable() || text.trim().isEmpty) return false;
    final params = parentId == null ? createParams : replyParams;
    try {
      if (viaWeb && (params != null || !canWrite)) {
        if (params == null) throw StateError(tr('YouTube did not offer a comment box here'));
        await WebAccountApi(web!).comment(params, text.trim(), reply: parentId != null);
      } else if (parentId == null) {
        await _api.comment(videoId, text.trim());
      } else {
        await _api.reply(parentId, text.trim());
      }
      notice(parentId == null ? tr('Comment posted') : tr('Reply posted'));
      return true;
    } catch (e) {
      _failed(tr("Couldn't post"), e);
      return false;
    }
  }

  /// The account's own playlists, for 保存到 YouTube 播放列表.
  Future<List<RemotePlaylist>> remotePlaylists() async {
    if (!_writable()) return const [];
    try {
      return await _actor.playlists();
    } catch (e) {
      _failed(tr("Couldn't read YouTube playlists"), e);
      return const [];
    }
  }

  /// Adds [item] to the account's [playlist], creating the playlist first
  /// when only [newTitle] is given.
  Future<void> saveToPlaylist(VideoItem item, {RemotePlaylist? playlist, String? newTitle}) async {
    if (!_writable()) return;
    try {
      final api = _actor;
      final target = playlist ?? await api.createPlaylist(newTitle!.trim());
      await api.addToPlaylist(target.id, item.id);
      final local = library.playlists
          .where((p) => p.id == '${LibraryController.remotePrefix}${target.id}')
          .firstOrNull;
      library.mirrorRemotePlaylist(
          target.id, target.title, [...?local?.items.where((v) => v.id != item.id), item]);
      notice(tr('Saved to YouTube playlist "{0}"', [target.title]));
    } catch (e) {
      _failed(tr('Save failed'), e);
    }
  }

  /// Copies [items] to the account as a new private playlist named
  /// [name], in this order, and keeps a copy of it in the library as for
  /// the account's other playlists.
  Future<bool> uploadPlaylist(String name, List<VideoItem> items) async {
    if (!_writable() || items.isEmpty) return false;
    try {
      final api = _actor;
      final target = await api.createPlaylist(name.trim());
      final ids = [for (final item in items) item.id];
      if (api is WebAccountApi) {
        await api.addAllToPlaylist(target.id, ids);
      } else {
        // The Google API takes one video a call.
        for (final id in ids) {
          await api.addToPlaylist(target.id, id);
        }
      }
      library.mirrorRemotePlaylist(target.id, target.title, items);
      notice(tr('Uploaded to YouTube as the private playlist "{0}"', [target.title]));
      return true;
    } catch (e) {
      _failed(tr('Upload failed'), e);
      return false;
    }
  }

  /// Whether the account's playlist [playlistId] can be put in order from
  /// here: with the browser sign-in, and not Liked videos, whose order is
  /// the order of the likes.
  bool canReorder(String playlistId) => viaWeb && playlistId != likesPlaylist && playlistId != 'LL';

  /// Puts the account's playlist [playlistId] in the order of [items] on
  /// YouTube, moving only the videos out of place.
  Future<bool> pushPlaylistOrder(String playlistId, List<VideoItem> items) async {
    if (!_writable()) return false;
    if (!canReorder(playlistId)) {
      notice(tr('Changing the order on YouTube needs the browser (cookies) sign-in'));
      return false;
    }
    try {
      final moved = await WebAccountApi(web!)
          .reorderPlaylist(playlistId, [for (final item in items) item.id]);
      notice(moved == 0
          ? tr('The order on YouTube is already the same')
          : tr('Order saved on YouTube ({0} videos moved)', [moved]));
      return true;
    } catch (e) {
      _failed(tr("Couldn't change the order on YouTube"), e);
      return false;
    }
  }

  /// Subscribes to or unsubscribes from [channel] on YouTube.
  Future<void> setSubscribed(ChannelRef channel, bool subscribed) async {
    if (!canAct) return;
    try {
      if (subscribed) {
        await _actor.subscribe(channel.id);
      } else {
        await _actor.unsubscribe(channel.id);
      }
    } catch (e) {
      _failed(
          subscribed ? tr('YouTube subscription failed') : tr("Couldn't unsubscribe on YouTube"),
          e);
    }
  }

  bool _writable() {
    if (canAct) return true;
    notice(signedIn
        ? tr('Sign in to Google again to grant permissions for likes, comments and more')
        : tr('Sign in with a browser (cookies) in Settings › YouTube account first'));
    return false;
  }

  /// Shows why [what] failed; [friendlyError] logs the full error.
  void _failed(String what, Object e) {
    notice(tr('{0}: {1}', [what, friendlyError(e)]));
    notifyListeners();
  }

  YouTubeAccountApi get _api => YouTubeAccountApi(_client, _accessToken);

  /// A current access token, refreshed when it has expired.
  Future<String> accessToken() => _accessToken();

  Future<String> _accessToken() async {
    final tokens = _tokens;
    if (tokens != null && !tokens.expired) return tokens.accessToken;
    final refreshToken = _refreshToken;
    final config = client;
    if (refreshToken == null || config == null) {
      throw OAuthException(tr('Sign in to your Google account first'));
    }
    try {
      final fresh = await GoogleAuth(config, _client).refresh(refreshToken);
      _tokens = fresh;
      return fresh.accessToken;
    } on OAuthException catch (e) {
      if (e.revoked && _refreshToken == refreshToken) unawaited(_expired());
      rethrow;
    }
  }

  /// Google no longer takes the saved sign-in: shown as signed out, with
  /// why, rather than as signed in with nothing working.
  Future<void> _expired() async {
    logWarn('Google sign-in expired or was revoked');
    await signOut(reason: tr('Google sign-in has expired. Please sign in again'));
  }

  Future<void> _save() async {
    final token = _refreshToken;
    if (token == null) return;
    try {
      await credentials.write({
        'refresh_token': token,
        'name': name,
        if (avatar != null) 'avatar': avatar,
        if (lastSync != null) 'last_sync': lastSync!.toIso8601String(),
        if (scope != null) 'scope': scope,
        if (likesPlaylist != null) 'likes': likesPlaylist,
      });
    } on FileSystemException catch (e) {
      error = tr("Couldn't save sign-in credentials: {0}", [friendlyFileError(e)]);
    }
  }

  @override
  void dispose() {
    unawaited(_auth?.cancel());
    super.dispose();
  }
}
