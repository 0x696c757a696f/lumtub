part of 'app_controller.dart';

/// Settings that belong to one device and stay out of a sync: hardware,
/// window, network, folders and one-time notes.
const _deviceSettings = {
  'player': {
    'hwdec', 'scale', 'deband', 'interpolation', 'cacheMode', 'cacheSeconds', 'cacheMemoryMb', //
    'bufferDefaults', 'strategy', 'disabledCodecs', 'audioDevice', 'videoSync', 'upscaling',
    'hdr', 'maxHeight', 'decoderAdapter', 'cachePath', 'cacheLimitGb', 'mpvConf',
    'libassSubtitles', 'proxyMode', 'proxyAddress', 'dnsServer',
    'dnsCustomUrl', 'certificateRoots', 'certificateRootsVersion', 'caRestrict',
    'caRestrictCustom', 'postQuantum', 'ipVersion', 'signInWhenBlocked',
    'playbackSourceV2', 'relayFallback', 'directRendering', 'autosync', 'picture',
    'audioDelayMs', 'volumeBalance', 'mixWithOthers', 'decoderResults',
  },
  'appearance': {
    'textScale',
    'navigation',
    'cardWidth',
    'systemTitleBar',
    'hideTitleBar',
    'hideMenuBar',
    'glassOpacity',
    'skinBackground',
    'windowGlass',
    'windowGlassClarity',
    'windowGlassWhole',
    'windowGlassBlur',
    'lowResource',
    'appIcon',
    'compact',
    'fontFamily',
    'fontVersion',
    'layout',
    'watchHidesRail',
    'railIconsOnly',
  },
  'preferences': {
    'logLevel',
    'closeToTray',
    'minimizeToTray',
    'gpuPreference',
    'matchFrameRate',
    'batteryAsked',
    'softwareQualityTold',
    'systemCaptionsSeen',
    'pauseOnMinimize',
    'audioOnlyInBackground',
    'pipOnLeave',
    'autoCheckUpdates',
    'autoUpdateApp',
    'exploreRailWidth',
    'miniPlayer',
    'autoFullscreen',
    'learningMode',
  },
};

/// The learning data in backups and syncs: the vocabulary book, its review
/// schedule, the known words, the import log, the shared learning choices
/// and where each 精学 stopped, with the pictures, sounds and explanations
/// kept beside them. A sync also carries the library and the settings
/// every device shares.
extension LearningSyncActions on AppController {
  /// The learning data of this device; null while the learning pack has
  /// not opened its book (learning off and never used). With [sync], the
  /// library and the shared settings come too, and the data is there even
  /// without the book.
  Future<LearningData?> learningData({bool sync = false}) async {
    final book = learning.book;
    final folders = directories;
    if (folders == null || (book == null && !sync)) return null;
    final stores = <SyncedStore>[];
    final sep = Platform.pathSeparator;
    final beside = book?.file.parent.path ?? folders.data.path;
    if (book != null) {
      await book.load();
      final review = reviewStoreOf(book);
      final known = knownWordsOf(book);
      final log = learningLogOf(book);
      final learner = learnerModelOf(book);
      await (review.load(), known.load(), log.load(), learner.load()).wait;
      final study = await loadStudyStore();
      stores.addAll([
        SyncedStore('vocabulary',
            revision: () => book.revision,
            snapshot: book.snapshot,
            absorb: book.absorb,
            changes: book),
        SyncedStore('review',
            revision: () => review.revision,
            snapshot: review.snapshot,
            absorb: review.absorb,
            changes: review),
        SyncedStore('known',
            revision: () => known.revision,
            snapshot: known.snapshot,
            absorb: known.absorb,
            changes: known),
        SyncedStore('log',
            revision: () => log.revision, snapshot: log.snapshot, absorb: log.absorb),
        SyncedStore('learner',
            revision: () => learner.revision,
            snapshot: learner.snapshot,
            absorb: learner.absorb,
            changes: learner),
        SyncedStore('settings',
            revision: () => learning.settingsRevision,
            snapshot: learning.syncedSettings,
            absorb: learning.absorbSettings,
            changes: learning),
        SyncedStore('study',
            revision: () => study.revision,
            snapshot: study.snapshot,
            absorb: study.absorb,
            changes: studyChanged),
      ]);
    }
    if (sync) {
      final library = this.library;
      if (library != null) {
        final shared = _librarySync ??= LibrarySync(
            library, library.store, File('${folders.config.path}${sep}learning-sync-library.json'));
        await shared.base.load();
        stores.add(SyncedStore('library',
            revision: () => shared.revision,
            snapshot: shared.snapshot,
            absorb: (doc) => shared.absorb(doc, library.replaceSynced),
            changes: shared,
            stamped: true));
      }
      final prefs =
          _prefsBase ??= StampBase(File('${folders.config.path}${sep}learning-sync-settings.json'));
      await prefs.load();
      stores.add(SyncedStore('prefs',
          revision: () => settingsSaved.value,
          snapshot: () => prefs.stamped(_sharedSettings()),
          absorb: (doc) async {
            await prefs.keep(doc);
            await _absorbSettings(doc);
          },
          changes: settingsSaved,
          stamped: true));
    }
    return LearningData(stores, {
      'vocabulary-frames': '$beside${sep}vocabulary-frames',
      'vocabulary-sounds': '$beside${sep}vocabulary-sounds',
      'explanations': '${folders.cache.path}${sep}explanations',
    });
  }

  /// The settings every device shares, as `section.name` to value.
  Map<String, Object?> _sharedSettings() {
    final out = <String, Object?>{};
    for (final (section, json) in [
      ('player', settings.toJson()),
      ('appearance', appearance.toJson()),
      ('preferences', preferences.toJson()),
    ]) {
      final local = _deviceSettings[section]!;
      for (final MapEntry(:key, :value) in json.entries) {
        if (!local.contains(key)) out['$section.$key'] = value;
      }
    }
    return out;
  }

  /// Applies the shared settings merged with the other devices' ([doc],
  /// shared_sync.rs), where they differ from this device's.
  Future<void> _absorbSettings(Object? doc) async {
    final values = doc is Map ? doc['values'] : null;
    if (values is! Map) return;
    final now = _sharedSettings();
    final next = {
      'player': settings.toJson(),
      'appearance': appearance.toJson(),
      'preferences': preferences.toJson(),
    };
    final changed = <String>{};
    for (final MapEntry(:key, :value) in values.entries) {
      if (key is! String || value is! Map || !value.containsKey('v')) continue;
      final dot = key.indexOf('.');
      if (dot < 0) continue;
      final section = key.substring(0, dot), name = key.substring(dot + 1);
      final json = next[section];
      if (json == null || _deviceSettings[section]!.contains(name)) continue;
      final v = value['v'];
      if (jsonEncode(now[key]) == jsonEncode(v)) continue;
      if (v == null) {
        json.remove(name);
      } else {
        json[name] = v;
      }
      changed.add(section);
    }
    if (changed.isEmpty) return;
    logInfo('Sync brought settings: ${changed.join(', ')}');
    try {
      if (changed.contains('appearance')) {
        await saveAppearance(AppearanceSettings.fromJson(next['appearance']));
      }
      if (changed.contains('preferences')) {
        await savePreferences(AppPreferences.fromJson(next['preferences']));
      }
      if (changed.contains('player')) {
        await saveSettings(PlayerSettings.fromJson(next['player']));
      }
    } catch (e) {
      logWarn('Could not apply the synced settings: $e');
    }
  }

  /// Makes [learningSync] once the data folder is known.
  Future<void> _openLearningSync(AppDirectories folders) async {
    if (learningSync != null) return;
    final sync = learningSync = LearningSync(
      configFile: File('${folders.config.path}${Platform.pathSeparator}learning-sync.json'),
      secrets: SecureJsonFile(
          File('${folders.data.path}${Platform.pathSeparator}learning-sync.bin'),
          SecretProtector.forThisSystem()),
      client: _http,
    );
    await sync.load();
  }

  /// Starts syncing once the learning pack has opened its book.
  Future<void> _attachLearningSync() async {
    final sync = learningSync;
    if (sync == null || !sync.on) return;
    final data = await learningData(sync: true);
    if (data != null) sync.attach(data);
  }

  /// Sets up sync with [storage] (see [LearningSync.connect]); the
  /// learning data is opened first, even with learning off, so the first
  /// sync has something to merge into.
  Future<void> connectLearningSync(SyncStorage storage, String password,
      {String url = '', String user = '', String davPassword = '', String service = ''}) async {
    final folders = directories;
    if (folders == null) throw StateError(tr('Preparing…'));
    await _openLearningSync(folders);
    await learning.start(folders);
    final data = await learningData(sync: true);
    if (data == null) throw StateError(tr('Preparing…'));
    learningSync!.attach(data);
    await learningSync!.connect(storage, password,
        url: url, user: user, davPassword: davPassword, service: service);
  }
}
