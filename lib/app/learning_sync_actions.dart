part of 'app_controller.dart';

/// The learning data in backups and syncs: the vocabulary book, its review
/// schedule, the known words, the import log, the shared learning choices
/// and where each 精学 stopped, with the pictures, sounds and explanations
/// kept beside them.
extension LearningSyncActions on AppController {
  /// The learning data of this device; null while the learning pack has
  /// not opened its book (learning off and never used).
  Future<LearningData?> learningData() async {
    final book = learning.book;
    final folders = directories;
    if (book == null || folders == null) return null;
    await book.load();
    final review = reviewStoreOf(book);
    final known = knownWordsOf(book);
    final log = learningLogOf(book);
    await (review.load(), known.load(), log.load()).wait;
    final study = await loadStudyStore();
    final sep = Platform.pathSeparator;
    final beside = book.file.parent.path;
    return LearningData([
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
      SyncedStore('log', revision: () => log.revision, snapshot: log.snapshot, absorb: log.absorb),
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
    ], {
      'vocabulary-frames': '$beside${sep}vocabulary-frames',
      'vocabulary-sounds': '$beside${sep}vocabulary-sounds',
      'explanations': '${folders.cache.path}${sep}explanations',
    });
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
    final data = await learningData();
    if (data != null) sync.attach(data);
  }

  /// Sets up sync with [storage] (see [LearningSync.connect]); the
  /// learning data is opened first, even with learning off, so the first
  /// sync has something to merge into.
  Future<void> connectLearningSync(SyncStorage storage, String password,
      {String url = '', String user = '', String davPassword = ''}) async {
    final folders = directories;
    if (folders == null) throw StateError(tr('Preparing…'));
    await _openLearningSync(folders);
    await learning.start(folders);
    final data = await learningData();
    if (data == null) throw StateError(tr('Preparing…'));
    learningSync!.attach(data);
    await learningSync!.connect(storage, password, url: url, user: user, davPassword: davPassword);
  }
}
