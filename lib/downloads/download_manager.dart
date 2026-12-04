import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:isolate';

import 'package:flutter/foundation.dart';

import '../app_directories.dart';
import '../app_log.dart';
import '../background_json.dart';
import '../blocked_sign_in.dart';
import '../cast/cast_subtitles.dart' show toVtt;
import '../friendly_error.dart';
import '../l10n/l10n.dart';
import '../models.dart';
import '../native_core.dart';
import '../process_priority.dart';
import '../sponsor_block.dart';
import '../subtitle_cues.dart';
import '../user_folders.dart';
import '../video_codec.dart';
import 'download_models.dart';
import 'download_selection.dart';
import 'download_subtitles.dart';

/// Per-call settings the manager reads when a download starts.
class DownloadOptions {
  const DownloadOptions(
      {this.proxy,
      this.deno,
      this.cacheDirectory,
      this.subtitleLanguages,
      this.autoSubtitles = false,
      this.cutSponsors = false});

  /// yt-dlp's `--proxy` value, see `NetworkProxy.ytDlpValue`.
  final String? proxy;
  final String? deno;
  final String? cacheDirectory;

  /// yt-dlp's `--sub-langs`; null saves no subtitles.
  final String? subtitleLanguages;

  /// Also save automatic captions.
  final bool autoSubtitles;

  /// Leave the SponsorBlock segments out of joined files.
  final bool cutSponsors;
}

typedef ProcessStarter = Future<Process> Function(String executable, List<String> arguments,
    {Map<String, String>? environment});

/// Records live streams for the manager: lumtub_core fetching YouTube's
/// numbered fragments, with the addresses the app resolves.
abstract interface class LiveRecorder {
  /// Starts recording live [videoId] into the two [DownloadManager.recordFiles]
  /// of [stem]; the recording's id.
  Future<int> start(String videoId, String stem);

  /// How recording [id] goes; [renew] when an address expired.
  ({int bytes, bool running, bool renew, String? error}) state(int id);

  /// Brings recording [id] of [videoId] new addresses.
  Future<void> renew(int id, String videoId);

  /// Stops [id] once its files are written; why a stream failed, or null.
  Future<String?> stop(int id);
}

/// A downloaded video as playback finds it: the file and what the sidecar
/// `.info.json` and the neighbouring subtitle files hold.
class LocalVideo {
  LocalVideo(this.file, this.info, this.subtitles, this.segments);
  final File file;
  final Map<String, dynamic> info;
  final List<File> subtitles;
  final List<SkipSegment> segments;

  /// The subtitle file for the first of [languages] (such as `zh-Hans`)
  /// that has one, else the first file.
  File preferredSubtitle(List<String> languages) {
    // A styled ASS kept beside the file is for other players.
    final plain = [
      for (final f in subtitles)
        if (!f.path.toLowerCase().endsWith('.ass')) f
    ];
    final files = plain.isEmpty ? subtitles : plain;
    for (final language in languages) {
      final match = files
          .where((f) => f.path.toLowerCase().contains('.${language.trim().toLowerCase()}.'))
          .firstOrNull;
      if (match != null) return match;
    }
    return files.first;
  }

  /// The saved subtitles in one language each, named `<video>.<language>`
  /// (`-2` and on for a second file in one language), as options the
  /// player picks the first and second subtitle from. A bilingual file
  /// (`<a>+<b>`) is left out: its languages are saved on their own too.
  List<SubtitleOption> get subtitleOptions {
    final name = file.uri.pathSegments.last;
    final dot = name.lastIndexOf('.');
    final stem = dot > 0 ? name.substring(0, dot) : name;
    return [
      for (final f in subtitles)
        if (_languageOf(f.uri.pathSegments.last, stem) case final language?
            when !f.path.toLowerCase().endsWith('.ass'))
          SubtitleOption(language: language, name: '', url: f.uri.toString()),
    ];
  }

  static String? _languageOf(String file, String stem) {
    if (!file.startsWith('$stem.')) return null;
    final rest = file.substring(stem.length + 1);
    final dot = rest.lastIndexOf('.');
    if (dot <= 0) return null;
    final tag = rest.substring(0, dot).replaceFirst(RegExp(r'-\d+$'), '');
    return tag.isEmpty || tag.contains('+') ? null : tag;
  }

  /// The video codec of the file, from its sidecar; null when unknown.
  VideoCodec? get videoCodec => VideoCodec.of(info['vcodec']);

  /// Whether the file holds sound only: yt-dlp names no video codec, or,
  /// with a sidecar that does not say, the file is of a sound kind.
  bool get soundOnly {
    final codec = info['vcodec'];
    if (codec is String && codec.isNotEmpty) return codec == 'none';
    return RegExp(r'\.(m4a|mp3|opus|ogg|oga|aac|flac|wav|weba)$', caseSensitive: false)
        .hasMatch(file.path);
  }

  /// The sidecar of [media]: the same name with `.info.json`.
  static File sidecarOf(String media) => File('${_base(media)}.info.json');

  static String _base(String media) {
    final dot = media.lastIndexOf('.');
    final slash = media.lastIndexOf(RegExp(r'[\\/]'));
    return dot > slash ? media.substring(0, dot) : media;
  }

  static LocalVideo read(File media) {
    var info = <String, dynamic>{};
    try {
      final data = jsonDecode(sidecarOf(media.path).readAsStringSync());
      if (data is Map<String, dynamic>) info = data;
    } catch (_) {
      // No sidecar: the file still plays.
    }
    final base = _base(media.path);
    final name = base.substring(base.lastIndexOf(RegExp(r'[\\/]')) + 1);
    final subtitles = <File>[];
    try {
      for (final entity in media.parent.listSync(followLinks: false)) {
        final file = entity.uri.pathSegments.last;
        if (entity is File &&
            file.startsWith('$name.') &&
            RegExp(r'\.(vtt|srt|ass)$').hasMatch(file)) {
          subtitles.add(entity);
        }
      }
    } on FileSystemException {
      // Played without subtitles.
    }
    subtitles.sort((a, b) => a.path.compareTo(b.path));
    // Downloads made before the rename keep their data under 'ytplus'.
    final raw = ((info['lumtub'] ?? info['ytplus']) as Map?)?['sponsorblock'];
    final segments = <SkipSegment>[
      if (raw is List)
        for (final s in raw.whereType<Map<dynamic, dynamic>>())
          if (s['start'] is int && s['end'] is int)
            SkipSegment(Duration(milliseconds: s['start'] as int),
                Duration(milliseconds: s['end'] as int), '${s['category']}'),
    ];
    return LocalVideo(media, info, subtitles, segments);
  }
}

/// The download queue: runs up to [maxConcurrent] yt-dlp processes, keeps the
/// list in [file] and finds the downloaded files for playback.
class _NoList implements Exception {
  const _NoList();
}

/// A subtitle file beside a download, put inside it as a track named
/// [name]; [lines] keeps each cue's lines apart, as a bilingual track's.
/// [ass] is the same track styled, read by the joiner and then deleted.
typedef SavedSubtitle = ({String path, String language, String name, bool lines, String? ass});

class DownloadManager extends ChangeNotifier {
  DownloadManager({
    required this.file,
    required this.ytDlpPath,
    required String defaultDirectory,
    int maxConcurrent = 2,
    ProcessStarter? start,
    this.environment,
    this.options,
    this.sponsorSegments,
    this.onFinished,
    this.join,
    this.cover,
    this.recorder,
    this.saveSubtitles,
    this.blockedSignIn,
    this.fixedDirectory = false,
    this.relocateTasks = false,
  })  : _directory = defaultDirectory,
        _maxConcurrent = maxConcurrent.clamp(1, maxConcurrentLimit),
        _start = start ?? _backgroundStart;

  static Future<Process> _backgroundStart(String executable, List<String> arguments,
          {Map<String, String>? environment}) =>
      ProcessTree.start(executable, arguments, environment: environment, background: true);

  /// Where the list and the folder setting are saved.
  final File file;

  /// Downloads go to the folder the app sets, whatever an earlier run saved,
  /// and there is no folder picker: on iOS the app may only write inside its
  /// own container; on Android a picked folder is a content address yt-dlp
  /// cannot write to, so downloads go to the shared Download folder.
  final bool fixedDirectory;

  /// Saved tasks move to the current folder on [load]: on iOS the container's
  /// path changes when the app is reinstalled or updated.
  final bool relocateTasks;

  /// A newer yt-dlp installed while the app runs takes over from the next
  /// download on.
  String ytDlpPath;
  final ProcessStarter _start;
  final Map<String, String> Function()? environment;
  final DownloadOptions Function()? options;

  /// SponsorBlock segments to keep with a finished download.
  final Future<List<SkipSegment>> Function(String videoId)? sponsorSegments;

  /// Called once a download's file is complete.
  final void Function(DownloadTask task)? onFinished;

  /// Joins a picture and a sound file into one without ffmpeg; the path
  /// written, or why not.
  final Future<Joined> Function(JoinRequest request)? join;

  /// The cover picture (JPEG) of a video, to put inside a joined file.
  final Future<List<int>?> Function(String videoId)? cover;

  /// Records live streams; without it (or [join]) they cannot be saved.
  final LiveRecorder? recorder;

  /// The opt-in signed-in way past YouTube's bot check, shared with
  /// playback: a download refused for a bot is tried once more with the
  /// account, and right after a refusal it starts with it.
  final BlockedSignIn? Function()? blockedSignIn;

  /// Writes the subtitles picked for [task] beside `stem` (the video's path
  /// without its extension) and returns them; for downloads whose
  /// selection names its subtitles.
  /// [styled] asks for ASS copies too, for a file joined into MKV or MP4.
  final Future<List<SavedSubtitle>> Function(
      DownloadTask task, String stem, DownloadSubtitles picked,
      {bool styled})? saveSubtitles;

  /// Whether a live stream can be recorded.
  bool get canRecord => recorder != null && join != null;

  /// The picture and sound files a recording of [stem] writes.
  static List<String> recordFiles(String stem) =>
      ['$stem.live-video.part', '$stem.live-audio.part'];

  /// Lives recorded at once; each holds a connection and writes all the
  /// time, so more wait their turn.
  static const maxRecordings = 3;

  /// Recordings under way: the task's id and the recording's.
  final _recordings = <String, int>{};

  /// The running [_record] calls, so [shutdown] can wait for them.
  final _recordTasks = <String, Future<void>>{};

  /// Set once [shutdown] or [dispose] began: recordings are stopped and
  /// their files kept as they are for the next start to join.
  bool _closing = false;

  String _directory;
  int _maxConcurrent;
  DownloadDefaults _defaults = const DownloadDefaults();
  final List<DownloadTask> tasks = [];

  /// The first task of [tasks] for each video, kept with it.
  final _byId = <String, DownloadTask>{};

  void _drop(DownloadTask task) {
    tasks.remove(task);
    if (!identical(_byId[task.id], task)) return;
    _byId.remove(task.id);
    if (tasks.where((t) => t.id == task.id).firstOrNull case final other?) _byId[task.id] = other;
  }

  final _active = <String>{};
  final _processes = <String, Process>{};
  final _stopping = <String>{};

  /// Stopped downloads whose files are deleted once the process has exited,
  /// since Windows will not delete a file yt-dlp still has open.
  final _wipe = <String>{};
  DateTime _notified = DateTime(0);

  /// Ticks with download progress, at most twice a second. The manager itself
  /// only notifies when a task is added, removed or changes status, so the
  /// rest of the app is not rebuilt by progress.
  final progress = ValueNotifier<int>(0);
  Timer? _saveTimer;

  /// Where new downloads are saved.
  String get directory => _directory;

  /// How many videos download at once; live recordings are not counted.
  int get maxConcurrent => _maxConcurrent;

  /// The most [maxConcurrent] can be set to.
  static const maxConcurrentLimit = 5;

  /// What the download dialog chose last, offered again next time.
  DownloadDefaults get defaults => _defaults;

  /// Whether video and audio streams can be joined into one file.
  bool get canMerge => join != null;

  /// Whether [task]'s picture and sound come as two files for [join].
  bool _joins(DownloadTask task) =>
      join != null &&
      !(task.selection?.audioOnly ?? task.quality.audioOnly) &&
      (task.selection?.needsMerge ?? true);

  /// The name yt-dlp gives each stream of a joined download, and what
  /// the joined file is called.
  static const _joinedPart = '%(title).80B [%(id)s].f%(format_id)s.%(ext)s';
  static final _partSuffix = RegExp(r'\.f[^.\\/]+\.[^.\\/]+$');

  /// The folder for downloads when none was chosen: Lumtub in the user's
  /// videos folder (Videos, or Movies on macOS).
  static String defaultDirectoryFor(Map<String, String> env, String fallback) {
    final videos = userFolder(UserFolder.videos, environment: env);
    return videos == null ? fallback : '$videos${Platform.pathSeparator}Lumtub';
  }

  /// A saved task [raw] moved to [directory], with its finished file's path
  /// following it; for [relocateTasks], where the folder of an earlier run
  /// may no longer exist.
  static Map<String, dynamic>? movedTo(Object? raw, String directory) {
    if (raw is! Map) return null;
    final moved = Map<String, dynamic>.from(raw);
    final was = raw['directory']?.toString();
    final file = raw['file']?.toString();
    moved['directory'] = directory;
    if (was != null && file != null && file.startsWith('$was/')) {
      moved['file'] = '$directory/${file.substring(was.length + 1)}';
    }
    return moved;
  }

  // Persistence.

  Future<void> load() async {
    if (fixedDirectory) {
      // The Files app lists an app's folder only once it holds something,
      // so the folder is there before the first download.
      try {
        await Directory(_directory).create(recursive: true);
      } on FileSystemException catch (e) {
        logWarn('Could not create the downloads folder: $e');
      }
    }
    try {
      if (!await file.exists()) throw const _NoList();
      final data = await decodeJsonInBackground(await file.readAsString());
      if (data is Map) {
        final dir = data['directory']?.toString();
        if (!fixedDirectory && dir != null && dir.isNotEmpty) _directory = dir;
        final concurrent = data['concurrent'];
        if (concurrent is int) _maxConcurrent = concurrent.clamp(1, maxConcurrentLimit);
        _defaults = DownloadDefaults.fromJson(data['defaults']);
        for (final raw in data['tasks'] as List? ?? const []) {
          final task = DownloadTask.fromJson(relocateTasks ? movedTo(raw, _directory) : raw);
          if (task == null) continue;
          // What the last run left half done continues.
          if (task.status == DownloadStatus.downloading) task.status = DownloadStatus.queued;
          tasks.add(task);
          _byId.putIfAbsent(task.id, () => task);
        }
      }
    } on _NoList {
      // No list yet: start empty.
    } catch (e) {
      await setBrokenFileAside(file, e);
    }
    notifyListeners();
    _pump();
  }

  Future<void> _saving = Future.value();

  /// Stops the live recordings, leaving their files for the next start to
  /// join, and waits a few seconds for them to settle; call before [dispose].
  Future<void> shutdown() async {
    _closing = true;
    final tasks = _recordTasks.values.toList();
    if (tasks.isEmpty) return;
    try {
      await Future.wait(tasks).timeout(const Duration(seconds: 5));
    } catch (e) {
      logWarn('Recordings did not settle before exit: $e');
    }
  }

  /// Completes when every change so far is written, including one still
  /// waiting for its delay.
  Future<void> flush() {
    if (_saveTimer?.isActive ?? false) unawaited(_save());
    return _saving;
  }

  /// Writes are queued so a later state never lands before an earlier one.
  Future<void> _save() {
    _saveTimer?.cancel();
    return _saving = _saving.then((_) => _write());
  }

  /// Saves after a second of quiet, so a burst of changes is one write.
  void _saveSoon() {
    if (_saveTimer?.isActive ?? false) return;
    _saveTimer = Timer(const Duration(seconds: 1), () => unawaited(_save()));
  }

  /// [data] as JSON, encoded away from the UI isolate: a long download
  /// history is thousands of videos.
  static Future<String> _encode(Object data) => Isolate.run(() => jsonEncode(data));

  Future<void> _write() async {
    try {
      final list = {
        'directory': _directory,
        'concurrent': _maxConcurrent,
        'defaults': _defaults.toJson(),
        'tasks': tasks.map((t) => t.toJson()).toList()
      };
      await writeFileAtomic(file, await _encode(list));
    } on FileSystemException catch (e) {
      logError('Could not save the download list', e);
    }
  }

  Future<void> setDirectory(String path) async {
    _directory = path;
    notifyListeners();
    await _save();
  }

  /// Lets [count] videos download at once. Running downloads above a lower
  /// limit finish; queued ones wait for a free place.
  Future<void> setMaxConcurrent(int count) async {
    _maxConcurrent = count.clamp(1, maxConcurrentLimit);
    notifyListeners();
    _pump();
    await _save();
  }

  Future<void> setDefaults(DownloadDefaults defaults) async {
    _defaults = defaults;
    await _save();
  }

  // Queue.

  DownloadTask? taskFor(String id) => _byId[id];

  /// Queues [item]; null when it is already downloaded or in the queue.
  DownloadTask? add(VideoItem item, DownloadQuality quality, {DownloadSelection? selection}) {
    final existing = taskFor(item.id);
    if (existing != null) {
      if (existing.status == DownloadStatus.done &&
          existing.filePath != null &&
          File(existing.filePath!).existsSync()) {
        return null;
      }
      if (existing.active || existing.status == DownloadStatus.paused) return null;
      _drop(existing);
    }
    final task =
        DownloadTask(item: item, quality: quality, directory: _directory, selection: selection);
    tasks.insert(0, task);
    _byId[task.id] = task;
    _changed();
    return task;
  }

  void pause(String id) {
    final task = taskFor(id);
    if (task == null || !task.active) return;
    task.status = DownloadStatus.paused;
    task.speed = null;
    _stop(id);
    _changed();
  }

  void resume(String id) {
    final task = taskFor(id);
    if (task == null || task.status != DownloadStatus.paused) return;
    task.status = DownloadStatus.queued;
    _changed();
  }

  /// Stops [id] and drops what was downloaded so far.
  void cancel(String id) {
    final task = taskFor(id);
    if (task == null || !(task.active || task.status == DownloadStatus.paused)) return;
    task.status = DownloadStatus.cancelled;
    task.speed = null;
    unawaited(_wipeAfterStop(task));
    _changed();
  }

  void retry(String id) {
    final task = taskFor(id);
    if (task == null ||
        (task.status != DownloadStatus.failed && task.status != DownloadStatus.cancelled)) {
      return;
    }
    // A failed download resumes its .part file, so the bar keeps its place until new progress arrives; a cancelled one was wiped.
    if (task.status == DownloadStatus.cancelled) {
      task.downloaded = 0;
      task.total = null;
    }
    task.status = DownloadStatus.queued;
    task.error = null;
    _changed();
  }

  /// Removes [id] from the list, and its files from disk when [deleteFiles].
  Future<void> remove(String id, {bool deleteFiles = false}) async {
    final task = taskFor(id);
    if (task == null) return;
    _drop(task);
    _stop(id);
    _changed();
    if (deleteFiles) await _wipeAfterStop(task);
  }

  Future<void> _wipeAfterStop(DownloadTask task) async {
    if (_active.contains(task.id)) {
      _stop(task.id);
      _wipe.add(task.id);
    } else {
      await _deleteFiles(task);
    }
  }

  void _stop(String id) {
    if (_active.contains(id) && (taskFor(id)?.item.isLive ?? false)) _stopping.add(id);
    final process = _processes[id];
    if (process == null) return;
    _stopping.add(id);
    process.kill();
  }

  void _changed() {
    notifyListeners();
    _saveSoon();
    _pump();
  }

  /// Whether a download or recording is running.
  bool get working => _active.isNotEmpty;

  int _held = 0;

  /// Runs [step] with no new task starting meanwhile, as while the cache
  /// they use is being cleared.
  Future<T> holding<T>(Future<T> Function() step) async {
    _held++;
    try {
      return await step();
    } finally {
      _held--;
      _pump();
    }
  }

  /// Starts queued tasks while there are free places.
  void _pump() {
    if (_held > 0) return;
    if (_closing) return;
    for (final task in tasks.reversed.toList()) {
      if (task.status != DownloadStatus.queued || _active.contains(task.id)) continue;
      // A recording runs as long as the live and takes no download's place;
      // recordings have their own limit.
      final live = task.item.isLive;
      if (!live && _active.length - _recordings.length >= maxConcurrent) continue;
      if (live && _recordTasks.length >= maxRecordings) continue;
      _active.add(task.id);
      task.status = DownloadStatus.downloading;
      if (live) {
        final id = task.id;
        _recordTasks[id] = _record(task).whenComplete(() {
          unawaited(_recordTasks.remove(id));
          _pump();
        });
      } else {
        unawaited(_run(task));
      }
    }
  }

  /// yt-dlp's arguments for [task].
  List<String> arguments(DownloadTask task, {String? cookies}) {
    final o = options?.call() ?? const DownloadOptions();
    final selection = task.selection;
    final audio = selection?.audioOnly ?? task.quality.audioOnly;
    final joins = _joins(task);
    return [
      '--no-warnings',
      '--newline',
      '--progress',
      '--no-simulate',
      '--no-playlist',
      '--windows-filenames',
      '--extractor-retries', '3',
      '--retries', '10',
      '--fragment-retries', '10',
      // Formats sent in pieces (HLS, DASH fragments) fetch four at a time.
      '--concurrent-fragments', '4',
      if (o.cacheDirectory != null) ...['--cache-dir', o.cacheDirectory!],
      if (o.deno != null) ...['--js-runtimes', 'deno:${o.deno!}'],
      if (o.proxy != null) ...['--proxy', o.proxy!],
      if (cookies != null) ...['--cookies', cookies],
      '--paths', task.directory,
      '-o', joins ? _joinedPart : '%(title).80B [%(id)s].%(ext)s',
      // One sidecar and one set of subtitles for the joined file.
      if (joins) ...[
        '-o',
        'infojson:%(title).80B [%(id)s].%(ext)s',
        '-o',
        'subtitle:%(title).80B [%(id)s].%(ext)s'
      ],
      '--progress-template', DownloadProgress.progressTemplate,
      '--print', DownloadProgress.filePrint,
      // yt-dlp keeps the cookies it used in the info file, so a signed-in
      // download prints only the keys the sidecar keeps and writes no file.
      if (cookies == null)
        '--write-info-json'
      else ...['--print', 'video:$_infoPrefix%(.{${_sidecarKeys.join(',')}})j'],
      '--format',
      joins
          ? selection?.joinFormat() ?? task.quality.joinFormat()
          : selection?.format() ?? task.quality.format(),
      // Files are kept as YouTube sends them, which the core reads; yt-dlp
      // never runs an ffmpeg it may find on PATH.
      '--fixup', 'never',
      // Subtitles picked in the dialog are saved by the app afterwards.
      if (!audio && o.subtitleLanguages != null && task.selection?.subtitles == null) ...[
        '--write-subs',
        if (o.autoSubtitles) '--write-auto-subs',
        '--sub-langs', o.subtitleLanguages!,
        '--sub-format', 'vtt/best',
        '--sleep-subtitles', '1',
        // A subtitle YouTube refuses (429) is skipped, not the whole video.
        '--ignore-errors',
      ],
      '--', task.item.url,
    ];
  }

  /// Records live [task] until it ends or is stopped, then joins what was
  /// recorded. A task left recording when Lumtub closed has its files
  /// joined instead.
  Future<void> _record(DownloadTask task) async {
    final id = task.id;
    final recorder = this.recorder;
    if (recorder == null || join == null) {
      task.status = DownloadStatus.failed;
      task.error = tr('Live streams cannot be downloaded');
      _active.remove(id);
      _changed();
      return;
    }
    var stem = task.filePath;
    final earlier = stem != null && File(recordFiles(stem).first).existsSync();
    String? error;
    if (!earlier) {
      final now = DateTime.now();
      String two(int n) => '$n'.padLeft(2, '0');
      final title = task.item.title
          .replaceAll(RegExp(r'[\\/:*?"<>|\x00-\x1F]'), '_')
          .replaceAll(RegExp(r'\s+'), ' ')
          .trim();
      final short = title.length > 80 ? title.substring(0, 80).trim() : title;
      stem =
          '${task.directory}${Platform.pathSeparator}$short [$id] ${now.year}-${two(now.month)}-${two(now.day)} ${two(now.hour)}-${two(now.minute)}';
      task.filePath = stem;
      _saveSoon();
      try {
        await Directory(task.directory).create(recursive: true);
        _recordings[id] = await recorder.start(id, stem);
      } catch (e) {
        error = friendlyFileError(e);
      }
      final recording = _recordings[id];
      if (recording != null) {
        var renewing = false;
        var last = (bytes: 0, at: DateTime.now());
        while (!_stopping.contains(id) && !_closing) {
          await Future<void>.delayed(const Duration(seconds: 1));
          if (_closing) break;
          final state = recorder.state(recording);
          final now = DateTime.now();
          final seconds = now.difference(last.at).inMilliseconds / 1000;
          task.downloaded = state.bytes;
          task.speed = seconds > 0 ? (state.bytes - last.bytes) / seconds : null;
          last = (bytes: state.bytes, at: now);
          progress.value++;
          if (!state.running) {
            error = state.error;
            break;
          }
          if (state.renew && !renewing) {
            renewing = true;
            unawaited(recorder
                .renew(recording, id)
                .catchError((Object e) => logWarn('Recording $id: no new address: $e'))
                .whenComplete(() => renewing = false));
          }
        }
        if (_recordings.remove(id) != null) error = await recorder.stop(recording) ?? error;
      }
    }
    if (_closing) {
      _active.remove(id);
      return;
    }
    final stopped = _stopping.remove(id);
    task.speed = null;
    if (_wipe.remove(id)) {
      await _deleteFiles(task);
    } else if (task.status != DownloadStatus.cancelled) {
      final files = recordFiles(stem);
      final recorded = files.every((f) => File(f).existsSync() && File(f).lengthSync() > 0);
      if (!recorded) {
        task.status = DownloadStatus.failed;
        task.error = error ?? tr('The downloaded file was not found');
      } else {
        if (error != null) logWarn('Recording $id stopped: $error');
        await _finishRecording(task, stem, files);
      }
    }
    if (stopped && task.status == DownloadStatus.paused) task.status = DownloadStatus.done;
    _active.remove(id);
    _changed();
  }

  Future<void> _finishRecording(DownloadTask task, String stem, List<String> files) async {
    task.status = DownloadStatus.downloading;
    task.finishing = true;
    _changed();
    File? coverFile;
    try {
      final bytes = await cover?.call(task.id);
      if (bytes != null) coverFile = await File('$stem.cover.jpg').writeAsBytes(bytes);
    } catch (e) {
      logWarn('No cover for ${task.id} inside the file: $e');
    }
    final joined = await join!(JoinRequest(
        video: files[0],
        audio: files[1],
        stem: stem,
        title: task.item.title,
        cover: coverFile?.path));
    task.finishing = false;
    try {
      await coverFile?.delete();
    } on FileSystemException {
      // Left for the user.
    }
    final out = joined.path;
    if (out == null) {
      task.status = DownloadStatus.failed;
      task.error = joined.error ?? tr('The downloaded file was not found');
      return;
    }
    for (final part in files) {
      try {
        await File(part).delete();
      } on FileSystemException {
        // Left for the user.
      }
    }
    // Played from the file now, not as the live it was.
    task.item = task.item.withLiveStatus('was_live');
    try {
      await LocalVideo.sidecarOf(out).writeAsString(
          jsonEncode({
            'id': task.id,
            'title': task.item.title,
            'channel': task.item.channel,
            'webpage_url': task.item.url,
            'was_live': true,
          }),
          flush: true);
    } catch (e) {
      logError('Could not save the offline info of ${task.id}', e);
    }
    task.filePath = out;
    task.total = task.downloaded = File(out).lengthSync();
    task.status = DownloadStatus.done;
    onFinished?.call(task);
  }

  /// What yt-dlp says when YouTube takes the address for a bot.
  static final _botCheck =
      RegExp(r'not a bot|confirm you.?re not|Sign in to confirm', caseSensitive: false);

  /// Prefix of the line a signed-in download prints its info on.
  static const _infoPrefix = 'lumtub-info|';

  Future<void> _run(DownloadTask task) async {
    final id = task.id;
    final printed = <String>[];
    final errors = <String>[];
    String? shown;
    String? info;
    var exitCode = -1;
    Future<int> attempt(String? cookies) async {
      printed.clear();
      errors.clear();
      info = null;
      try {
        await Directory(task.directory).create(recursive: true);
        final env = {
          ...?environment?.call(),
          // So that titles in the printed path survive the pipe on Windows.
          'PYTHONUTF8': '1',
          'PYTHONIOENCODING': 'utf-8',
        };
        final process =
            await _start(ytDlpPath, arguments(task, cookies: cookies), environment: env);
        _processes[id] = process;
        lowerPriority(process.pid);
        // A pause that came while the process was starting.
        if (task.status != DownloadStatus.downloading) _stop(id);
        void line(String text) {
          final progress = DownloadProgress.parse(text);
          if (progress != null) {
            _progress(task, progress);
            return;
          }
          final path = DownloadProgress.parseFile(text);
          if (path != null) {
            printed.add(path);
          } else if (text.startsWith(_infoPrefix)) {
            info ??= text.substring(_infoPrefix.length);
          } else if (text.trim().isNotEmpty) {
            errors.add(text.trim());
            if (errors.length > 20) errors.removeAt(0);
          }
        }

        final decoder = const Utf8Decoder(allowMalformed: true);
        final done = [
          process.stdout.transform(decoder).transform(const LineSplitter()).forEach(line),
          process.stderr.transform(decoder).transform(const LineSplitter()).forEach(line),
        ];
        final code = await process.exitCode;
        await Future.wait(done);
        return code;
      } catch (e) {
        if (e is FileSystemException) {
          shown = friendlyFileError(e);
        } else {
          errors.add('$e');
        }
        return -1;
      }
    }

    bool refused() => errors.any(_botCheck.hasMatch);
    final signIn = blockedSignIn?.call();
    var signed = false;
    var triedSigned = false;
    if (signIn != null && signIn.recentlyBlocked && signIn.usable != null && signIn.take()) {
      logInfo('Download $id starts signed in: this network was taken for a bot a moment ago');
      signed = triedSigned = true;
      exitCode = await signIn.withCookies(id, attempt);
      if (exitCode != 0 && !_stopping.contains(id) && !refused()) {
        logInfo('Download $id failed signed in; trying without the account');
        signed = false;
        exitCode = await attempt(null);
      }
    } else {
      exitCode = await attempt(null);
    }
    if (exitCode != 0 && !signed && !_stopping.contains(id) && refused() && signIn != null) {
      signIn.noteBlocked();
      if (!triedSigned && signIn.usable != null && signIn.take()) {
        logInfo('Download $id was taken for a bot; trying again signed in');
        exitCode = await signIn.withCookies(id, attempt);
      }
    } else if (exitCode == 0 && !signed) {
      signIn?.noteAnswered();
    }
    _processes.remove(id);
    if (_stopping.remove(id)) {
      // Paused, cancelled or removed: the status was set by the caller.
    } else if (exitCode == 0) {
      await _finish(task, printed, info);
    } else {
      task.status = DownloadStatus.failed;
      task.speed = null;
      final raw = errors.lastWhere((e) => e.startsWith('ERROR'),
          orElse: () => errors.isEmpty ? 'yt-dlp exited with code $exitCode' : errors.last);
      task.error = shown ?? friendlyDownloadError(raw);
    }
    if (_wipe.remove(id)) await _deleteFiles(task);
    _active.remove(id);
    _changed();
  }

  void _progress(DownloadTask task, DownloadProgress p) {
    task.downloaded = p.downloaded;
    task.total = p.total;
    task.speed = p.speed;
    task.eta = p.eta;
    // Twice a second is plenty for the page.
    final now = DateTime.now();
    if (p.finished || now.difference(_notified) >= const Duration(milliseconds: 500)) {
      _notified = now;
      progress.value++;
    }
  }

  Future<void> _finish(DownloadTask task, List<String> printed, [String? info]) async {
    var path = printed.lastOrNull;
    List<SkipSegment>? segments;
    var cut = const <(Duration, Duration)>[];
    if (_joins(task) && printed.length >= 2) {
      if (options?.call().cutSponsors ?? false) segments = await _segments(task);
      final stem = printed.first.replaceFirst(_partSuffix, '');
      final container = task.selection?.container.name ?? 'auto';
      File? coverFile;
      if (container != 'webm') {
        try {
          final bytes = await cover?.call(task.id);
          if (bytes != null) coverFile = await File('$stem.cover.jpg').writeAsBytes(bytes);
        } catch (e) {
          logWarn('No cover for ${task.id} inside the file: $e');
        }
      }
      final subtitles = await _subtitlesFor(task, stem, styled: container != 'webm');
      final joined = await join!(JoinRequest(
        video: printed.first,
        audio: printed.last,
        stem: stem,
        container: container,
        subtitles: subtitles,
        title: task.item.title,
        cover: coverFile?.path,
        cut: [for (final s in segments ?? const <SkipSegment>[]) (s.start, s.end)],
      ));
      final out = joined.path;
      // Beside an MP4, whose own subtitle tracks hold little of the style,
      // the styled ASS stays, named so other players load it with the
      // video, its times moved past stretches cut out as the file's are.
      // The core moved the subtitles it was given; the ones saved beside
      // the file in one language each are moved here.
      if (out != null && joined.cut.isNotEmpty) {
        await _shiftSideSubtitles(stem, {for (final s in subtitles) s.path}, joined.cut);
      }
      final keepAss = out != null && !out.toLowerCase().endsWith('.mkv');
      for (final s in subtitles) {
        final ass = s.ass;
        if (ass == null || !keepAss) continue;
        try {
          if (joined.cut.isNotEmpty) {
            final file = File(ass);
            await file.writeAsString(
                shiftAss(await file.readAsString(), (at) => shiftPastCuts(at, joined.cut)));
          }
          await File(ass).rename(sideAssFor(s.path));
        } on FileSystemException catch (e) {
          logWarn('Could not keep the styled subtitles beside ${task.id}: ${e.message}');
        }
      }
      for (final path in [coverFile?.path, for (final s in subtitles) s.ass]) {
        if (path == null || !await File(path).exists()) continue;
        try {
          await File(path).delete();
        } on FileSystemException {
          // Left for the user.
        }
      }
      if (out == null) {
        task.status = DownloadStatus.failed;
        task.speed = null;
        task.error = joined.error ?? tr('The downloaded file was not found');
        return;
      }
      for (final part in printed) {
        try {
          await File(part).delete();
        } on FileSystemException {
          // Left for the user.
        }
      }
      path = out;
      cut = joined.cut;
    }
    if (path == null || !await File(path).exists()) path = await _findMedia(task);
    if (path == null) {
      task.status = DownloadStatus.failed;
      task.error = tr('The downloaded file was not found');
      return;
    }
    // A single file keeps the subtitles picked beside it.
    if (!_joins(task) && task.selection?.subtitles != null) {
      await _subtitlesFor(task, path.replaceFirst(RegExp(r'\.[^.\\/]+$'), ''));
    }
    // The offline info is saved before the task says done, so whoever
    // opens the finished file reads the whole sidecar, not one half written.
    try {
      await _writeSidecar(task, path, segments ?? await _segments(task), cut, info);
    } catch (e) {
      logError('Could not save the offline info of ${task.id}', e);
    }
    task.filePath = path;
    task.status = DownloadStatus.done;
    task.speed = null;
    task.eta = null;
    task.downloaded = task.total ?? task.downloaded;
    onFinished?.call(task);
  }

  /// The subtitles of [task] beside [stem]: those picked in the dialog,
  /// written now, else those yt-dlp saved.
  Future<List<SavedSubtitle>> _subtitlesFor(DownloadTask task, String stem,
      {bool styled = false}) async {
    final picked = task.selection?.subtitles;
    if (picked == null) {
      return [
        for (final s in await subtitleFilesOf(stem))
          (path: s.path, language: s.language, name: '', lines: false, ass: null)
      ];
    }
    if (picked.isEmpty || saveSubtitles == null) return const [];
    try {
      return await saveSubtitles!(task, stem, picked, styled: styled);
    } catch (e) {
      logWarn('No subtitles for ${task.id}: $e');
      return const [];
    }
  }

  /// The subtitle files yt-dlp saved beside [stem] (`stem.en.vtt`), each
  /// with its language.
  static Future<List<({String path, String language})>> subtitleFilesOf(String stem) async {
    final file = File(stem);
    final name = file.uri.pathSegments.last;
    final found = <({String path, String language})>[];
    try {
      await for (final entity in file.parent.list()) {
        final other = entity.uri.pathSegments.last;
        if (entity is! File || !other.startsWith('$name.')) continue;
        final match =
            RegExp(r'^\.([A-Za-z0-9_-]+)\.(vtt|srt)$').firstMatch(other.substring(name.length));
        if (match != null) {
          found.add((path: entity.path, language: match[1]!.replaceFirst(RegExp(r'-orig$'), '')));
        }
      }
    } on FileSystemException {
      // None then.
    }
    found.sort((a, b) => a.path.compareTo(b.path));
    return found;
  }

  static const _sidecarKeys = [
    'id',
    'title',
    'channel',
    'uploader',
    'channel_url',
    'channel_id',
    'upload_date',
    'view_count',
    'like_count',
    'description',
    'duration',
    'chapters',
    'webpage_url',
    'vcodec',
    'language',
  ];

  Future<List<SkipSegment>> _segments(DownloadTask task) async {
    try {
      return await sponsorSegments?.call(task.id) ?? const [];
    } catch (_) {
      // Nothing skipped or cut then.
      return const [];
    }
  }

  /// Cuts yt-dlp's `.info.json` down to what the watch page shows (its
  /// format list is large and its addresses expire) and adds the
  /// SponsorBlock segments, so playback can restore both offline. Times
  /// are moved past the stretches [cut] out of the file, and segments
  /// wholly cut are left out.
  Future<void> _writeSidecar(
      DownloadTask task, String media, List<SkipSegment> segments, List<(Duration, Duration)> cut,
      [String? info]) async {
    final sidecar = LocalVideo.sidecarOf(media);
    var full = <String, dynamic>{};
    final text = info ?? (await sidecar.exists() ? await sidecar.readAsString() : null);
    if (text != null) {
      final data = await decodeJsonInBackground(text);
      if (data is Map<String, dynamic>) full = data;
    }
    final kept = <Map<String, Object>>[];
    for (final s in segments) {
      final start = shiftPastCuts(s.start, cut), end = shiftPastCuts(s.end, cut);
      if (end > start) {
        kept.add(
            {'start': start.inMilliseconds, 'end': end.inMilliseconds, 'category': s.category});
      }
    }
    await sidecar.writeAsString(
        jsonEncode({
          for (final key in _sidecarKeys)
            if (full[key] != null)
              key: key == 'chapters' && cut.isNotEmpty
                  ? shiftChapters(full[key], cut)
                  : key == 'duration' && cut.isNotEmpty && full[key] is num
                      ? _shiftSeconds(full[key] as num, cut)
                      : full[key],
          'lumtub': {'sponsorblock': kept},
        }),
        flush: true);
  }

  /// Moves the times of the SRT and WebVTT files beside [stem] that are
  /// not in [moved] past the stretches [cut] out of the video.
  Future<void> _shiftSideSubtitles(
      String stem, Set<String> moved, List<(Duration, Duration)> cut) async {
    final name = stem.substring(stem.lastIndexOf(RegExp(r'[\\/]')) + 1);
    try {
      await for (final entity in File(stem).parent.list(followLinks: false)) {
        final file = entity.uri.pathSegments.last;
        if (entity is! File ||
            moved.contains(entity.path) ||
            !file.startsWith('$name.') ||
            !RegExp(r'\.(srt|vtt)$').hasMatch(file)) {
          continue;
        }
        final cues = [
          for (final c in parseSubtitleCues(await entity.readAsString()))
            if (shiftPastCuts(c.end, cut) case final end when end > shiftPastCuts(c.start, cut))
              (start: shiftPastCuts(c.start, cut), end: end, text: c.text),
        ];
        await entity.writeAsString(file.endsWith('.srt') ? toSrt(cues) : toVtt(cues));
      }
    } on FileSystemException catch (e) {
      logWarn('Could not move the subtitles beside $name past the cut stretches: ${e.message}');
    }
  }

  /// The styled ASS kept beside a download for the subtitle file at
  /// [path]: the same name with `.ass`.
  static String sideAssFor(String path) => '${path.replaceFirst(RegExp(r'\.(srt|vtt)$'), '')}.ass';

  /// Where [at] lands once the stretches [cut] (in order) are left out: a
  /// time inside one lands where it starts.
  static Duration shiftPastCuts(Duration at, List<(Duration, Duration)> cut) {
    var shifted = at;
    for (final (from, to) in cut) {
      if (at >= to) {
        shifted -= to - from;
      } else if (at > from) {
        shifted -= at - from;
      }
    }
    return shifted;
  }

  static double _shiftSeconds(num seconds, List<(Duration, Duration)> cut) =>
      shiftPastCuts(Duration(milliseconds: (seconds * 1000).round()), cut).inMilliseconds / 1000;

  /// yt-dlp's chapter list moved past [cut]; chapters wholly cut are left out.
  static Object? shiftChapters(Object? chapters, List<(Duration, Duration)> cut) {
    if (chapters is! List) return chapters;
    return [
      for (final c in chapters.whereType<Map<dynamic, dynamic>>())
        if (c['start_time'] is num && c['end_time'] is num)
          if ((_shiftSeconds(c['start_time'] as num, cut), _shiftSeconds(c['end_time'] as num, cut))
              case (final start, final end) when end > start)
            {...c, 'start_time': start, 'end_time': end},
    ];
  }

  /// The media file of [task] in its folder, by the `[id]` in its name.
  Future<String?> _findMedia(DownloadTask task) async {
    try {
      await for (final entity in Directory(task.directory).list(followLinks: false)) {
        final name = entity.uri.pathSegments.last;
        if (entity is File &&
            name.contains('[${task.id}]') &&
            RegExp(r'\.(mp4|m4a|webm|mkv|mp3|opus)$').hasMatch(name)) {
          return entity.path;
        }
      }
    } on FileSystemException {
      // Not found.
    }
    return null;
  }

  /// Every file Lumtub wrote for [task]: the video, partial data, sidecar
  /// and subtitles, which all carry the video id in their name.
  Future<void> _deleteFiles(DownloadTask task) async {
    try {
      final dir = Directory(task.directory);
      if (!await dir.exists()) return;
      await for (final entity in dir.list(followLinks: false)) {
        if (entity is File && entity.uri.pathSegments.last.contains('[${task.id}]')) {
          try {
            await entity.delete();
          } on FileSystemException {
            // Still in use; left for the user.
          }
        }
      }
    } on FileSystemException {
      // Nothing to delete.
    }
  }

  // Playback.

  /// The downloaded [id] when its file is still there.
  Future<LocalVideo?> localVideo(String id) async {
    final task = taskFor(id);
    final path = task?.filePath;
    if (task == null || task.status != DownloadStatus.done || path == null) return null;
    final media = File(path);
    if (!await media.exists()) return null;
    // One play asks several times; the files do not change in between.
    final recent = _recentLocal;
    if (recent != null &&
        recent.path == path &&
        DateTime.now().difference(recent.at) < const Duration(seconds: 10)) {
      return recent.video;
    }
    // The sidecar and the folder listing are read away from the UI isolate.
    final video = Isolate.run(() => LocalVideo.read(media));
    _recentLocal = (path: path, at: DateTime.now(), video: video);
    return video;
  }

  ({String path, DateTime at, Future<LocalVideo> video})? _recentLocal;

  @override
  void dispose() {
    _closing = true;
    final recorder = this.recorder;
    for (final recording in _recordings.values) {
      if (recorder != null) {
        unawaited(recorder
            .stop(recording)
            .then<void>((_) {}, onError: (Object e) => logWarn('A recording did not stop: $e')));
      }
    }
    _recordings.clear();
    for (final process in _processes.values) {
      process.kill();
    }
    _saveTimer?.cancel();
    progress.dispose();
    super.dispose();
  }
}

/// A picture and a sound file for the core to join, and what goes inside
/// besides.
class JoinRequest {
  const JoinRequest(
      {required this.video,
      required this.audio,
      required this.stem,
      this.container = 'auto',
      this.subtitles = const [],
      this.title,
      this.cover,
      this.cut = const []});
  final String video;
  final String audio;

  /// The joined file's path without its extension.
  final String stem;

  /// mp4, webm, mkv, or `auto` for the one that fits the streams.
  final String container;
  final List<SavedSubtitle> subtitles;
  final String? title;

  /// A JPEG file.
  final String? cover;

  /// Stretches to leave out; the core narrows each to keyframes inside it.
  final List<(Duration, Duration)> cut;

  Map<String, Object?> toJson() => {
        'video': video,
        'audio': audio,
        'out': stem,
        'container': container,
        'subtitles': [
          for (final s in subtitles)
            {
              'path': s.path,
              'language': s.language,
              if (s.name.isNotEmpty) 'name': s.name,
              if (s.lines) 'lines': true,
              if (s.ass != null) 'ass': s.ass
            },
        ],
        if (title != null) 'title': title,
        if (cover != null) 'cover': cover,
        if (cut.isNotEmpty)
          'cut': [
            for (final (from, to) in cut) [from.inMilliseconds / 1000, to.inMilliseconds / 1000]
          ],
      };
}
