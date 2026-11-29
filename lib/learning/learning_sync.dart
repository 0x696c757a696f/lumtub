import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:isolate';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;

import '../app_directories.dart' show writeFileAtomic;
import '../app_log.dart';
import '../google_auth.dart' show GoogleAuth, OAuthClientConfig, OAuthException, OAuthTokens, Pkce;
import '../l10n/l10n.dart';
import '../native_core.dart';
import '../secure_store.dart';

/// A store that travels in backups and syncs: its document as kept on
/// disk, a counter that moves with each change, and a way to take in the
/// document merged with another device's (learning_sync.rs).
class SyncedStore {
  const SyncedStore(this.kind,
      {required this.revision,
      required this.snapshot,
      required this.absorb,
      this.changes,
      this.stamped = false});

  /// The store's name in the backup and the sync folder.
  final String kind;
  final int Function() revision;
  final Object? Function() snapshot;
  final Future<void> Function(Object? doc) absorb;

  /// Tells when the store changed, so a sync can follow soon after.
  final Listenable? changes;

  /// A store that sends plain values with the document it took in last
  /// (library_sync.dart): it takes in every merge, so its times stay put.
  final bool stamped;
}

/// Everything learnt on this device: the stores, and the folders of
/// pictures, sounds and explanations that go with them.
class LearningData {
  LearningData(this.stores, this.folders);

  final List<SyncedStore> stores;

  /// `vocabulary-frames`, `vocabulary-sounds` and `explanations` to their
  /// paths.
  final Map<String, String> folders;

  Map<String, Object?> snapshot() => {for (final s in stores) s.kind: s.snapshot()};

  Map<String, int> revisions() => {for (final s in stores) s.kind: s.revision()};

  /// Takes in [merged] (`{kind: {doc, changed}}`), the stores merged with
  /// another device's. A store that changed since [taken] was read is
  /// merged again with what it holds now, so nothing done meanwhile is
  /// lost. Answers how many words or entries changed.
  Future<int> absorb(Map<String, Object?> merged, Map<String, int> taken) async {
    var changed = 0;
    for (final store in stores) {
      final entry = merged[store.kind];
      if (entry is! Map) continue;
      final keys = entry['changed'];
      final count = keys is List ? keys.length : 0;
      if (count == 0 && !store.stamped && store.revision() == taken[store.kind]) continue;
      var doc = entry['doc'];
      if (store.revision() != taken[store.kind]) {
        final now = store.snapshot();
        final kind = store.kind;
        final again = await Isolate.run(() => NativeCore.learningMerge(kind, now, doc));
        if (again == null) continue;
        doc = again.doc;
      }
      await store.absorb(doc);
      changed += count;
    }
    return changed;
  }
}

/// What a backup brought in.
typedef BackupImport = ({Map<String, Object?>? settings, int changed, int media});

/// Writes everything learnt, with [settings] (the 导出设置 document), into
/// the zip file [out]. Throws [StateError] with the reason when it cannot.
Future<void> writeBackup(File out, LearningData? data, Map<String, Object?> settings) async {
  final request = {
    'op': 'export',
    'out': out.path,
    'settings': settings,
    'stores': data?.snapshot() ?? const {},
    'folders': data?.folders ?? const {},
  };
  final answer = await Isolate.run(() => NativeCore.learningBackup(request));
  if (answer['error'] case final error?) throw StateError('$error');
}

/// Reads the backup [file], merges its learning data into [data] and
/// answers its settings document. Throws [FormatException] for a file
/// that is not a Lumtub backup.
Future<BackupImport> readBackup(File file, LearningData? data) async {
  final taken = data?.revisions() ?? const {};
  final request = {
    'op': 'import',
    'path': file.path,
    'stores': data?.snapshot() ?? const {},
    'folders': data?.folders ?? const {},
  };
  final answer = await Isolate.run(() => NativeCore.learningBackup(request));
  if (answer['error'] case final error?) throw FormatException('$error');
  final stores = answer['stores'];
  final changed =
      data != null && stores is Map<String, Object?> ? await data.absorb(stores, taken) : 0;
  final settings = answer['settings'];
  return (
    settings: settings is Map<String, Object?> ? settings : null,
    changed: changed,
    media: switch (answer['media']) { final int n => n, _ => 0 },
  );
}

/// Where the learner keeps the sync folder.
enum SyncStorage {
  webdav,
  googledrive,
  onedrive,
  dropbox;

  String get label => switch (this) {
        SyncStorage.webdav => 'WebDAV',
        SyncStorage.googledrive => 'Google Drive',
        SyncStorage.onedrive => 'OneDrive',
        SyncStorage.dropbox => 'Dropbox',
      };

  /// The app's own registration with the service, set at build time with
  /// `--dart-define`; WebDAV needs none. Google Drive uses the app's Google
  /// sign-in client.
  String get clientId => switch (this) {
        SyncStorage.webdav => '',
        SyncStorage.googledrive =>
          OAuthClientConfig.builtIn.isValid ? OAuthClientConfig.builtIn.id : '',
        SyncStorage.onedrive => const String.fromEnvironment('LUMTUB_ONEDRIVE_CLIENT_ID'),
        SyncStorage.dropbox => const String.fromEnvironment('LUMTUB_DROPBOX_APP_KEY'),
      };

  bool get available => this == SyncStorage.webdav || clientId.isNotEmpty;
}

/// Signing in to Google Drive, OneDrive or Dropbox in the system browser
/// with PKCE (RFC 7636), returning to a one-shot server on this computer
/// (RFC 8252). Only the app's own folder there is asked for (Google
/// Drive's hidden app data folder, which the user's files never see).
class CloudSignIn {
  CloudSignIn(this.storage, this._client);

  final SyncStorage storage;
  final http.Client _client;

  /// Dropbox takes only addresses registered in advance, so its return
  /// address has a fixed port.
  static const dropboxPort = 47821;

  Uri get _token => switch (storage) {
        SyncStorage.googledrive => GoogleAuth.tokenEndpoint,
        SyncStorage.onedrive => Uri.https('login.microsoftonline.com', '/common/oauth2/v2.0/token'),
        _ => Uri.https('api.dropboxapi.com', '/oauth2/token'),
      };

  Future<OAuthTokens> signIn() async {
    final server = await HttpServer.bind(
        InternetAddress.loopbackIPv4, storage == SyncStorage.dropbox ? dropboxPort : 0);
    final redirect = switch (storage) {
      SyncStorage.onedrive => 'http://localhost:${server.port}',
      SyncStorage.googledrive => 'http://127.0.0.1:${server.port}',
      _ => 'http://127.0.0.1:${server.port}/',
    };
    final pkce = Pkce.generate();
    final state = Pkce.randomToken(32);
    final code = GoogleAuth.waitForCode(server, state);
    await GoogleAuth.keepAlive?.call(true).catchError((Object _) {});
    try {
      final page = switch (storage) {
        SyncStorage.googledrive => GoogleAuth.authEndpoint.replace(queryParameters: {
            'client_id': storage.clientId,
            'response_type': 'code',
            'redirect_uri': redirect,
            'scope': 'https://www.googleapis.com/auth/drive.appdata',
            'code_challenge': pkce.challenge,
            'code_challenge_method': 'S256',
            'state': state,
            'access_type': 'offline',
            'prompt': 'consent',
          }),
        SyncStorage.onedrive =>
          Uri.https('login.microsoftonline.com', '/common/oauth2/v2.0/authorize', {
            'client_id': storage.clientId,
            'response_type': 'code',
            'redirect_uri': redirect,
            'scope': 'Files.ReadWrite.AppFolder offline_access',
            'code_challenge': pkce.challenge,
            'code_challenge_method': 'S256',
            'state': state,
          }),
        _ => Uri.https('www.dropbox.com', '/oauth2/authorize', {
            'client_id': storage.clientId,
            'response_type': 'code',
            'redirect_uri': redirect,
            'token_access_type': 'offline',
            'code_challenge': pkce.challenge,
            'code_challenge_method': 'S256',
            'state': state,
          }),
      };
      await GoogleAuth.openInBrowser(page);
      final got = await code.timeout(const Duration(minutes: 5),
          onTimeout: () => throw OAuthException(tr('Sign-in timed out. Please try again')));
      return await _ask({
        'grant_type': 'authorization_code',
        'code': got,
        'code_verifier': pkce.verifier,
        'redirect_uri': redirect,
      });
    } finally {
      await server.close(force: true);
      await GoogleAuth.keepAlive?.call(false).catchError((Object _) {});
    }
  }

  Future<OAuthTokens> refresh(String token) =>
      _ask({'grant_type': 'refresh_token', 'refresh_token': token}, previous: token);

  Future<OAuthTokens> _ask(Map<String, String> fields, {String? previous}) async {
    final response = await _client.post(_token, body: {
      ...fields,
      'client_id': storage.clientId,
      // A desktop client's secret is public (see OAuthClientConfig).
      if (storage == SyncStorage.googledrive) 'client_secret': OAuthClientConfig.builtIn.secret,
    }).timeout(const Duration(seconds: 20));
    if (response.statusCode != 200) {
      throw OAuthException(tr('{0} sign-in failed', [storage.label]),
          revoked: response.statusCode == 400 && response.body.contains('invalid_grant'));
    }
    return OAuthTokens.parse(response.body, previousRefreshToken: previous);
  }
}

/// Keeps this device's learning data in step with the learner's other
/// devices through a folder of their own (WebDAV, OneDrive or Dropbox),
/// encrypted with a password only they know. Lumtub runs no server and
/// never sees the data. Syncs quietly: soon after the app starts, half a
/// minute after something changed, every ten minutes, and when it closes.
class LearningSync extends ChangeNotifier {
  LearningSync({required this.configFile, required this.secrets, required http.Client client})
      : _client = client;

  final File configFile;
  final SecureJsonFile secrets;
  final http.Client _client;

  /// A small file of this device's own beside the config, so pictures and
  /// sounds are not read again to tell whether they changed.
  File get _indexFile =>
      File('${configFile.parent.path}${Platform.pathSeparator}learning-sync-index.json');

  LearningData? _data;
  SyncStorage? _storage;
  String _service = '';
  String _url = '';
  String _user = '';
  DateTime? _last;
  DateTime? _tidied;
  String? _problem;
  bool _running = false;
  Future<void>? _pending;
  Timer? _soon;
  Timer? _every;
  final _listening = <Listenable>[];

  SyncStorage? get storage => _storage;

  /// Which service the folder is on, as the set-up page named it
  /// (`jianguoyun`, `nextcloud`, …); empty for a plain WebDAV address.
  String get service => _service;
  bool get on => _storage != null;
  String get url => _url;
  String get user => _user;
  DateTime? get lastSync => _last;
  bool get syncing => _running;

  /// Why the last sync failed, for the learner; null when it went well.
  String? get problem => _problem;

  Future<void> load() async {
    try {
      if (!await configFile.exists()) return;
      final json = jsonDecode(await configFile.readAsString());
      if (json is! Map) return;
      _storage = SyncStorage.values.where((s) => s.name == json['storage']).firstOrNull;
      _service = '${json['service'] ?? ''}';
      _url = '${json['url'] ?? ''}';
      _user = '${json['user'] ?? ''}';
      _last = json['last'] is int ? DateTime.fromMillisecondsSinceEpoch(json['last'] as int) : null;
      _tidied =
          json['tidied'] is int ? DateTime.fromMillisecondsSinceEpoch(json['tidied'] as int) : null;
    } catch (e) {
      logWarn('Could not read the learning sync settings: $e');
    }
  }

  Future<void> _saveConfig() async {
    try {
      await writeFileAtomic(
          configFile,
          jsonEncode({
            if (_storage != null) 'storage': _storage!.name,
            if (_service.isNotEmpty) 'service': _service,
            if (_url.isNotEmpty) 'url': _url,
            if (_user.isNotEmpty) 'user': _user,
            if (_last != null) 'last': _last!.millisecondsSinceEpoch,
            if (_tidied != null) 'tidied': _tidied!.millisecondsSinceEpoch,
          }));
    } catch (e) {
      logWarn('Could not save the learning sync settings: $e');
    }
  }

  /// Starts syncing [data] when a folder is set up.
  void attach(LearningData data) {
    _data = data;
    for (final l in _listening) {
      l.removeListener(_changed);
    }
    _listening
      ..clear()
      ..addAll(data.stores.map((s) => s.changes).whereType<Listenable>());
    for (final l in _listening) {
      l.addListener(_changed);
    }
    _schedule();
  }

  void _schedule() {
    _every?.cancel();
    if (!on || _data == null) return;
    _later(const Duration(seconds: 15));
    _every = Timer.periodic(const Duration(minutes: 10), (_) => unawaited(syncNow()));
  }

  void _later(Duration wait) {
    _soon?.cancel();
    _soon = Timer(wait, () => unawaited(syncNow()));
  }

  /// A change made here goes out half a minute later, with whatever else
  /// changes meanwhile.
  void _changed() {
    if (on && !_absorbing) _later(const Duration(seconds: 30));
  }

  bool _absorbing = false;

  /// Sets up a folder: signs in to OneDrive or Dropbox, finds or makes the
  /// folder's key from [password], then syncs. Throws with a message the
  /// learner can read when it cannot.
  Future<void> connect(SyncStorage storage, String password,
      {String url = '', String user = '', String davPassword = '', String service = ''}) async {
    final secret = <String, Object?>{};
    if (storage == SyncStorage.webdav) {
      secret['password'] = davPassword;
    } else {
      final tokens = await CloudSignIn(storage, _client).signIn();
      secret.addAll(_tokens(tokens));
    }
    final remote = _remote(storage, url.trim(), user.trim(), secret);
    final answer = await Isolate.run(
        () => NativeCore.learningSync({'op': 'key', 'remote': remote, 'password': password}));
    if (answer['error'] != null) throw StateError(_explain('${answer['code']}'));
    secret['master'] = answer['master'];
    await secrets.write(secret);
    _storage = storage;
    _service = service;
    _url = url.trim();
    _user = user.trim();
    _problem = null;
    await _saveConfig();
    notifyListeners();
    _schedule();
    await syncNow();
  }

  /// Stops syncing on this device; with [everywhere], also takes the data
  /// out of the folder, which stops it for every device.
  Future<void> disconnect({bool everywhere = false}) async {
    if (everywhere && _storage != null) {
      final secret = await secrets.read() ?? {};
      final remote = await _remoteNow(secret);
      if (remote != null) {
        final answer =
            await Isolate.run(() => NativeCore.learningSync({'op': 'forget', 'remote': remote}));
        if (answer['error'] != null) throw StateError(_explain('${answer['code']}'));
      }
    }
    _soon?.cancel();
    _every?.cancel();
    _storage = null;
    _service = _url = _user = '';
    _last = null;
    _problem = null;
    await secrets.delete();
    try {
      await configFile.delete();
      await _indexFile.delete();
    } catch (_) {}
    notifyListeners();
  }

  Map<String, Object?> _tokens(OAuthTokens tokens) => {
        'access': tokens.accessToken,
        'expires': tokens.expiresAt.millisecondsSinceEpoch,
        if (tokens.refreshToken != null) 'refresh': tokens.refreshToken,
      };

  static Map<String, Object?> _remote(
          SyncStorage storage, String url, String user, Map<String, Object?> secret) =>
      switch (storage) {
        SyncStorage.webdav => {
            'kind': 'webdav',
            'url': url,
            'user': user,
            'password': secret['password'] ?? ''
          },
        _ => {'kind': storage.name, 'token': secret['access'] ?? ''},
      };

  /// The storage with a fresh sign-in, refreshed when it ran out
  /// ([force]: also when it has not).
  Future<Map<String, Object?>?> _remoteNow(Map<String, dynamic> secret,
      {bool force = false}) async {
    final storage = _storage;
    if (storage == null) return null;
    if (storage != SyncStorage.webdav) {
      final expires = secret['expires'] is int ? secret['expires'] as int : 0;
      final stale = DateTime.now().millisecondsSinceEpoch > expires - 60000;
      if (force || stale) {
        final refresh = secret['refresh'];
        if (refresh is! String) return null;
        final tokens = await CloudSignIn(storage, _client).refresh(refresh);
        secret.addAll(_tokens(tokens));
        await secrets.write(secret);
      }
    }
    return _remote(storage, _url, _user, secret);
  }

  /// Syncs now, or waits for the sync already running.
  Future<void> syncNow() => _pending ??= _sync().whenComplete(() => _pending = null);

  Future<void> _sync() async {
    final data = _data;
    if (!on || data == null) return;
    _running = true;
    notifyListeners();
    try {
      final secret = await secrets.read();
      final master = secret?['master'];
      if (secret == null || master is! String) {
        _problem = _explain('no-key');
        return;
      }
      var answer = await _run(data, secret, master);
      if (answer['code'] == 'auth' && _storage != SyncStorage.webdav) {
        answer = await _run(data, secret, master, refresh: true);
      }
      if (answer['error'] != null) {
        _problem = _explain('${answer['code']}');
        logWarn('Learning sync failed: ${answer['code']} ${answer['error']}');
        if (answer['code'] == 'busy') _later(const Duration(minutes: 2));
        return;
      }
      _problem = null;
      _last = DateTime.now();
      await _saveConfig();
      logInfo('Learning sync: ${answer['sent']} sent, ${answer['fetched']} fetched, '
          '${answer['removed']} removed${answer['wrote'] == true ? ', folder written' : ''}');
      // More pictures and sounds wait: the next part soon.
      if (answer['more'] == true) _later(const Duration(seconds: 20));
    } on OAuthException catch (e) {
      _problem = e.revoked ? _explain('auth') : e.message;
    } catch (e) {
      _problem = _explain('network');
      logWarn('Learning sync failed: $e');
    } finally {
      _running = false;
      notifyListeners();
    }
  }

  Future<Map<String, Object?>> _run(LearningData data, Map<String, dynamic> secret, String master,
      {bool refresh = false}) async {
    final remote = await _remoteNow(secret, force: refresh);
    if (remote == null) return {'error': 'no sign-in', 'code': 'auth'};
    final taken = data.revisions();
    final tidied = _tidied;
    final tidy = tidied == null || DateTime.now().difference(tidied) > const Duration(days: 1);
    final request = {
      'op': 'sync',
      'remote': remote,
      'master': master,
      'stores': data.snapshot(),
      'folders': data.folders,
      'index': _indexFile.path,
      'tidy': tidy,
    };
    final answer = await Isolate.run(() => NativeCore.learningSync(request));
    if (answer['error'] != null) return answer;
    if (tidy) _tidied = DateTime.now();
    // Something changed here while the sync ran: it goes out next time.
    if (!mapEquals(taken, data.revisions())) _later(const Duration(seconds: 30));
    final stores = answer['stores'];
    if (stores is Map<String, Object?>) {
      _absorbing = true;
      try {
        await data.absorb(stores, taken);
      } finally {
        _absorbing = false;
      }
    }
    return answer;
  }

  /// One last sync as the app closes, given [wait] at most.
  Future<void> flush({Duration wait = const Duration(seconds: 5)}) async {
    _soon?.cancel();
    _every?.cancel();
    if (!on || _data == null) return;
    await syncNow().timeout(wait, onTimeout: () {});
  }

  @override
  void dispose() {
    _soon?.cancel();
    _every?.cancel();
    for (final l in _listening) {
      l.removeListener(_changed);
    }
    super.dispose();
  }
}

/// The learner's reading of a sync failure [code] (sync_folder.rs).
String _explain(String code) => switch (code) {
      'auth' => tr('Sign in to the storage again: it no longer accepts the saved sign-in'),
      'wrong-password' => tr('The sync password does not match the one used on your other devices'),
      'short-password' => tr('Use a sync password of at least 8 characters'),
      'bad-url' =>
        tr('Check the WebDAV address: it starts with https://, or http:// on your home network'),
      'full' => tr('The storage is full'),
      'busy' => tr('The storage is busy; Lumtub tries again in a moment'),
      'not-lumtub' => tr('That folder holds data that is not from Lumtub'),
      'no-key' => tr('Set up sync again: the key on this device is missing'),
      'core' => NativeCore.missingMessage,
      _ => tr("Couldn't reach the storage; Lumtub tries again later"),
    };
