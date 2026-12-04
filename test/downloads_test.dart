import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/blocked_sign_in.dart';
import 'package:lumtub/downloads/download_manager.dart';
import 'package:lumtub/downloads/download_models.dart';
import 'package:lumtub/downloads/download_selection.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/sponsor_block.dart';
import 'package:lumtub/stream_resolver.dart' show MembersCookies;
import 'package:lumtub/video_codec.dart';

class FakeProcess implements Process {
  final _stdout = StreamController<List<int>>();
  final _stderr = StreamController<List<int>>();
  final _exit = Completer<int>();
  bool killed = false;

  void out(String line) => _stdout.add(utf8.encode('$line\n'));
  void err(String line) => _stderr.add(utf8.encode('$line\n'));
  Future<void> exit(int code) async {
    await _stdout.close();
    await _stderr.close();
    if (!_exit.isCompleted) _exit.complete(code);
  }

  @override
  Stream<List<int>> get stdout => _stdout.stream;
  @override
  Stream<List<int>> get stderr => _stderr.stream;
  @override
  Future<int> get exitCode => _exit.future;
  @override
  bool kill([ProcessSignal signal = ProcessSignal.sigterm]) {
    killed = true;
    unawaited(exit(-15));
    return true;
  }

  @override
  int get pid => 1;
  @override
  IOSink get stdin => throw UnimplementedError();
}

/// Records by writing a little to each file every call of [state].
class FakeRecorder implements LiveRecorder {
  final stems = <String>[];
  final stopped = <int>[];
  var _bytes = 0;

  @override
  Future<int> start(String videoId, String stem) async {
    stems.add(stem);
    for (final f in DownloadManager.recordFiles(stem)) {
      File(f).writeAsStringSync('');
    }
    return stems.length;
  }

  @override
  ({int bytes, bool running, bool renew, String? error}) state(int id) {
    for (final f in DownloadManager.recordFiles(stems[id - 1])) {
      File(f).writeAsStringSync('fragment', mode: FileMode.append);
    }
    _bytes += 16;
    return (bytes: _bytes, running: true, renew: false, error: null);
  }

  @override
  Future<void> renew(int id, String videoId) async {}

  @override
  Future<String?> stop(int id) async {
    stopped.add(id);
    return null;
  }
}

VideoItem video(String id) => VideoItem(
    id: id, title: 'Video $id', channel: 'Channel', url: 'https://www.youtube.com/watch?v=$id');

void main() {
  group('progress lines', () {
    test('parses bytes, speed and eta', () {
      final p = DownloadProgress.parse('lumtub|downloading|524288|1048576|NA|2097152.5|12')!;
      expect(p.downloaded, 524288);
      expect(p.total, 1048576);
      expect(p.speed, 2097152.5);
      expect(p.eta, 12);
      expect(p.fraction, 0.5);
      expect(p.finished, isFalse);
    });

    test('falls back to the estimated total and tolerates NA', () {
      final p = DownloadProgress.parse('lumtub|downloading|1000|NA|4000|NA|NA')!;
      expect(p.total, 4000);
      expect(p.speed, isNull);
      expect(p.eta, isNull);
      expect(DownloadProgress.parse('lumtub|finished|100|100|NA|NA|NA')!.finished, isTrue);
      expect(DownloadProgress.parse('lumtub|downloading|NA|NA|NA|NA|NA')!.fraction, isNull);
    });

    test('ignores other output and finds the printed file', () {
      expect(DownloadProgress.parse('[download] 5%'), isNull);
      expect(DownloadProgress.parse('lumtub|downloading|1'), isNull);
      expect(
          DownloadProgress.parseFile(r'lumtub-file|C:\Videos\a [x].mp4'), r'C:\Videos\a [x].mp4');
      expect(DownloadProgress.parseFile('something else'), isNull);
    });
  });

  test('formats depend on quality and whether the core joins', () {
    expect(DownloadQuality.audio.format(), 'ba[ext=m4a]/ba');
    expect(DownloadQuality.p1080.joinFormat(),
        startsWith('bv[height<=1080][dynamic_range=SDR]/bv[height<=1080]/bv,'));
    expect(DownloadQuality.best.joinFormat(), startsWith('bv[dynamic_range=SDR]/bv,'));
    expect(DownloadQuality.p720.format(), contains('height<=720'));
    // yt-dlp never merges: nothing may ask for it.
    for (final q in DownloadQuality.values) {
      expect(q.format(), isNot(contains('+')));
    }
  });

  group('queue', () {
    late Directory dir;
    late List<FakeProcess> processes;
    late List<List<String>> started;
    late Map<String, String> lastEnvironment;

    final finished = <DownloadTask>[];
    setUp(() async {
      finished.clear();
      dir = await Directory.systemTemp.createTemp('lumtub_downloads');
      processes = [];
      started = [];
      lastEnvironment = {};
    });
    final managers = <DownloadManager>[];
    tearDown(() async {
      // Windows refuses to delete a folder while a list write is open.
      for (final m in managers) {
        await m.flush();
      }
      managers.clear();
      for (var i = 0;; i++) {
        try {
          return await dir.delete(recursive: true);
        } on FileSystemException {
          if (i == 20) rethrow;
          await Future<void>.delayed(const Duration(milliseconds: 50));
        }
      }
    });

    final joined = <List<String>>[];
    DownloadManager manager({
      List<SkipSegment> segments = const [],
      Future<Joined> Function(JoinRequest request)? join,
      Future<List<int>?> Function(String id)? cover,
      bool cutSponsors = false,
      LiveRecorder? recorder,
      Future<List<SavedSubtitle>> Function(DownloadTask task, String stem, DownloadSubtitles picked,
              {bool styled})?
          saveSubtitles,
      BlockedSignIn? signIn,
    }) =>
        _track(
            managers,
            DownloadManager(
              file: File('${dir.path}/downloads.json'),
              ytDlpPath: 'yt-dlp',
              defaultDirectory: '${dir.path}/videos',
              start: (exe, args, {environment}) async {
                final process = FakeProcess();
                processes.add(process);
                started.add(args);
                lastEnvironment = environment ?? {};
                return process;
              },
              options: () => DownloadOptions(
                  proxy: 'http://127.0.0.1:7890',
                  deno: 'deno.exe',
                  subtitleLanguages: '(zh|en).*',
                  autoSubtitles: true,
                  cutSponsors: cutSponsors),
              sponsorSegments: (id) async => segments,
              onFinished: finished.add,
              join: join,
              cover: cover,
              recorder: recorder,
              saveSubtitles: saveSubtitles,
              blockedSignIn: () => signIn,
            ));

    Future<void> settle() => Future<void>.delayed(const Duration(milliseconds: 80));

    /// Waits for [done], for at most a few seconds: file writes can be slow
    /// while the whole suite runs.
    Future<void> until(bool Function() done) async {
      for (var i = 0; i < 100 && !done(); i++) {
        await Future<void>.delayed(const Duration(milliseconds: 30));
      }
    }

    test(
        'a download taken for a bot is tried again signed in only with the setting on, and the next starts signed in',
        () async {
      final cookies = _Cookies();
      var on = false;
      final signIn = BlockedSignIn(
          cookies: () => cookies,
          enabled: () => on,
          directory: () => Directory('${dir.path}/info'));
      final m = manager(signIn: signIn);
      const bot =
          "ERROR: [youtube] aaaaaaaaaaa: Sign in to confirm you're not a bot. Use --cookies-from-browser or --cookies for the authentication.";
      m.add(video('aaaaaaaaaaa'), DownloadQuality.best);
      await until(() => processes.isNotEmpty);
      processes.last.err(bot);
      await processes.last.exit(1);
      await until(() => m.taskFor('aaaaaaaaaaa')!.status == DownloadStatus.failed);
      expect(processes, hasLength(1), reason: 'off by default');
      expect(m.taskFor('aaaaaaaaaaa')!.status, DownloadStatus.failed);
      expect(signIn.recentlyBlocked, isTrue);
      unawaited(m.remove('aaaaaaaaaaa'));
      await settle();

      on = true;
      final before = processes.length;
      m.add(video('bbbbbbbbbbb'), DownloadQuality.best);
      await until(() => processes.length > before);
      expect(started.last, contains('--cookies'),
          reason: 'refused a moment ago: signed in from the start');
      final path = started.last[started.last.indexOf('--cookies') + 1];
      expect(File(path).existsSync(), isTrue);
      await processes.last.exit(1);
      // Failed signed in for another reason: tried once more without the account.
      await until(() => processes.length > before + 1);
      expect(cookies.wiped, [path]);
      expect(File(path).existsSync(), isFalse);
      expect(started.last, isNot(contains('--cookies')));
      processes.last.err(bot);
      await processes.last.exit(1);
      await until(() => m.taskFor('bbbbbbbbbbb')!.status == DownloadStatus.failed);
      expect(processes, hasLength(before + 2), reason: 'one signed-in try per download');
      expect(signIn.usedThisHour, 1);
    });

    test('runs at most two downloads at once and starts the next when one ends', () async {
      final m = manager();
      for (final id in ['aaaaaaaaaaa', 'bbbbbbbbbbb', 'ccccccccccc']) {
        m.add(video(id), DownloadQuality.best);
      }
      await until(() => processes.length >= 2);
      await settle();
      expect(processes, hasLength(2));
      // Oldest first; the two processes may start in either order.
      expect(started.map((a) => a.last.substring(a.last.length - 11)).toSet(),
          {'aaaaaaaaaaa', 'bbbbbbbbbbb'});
      expect(m.taskFor('ccccccccccc')!.status, DownloadStatus.queued);
      await processes[started.indexWhere((a) => a.last.endsWith('aaaaaaaaaaa'))].exit(1);
      await until(() => processes.length >= 3);
      expect(processes, hasLength(3));
      expect(m.taskFor('aaaaaaaaaaa')!.status, DownloadStatus.failed);
      expect(m.taskFor('ccccccccccc')!.status, DownloadStatus.downloading);
    });

    test('the number of downloads at once can be raised, is saved and stays within 1 to 5',
        () async {
      final m = manager();
      for (final id in ['aaaaaaaaaaa', 'bbbbbbbbbbb', 'ccccccccccc', 'ddddddddddd']) {
        m.add(video(id), DownloadQuality.best);
      }
      await until(() => processes.length >= 2);
      await settle();
      expect(processes, hasLength(2));
      await m.setMaxConcurrent(3);
      await until(() => processes.length >= 3);
      await settle();
      expect(processes, hasLength(3));
      expect(m.taskFor('ddddddddddd')!.status, DownloadStatus.queued);
      await m.setMaxConcurrent(9);
      expect(m.maxConcurrent, DownloadManager.maxConcurrentLimit);
      await m.setMaxConcurrent(1);
      await m.flush();
      final again = manager();
      await again.load();
      expect(again.maxConcurrent, 1);
      for (final p in processes) {
        await p.exit(1);
      }
    });

    test('no download starts while the cache is being cleared', () async {
      final m = manager();
      final release = Completer<void>();
      final clearing = m.holding(() => release.future);
      m.add(video('aaaaaaaaaaa'), DownloadQuality.best);
      await settle();
      expect(processes, isEmpty);
      expect(m.working, isFalse);
      release.complete();
      await clearing;
      await until(() => processes.isNotEmpty);
      expect(processes, hasLength(1));
      expect(m.working, isTrue);
    });

    test('shows progress and finishes with the printed file, a sidecar and segments', () async {
      final m = manager(
          segments: const [SkipSegment(Duration(seconds: 5), Duration(seconds: 12), 'sponsor')]);
      m.add(video('aaaaaaaaaaa'), DownloadQuality.p720);
      await settle();
      final file = File('${dir.path}/videos/Video [aaaaaaaaaaa].mp4')..createSync(recursive: true);
      File('${dir.path}/videos/Video [aaaaaaaaaaa].info.json').writeAsStringSync(jsonEncode({
        'title': 'Video',
        'vcodec': 'av01.0.12M.08',
        'chapters': [
          {'title': 'Intro', 'start_time': 0, 'end_time': 10},
          {'title': 'Main', 'start_time': 10, 'end_time': 20}
        ],
        'formats': List.generate(50, (i) => {'url': 'https://x/$i'}),
      }));
      File('${dir.path}/videos/Video [aaaaaaaaaaa].en.vtt').writeAsStringSync('WEBVTT');
      processes[0].out('lumtub|downloading|500|1000|NA|250.0|2');
      await settle();
      final task = m.taskFor('aaaaaaaaaaa')!;
      expect(task.fraction, 0.5);
      expect(task.speed, 250.0);
      processes[0].out('lumtub-file|${file.path}');
      await processes[0].exit(0);
      await until(() => task.status == DownloadStatus.done);
      expect(task.filePath, file.path);

      final local = (await m.localVideo('aaaaaaaaaaa'))!;
      expect(local.info.containsKey('formats'), isFalse);
      expect(local.info['title'], 'Video');
      expect(local.videoCodec, VideoCodec.av1);
      expect(VideoDetails.fromJson(local.info).chapters, hasLength(2));
      expect(local.segments.single.category, 'sponsor');
      expect(local.segments.single.end, const Duration(seconds: 12));
      expect(local.subtitles.map((f) => f.uri.pathSegments.last), ['Video [aaaaaaaaaaa].en.vtt']);
      expect(local.preferredSubtitle(['zh-Hans', 'en']).path, endsWith('.en.vtt'));
    });

    test('a file that went missing is not played locally', () async {
      final m = manager();
      m.add(video('aaaaaaaaaaa'), DownloadQuality.best);
      await until(() => processes.isNotEmpty);
      final file = File('${dir.path}/videos/x [aaaaaaaaaaa].mp4')..createSync(recursive: true);
      processes[0].out('lumtub-file|${file.path}');
      await processes[0].exit(0);
      await until(() => finished.isNotEmpty);
      expect(await m.localVideo('aaaaaaaaaaa'), isNotNull);
      expect(finished.single.filePath, file.path);
      file.deleteSync();
      expect(await m.localVideo('aaaaaaaaaaa'), isNull);
    });

    test(
        'pause keeps a slot until the process ends, resume continues, cancel deletes partial files',
        () async {
      final m = manager();
      m.add(video('aaaaaaaaaaa'), DownloadQuality.best);
      await settle();
      final partial = File('${dir.path}/videos/v [aaaaaaaaaaa].mp4.part')
        ..createSync(recursive: true);
      m.pause('aaaaaaaaaaa');
      await settle();
      expect(processes[0].killed, isTrue);
      expect(m.taskFor('aaaaaaaaaaa')!.status, DownloadStatus.paused);
      expect(partial.existsSync(), isTrue);
      m.resume('aaaaaaaaaaa');
      await settle();
      expect(processes, hasLength(2));
      expect(m.taskFor('aaaaaaaaaaa')!.status, DownloadStatus.downloading);
      m.cancel('aaaaaaaaaaa');
      await settle();
      expect(m.taskFor('aaaaaaaaaaa')!.status, DownloadStatus.cancelled);
      expect(partial.existsSync(), isFalse);
      m.retry('aaaaaaaaaaa');
      await settle();
      expect(processes, hasLength(3));
    });

    test('failure keeps the ERROR line and can be retried; duplicates are refused', () async {
      final m = manager();
      expect(m.add(video('aaaaaaaaaaa'), DownloadQuality.best), isNotNull);
      expect(m.add(video('aaaaaaaaaaa'), DownloadQuality.best), isNull);
      await until(() => processes.isNotEmpty);
      processes[0].err('ERROR: [youtube] aaaaaaaaaaa: Video unavailable');
      await processes[0].exit(1);
      await settle();
      final task = m.taskFor('aaaaaaaaaaa')!;
      expect(task.status, DownloadStatus.failed);
      expect(task.error, contains("isn't available"));
      expect(m.add(video('aaaaaaaaaaa'), DownloadQuality.audio), isNotNull);
      expect(m.tasks, hasLength(1));
    });

    test('arguments carry the proxy, Deno, format and subtitles, and never let yt-dlp run ffmpeg',
        () {
      final without = manager().arguments(
          DownloadTask(item: video('aaaaaaaaaaa'), quality: DownloadQuality.best, directory: 'D'));
      expect(without, containsAllInOrder(['--proxy', 'http://127.0.0.1:7890']));
      expect(without, containsAllInOrder(['--js-runtimes', 'deno:deno.exe']));
      expect(without, containsAllInOrder(['--sub-langs', '(zh|en).*']));
      expect(without,
          containsAll(['--write-subs', '--write-auto-subs', '--write-info-json', '--newline']));
      expect(without, isNot(contains('--merge-output-format')));
      expect(without[without.indexOf('--format') + 1], isNot(contains('+')));
      expect(without, containsAllInOrder(['--fixup', 'never']));
      expect(without.last, 'https://www.youtube.com/watch?v=aaaaaaaaaaa');

      final audio = manager().arguments(
          DownloadTask(item: video('aaaaaaaaaaa'), quality: DownloadQuality.audio, directory: 'D'));
      expect(audio, isNot(contains('--write-subs')));
    });

    test('with a joiner, the two streams come as files that are joined into one', () async {
      joined.clear();
      final requests = <JoinRequest>[];
      final m = manager(
          cover: (id) async => [0xFF, 0xD8, 1],
          join: (r) async {
            requests.add(r);
            expect(File(r.cover!).readAsBytesSync(), [0xFF, 0xD8, 1]);
            joined.add([r.video, r.audio, r.stem, r.container]);
            final out = '${r.stem}.webm';
            File(out).writeAsStringSync('joined');
            return (path: out, error: null, cut: const <(Duration, Duration)>[]);
          });
      expect(m.canMerge, isTrue);
      final best = m.arguments(
          DownloadTask(item: video('aaaaaaaaaaa'), quality: DownloadQuality.p720, directory: 'D'));
      expect(best[best.indexOf('--format') + 1],
          "bv[height<=720][dynamic_range=SDR]/bv[height<=720]/bv,ba[acodec~='^(opus|mp4a|ac-3|ec-3)']/ba[ext=m4a]");
      expect(best, containsAllInOrder(['-o', '%(title).80B [%(id)s].f%(format_id)s.%(ext)s']));
      expect(
          best,
          containsAllInOrder([
            '-o',
            'infojson:%(title).80B [%(id)s].%(ext)s',
            '-o',
            'subtitle:%(title).80B [%(id)s].%(ext)s'
          ]));
      expect(best, isNot(contains('--merge-output-format')));
      expect(best, isNot(contains('--ffmpeg-location')));
      expect(best, containsAllInOrder(['--fixup', 'never']));
      final audio = m.arguments(
          DownloadTask(item: video('aaaaaaaaaaa'), quality: DownloadQuality.audio, directory: 'D'));
      expect(audio[audio.indexOf('--format') + 1], 'ba[ext=m4a]/ba');

      m.add(video('aaaaaaaaaaa'), DownloadQuality.best);
      await until(() => processes.isNotEmpty);
      final picture = File('${dir.path}/videos/Video [aaaaaaaaaaa].f137.mp4')
        ..createSync(recursive: true);
      final sound = File('${dir.path}/videos/Video [aaaaaaaaaaa].f251.webm')
        ..createSync(recursive: true);
      File('${dir.path}/videos/Video [aaaaaaaaaaa].en-orig.vtt').writeAsStringSync('WEBVTT');
      File('${dir.path}/videos/Video [aaaaaaaaaaa].zh-Hans.vtt').writeAsStringSync('WEBVTT');
      File('${dir.path}/videos/Video [aaaaaaaaaaa].info.json').writeAsStringSync('{}');
      processes[0].out('lumtub-file|${picture.path}');
      processes[0].out('lumtub-file|${sound.path}');
      await processes[0].exit(0);
      final task = m.taskFor('aaaaaaaaaaa')!;
      await until(() => task.status == DownloadStatus.done);
      expect(task.status, DownloadStatus.done);
      expect(joined.single,
          [picture.path, sound.path, '${dir.path}/videos/Video [aaaaaaaaaaa]', 'auto']);
      expect(task.filePath, '${dir.path}/videos/Video [aaaaaaaaaaa].webm');
      expect(picture.existsSync() || sound.existsSync(), isFalse);
      expect(requests.single.subtitles.map((s) => s.language), ['en', 'zh-Hans']);
      expect(requests.single.title, 'Video aaaaaaaaaaa');
      // The cover went inside; its file is gone.
      expect(File(requests.single.cover!).existsSync(), isFalse);

      m.add(video('bbbbbbbbbbb'), DownloadQuality.best,
          selection: const DownloadSelection(
              codec: VideoCodec.vp9,
              height: 1080,
              videoId: '248',
              audioId: '251',
              container: DownloadContainer.mp4));
      await until(() => processes.length > 1);
      expect(started.last[started.last.indexOf('--format') + 1], '248,251');
      final p2 = File('${dir.path}/videos/Video [bbbbbbbbbbb].f248.webm')
        ..createSync(recursive: true);
      final a2 = File('${dir.path}/videos/Video [bbbbbbbbbbb].f251.webm')
        ..createSync(recursive: true);
      processes[1].out('lumtub-file|${p2.path}');
      processes[1].out('lumtub-file|${a2.path}');
      await processes[1].exit(0);
      await until(() => m.taskFor('bbbbbbbbbbb')!.status == DownloadStatus.done);
      expect(joined.last.last, 'mp4');

      final fails = manager(
          join: (r) async => (
                path: null,
                error: 'sound other than AAC, Opus or Dolby',
                cut: const <(Duration, Duration)>[]
              ));
      fails.add(video('ccccccccccc'), DownloadQuality.best);
      await until(() => processes.length > 2);
      final p = File('${dir.path}/videos/Video [ccccccccccc].f248.webm')
        ..createSync(recursive: true);
      final a = File('${dir.path}/videos/Video [ccccccccccc].f251.webm')
        ..createSync(recursive: true);
      processes[2].out('lumtub-file|${p.path}');
      processes[2].out('lumtub-file|${a.path}');
      await processes[2].exit(0);
      final failed = fails.taskFor('ccccccccccc')!;
      await until(() => failed.status == DownloadStatus.failed);
      expect(failed.error, 'sound other than AAC, Opus or Dolby');
    });

    test('subtitles picked in the dialog are written by the app and go inside the joined file',
        () async {
      final requests = <JoinRequest>[];
      final asked = <(String, String, DownloadSubtitles)>[];
      const picked = DownloadSubtitles(
          tracks: [SubtitlePick('en', SubtitleKind.uploaded)],
          top: SubtitlePick('zh-Hans', SubtitleKind.translated),
          bottom: SubtitlePick('en', SubtitleKind.uploaded),
          srt: true);
      final m = manager(
        join: (r) async {
          requests.add(r);
          final out = '${r.stem}.mkv';
          File(out).writeAsStringSync('joined');
          return (path: out, error: null, cut: const <(Duration, Duration)>[]);
        },
        saveSubtitles: (task, stem, picked, {bool styled = false}) async {
          asked.add((task.id, stem, picked));
          expect(styled, isTrue, reason: 'MKV takes styled subtitles');
          File('$stem.zh-Hans+en.srt.ass.part').writeAsStringSync('[Script Info]');
          return [
            (
              path: '$stem.zh-Hans+en.srt',
              language: 'zh-Hans',
              name: '中文 / English',
              lines: true,
              ass: '$stem.zh-Hans+en.srt.ass.part'
            ),
            (path: '$stem.en.srt', language: 'en', name: 'English', lines: false, ass: null),
          ];
        },
      );
      const selection = DownloadSelection(
          codec: VideoCodec.vp9,
          height: 1080,
          videoId: '248',
          audioId: '251',
          container: DownloadContainer.webm);
      final chosen = selection.withSubtitles(picked);
      expect(chosen.container, DownloadContainer.mkv, reason: 'WebM holds no subtitles');
      expect(
          DownloadSelection.fromJson(jsonDecode(jsonEncode(chosen.toJson())))!.subtitles!.toJson(),
          picked.toJson());
      expect(selection.withSubtitles(DownloadSubtitles.none).container, DownloadContainer.webm);
      final args = m.arguments(DownloadTask(
          item: video('ddddddddddd'),
          quality: DownloadQuality.best,
          directory: 'D',
          selection: chosen));
      expect(args, isNot(contains('--write-subs')));

      m.add(video('ddddddddddd'), DownloadQuality.best, selection: chosen);
      await until(() => processes.isNotEmpty);
      final p = File('${dir.path}/videos/Video [ddddddddddd].f248.webm')
        ..createSync(recursive: true);
      final a = File('${dir.path}/videos/Video [ddddddddddd].f251.webm')
        ..createSync(recursive: true);
      processes[0].out('lumtub-file|${p.path}');
      processes[0].out('lumtub-file|${a.path}');
      await processes[0].exit(0);
      await until(() => m.taskFor('ddddddddddd')!.status == DownloadStatus.done);
      final stem = '${dir.path}/videos/Video [ddddddddddd]';
      expect(asked.single.$2, stem);
      expect(asked.single.$3.bilingual, isTrue);
      expect(requests.single.container, 'mkv');
      expect(requests.single.toJson()['subtitles'], [
        {
          'path': '$stem.zh-Hans+en.srt',
          'language': 'zh-Hans',
          'name': '中文 / English',
          'lines': true,
          'ass': '$stem.zh-Hans+en.srt.ass.part'
        },
        {'path': '$stem.en.srt', 'language': 'en', 'name': 'English'},
      ]);
      expect(File('$stem.zh-Hans+en.srt.ass.part').existsSync(), isFalse,
          reason: 'the styled copy went inside the file');
    });

    test('cut sponsor segments leave the file, and the saved times move past them', () async {
      const sec = Duration(seconds: 1);
      final segments = [
        SkipSegment(sec * 10, sec * 20, 'sponsor'),
        SkipSegment(sec * 50, sec * 60, 'selfpromo')
      ];
      final requests = <JoinRequest>[];
      final m = manager(
          segments: segments,
          cutSponsors: true,
          join: (r) async {
            requests.add(r);
            final out = '${r.stem}.mp4';
            File(out).writeAsStringSync('joined');
            // The core cut 12 s to 18 s of the first (its keyframes) and nothing of the second.
            return (path: out, error: null, cut: [(sec * 12, sec * 18)]);
          });
      m.add(video('aaaaaaaaaaa'), DownloadQuality.best);
      await until(() => processes.isNotEmpty);
      final picture = File('${dir.path}/videos/Video [aaaaaaaaaaa].f137.mp4')
        ..createSync(recursive: true);
      final sound = File('${dir.path}/videos/Video [aaaaaaaaaaa].f140.m4a')
        ..createSync(recursive: true);
      File('${dir.path}/videos/Video [aaaaaaaaaaa].info.json').writeAsStringSync(jsonEncode({
        'id': 'aaaaaaaaaaa',
        'duration': 100,
        'chapters': [
          {'start_time': 0, 'end_time': 14, 'title': 'One'},
          {'start_time': 14, 'end_time': 17, 'title': 'Ad'},
          {'start_time': 17, 'end_time': 100, 'title': 'Two'},
        ],
      }));
      processes[0].out('lumtub-file|${picture.path}');
      processes[0].out('lumtub-file|${sound.path}');
      await processes[0].exit(0);
      final task = m.taskFor('aaaaaaaaaaa')!;
      await until(() => task.status == DownloadStatus.done);
      expect(requests.single.toJson()['cut'], [
        [10.0, 20.0],
        [50.0, 60.0]
      ]);
      final local = LocalVideo.read(File(task.filePath!));
      expect(local.info['duration'], 94);
      expect([
        for (final c in (local.info['chapters'] as List<Object?>).cast<Map<String, Object?>>())
          [c['title'], c['start_time'], c['end_time']]
      ], [
        ['One', 0, 12],
        ['Two', 12, 94]
      ]);
      expect([for (final s in local.segments) (s.start, s.end, s.category)],
          [(sec * 10, sec * 14, 'sponsor'), (sec * 44, sec * 54, 'selfpromo')]);
    });

    test('a live stream is recorded until stopped, then joined into its file', () async {
      final recorder = FakeRecorder();
      final requests = <JoinRequest>[];
      final m = manager(
          recorder: recorder,
          join: (r) async {
            requests.add(r);
            final out = '${r.stem}.mp4';
            File(out).writeAsStringSync('joined');
            return (path: out, error: null, cut: const <(Duration, Duration)>[]);
          });
      expect(m.canRecord, isTrue);
      // Recordings take no download place.
      m.add(video('aaaaaaaaaaa'), DownloadQuality.best);
      m.add(video('bbbbbbbbbbb'), DownloadQuality.best);
      m.add(video('lllllllllll').withLiveStatus('is_live'), DownloadQuality.best);
      final task = m.taskFor('lllllllllll')!;
      await until(() => recorder.stems.isNotEmpty && task.downloaded > 0);
      expect(processes, hasLength(2));
      expect(task.status, DownloadStatus.downloading);
      final stem = recorder.stems.single;
      expect(
          stem,
          startsWith(
              '${dir.path}/videos${Platform.pathSeparator}Video lllllllllll [lllllllllll] '));
      m.pause('lllllllllll');
      await until(() => task.status == DownloadStatus.done);
      expect(recorder.stopped, [1]);
      expect(requests.single.video, '$stem.live-video.part');
      expect(requests.single.audio, '$stem.live-audio.part');
      expect(task.filePath, '$stem.mp4');
      expect(task.item.isLive, isFalse);
      expect(File('$stem.live-video.part').existsSync(), isFalse);
      expect(LocalVideo.read(File('$stem.mp4')).info['was_live'], isTrue);
    });

    test('shutdown stops a recording and keeps its files unjoined', () async {
      final recorder = FakeRecorder();
      var joined = false;
      final m = manager(
          recorder: recorder,
          join: (r) async {
            joined = true;
            return (path: null, error: 'unexpected', cut: const <(Duration, Duration)>[]);
          });
      m.add(video('lllllllllll').withLiveStatus('is_live'), DownloadQuality.best);
      final task = m.taskFor('lllllllllll')!;
      await until(() => task.downloaded > 0);
      final stem = recorder.stems.single;
      await m.shutdown();
      expect(recorder.stopped, [1]);
      expect(joined, isFalse);
      expect(task.status, DownloadStatus.downloading);
      for (final f in DownloadManager.recordFiles(stem)) {
        expect(File(f).existsSync(), isTrue);
      }
      m.dispose();
      await Future<void>.delayed(const Duration(milliseconds: 1200));
      expect(recorder.stopped, [1]);
    });

    test('disposing stops a recording once and the polling writes nothing afterwards', () async {
      final recorder = FakeRecorder();
      final m = manager(
          recorder: recorder,
          join: (r) async =>
              (path: null, error: 'unexpected', cut: const <(Duration, Duration)>[]));
      m.add(video('lllllllllll').withLiveStatus('is_live'), DownloadQuality.best);
      final task = m.taskFor('lllllllllll')!;
      await until(() => task.downloaded > 0);
      m.dispose();
      await Future<void>.delayed(const Duration(milliseconds: 1300));
      expect(recorder.stopped, [1]);
    });

    test('a recording left by a closed Lumtub is joined, not recorded again', () async {
      final recorder = FakeRecorder();
      final stem = '${dir.path}/videos/Old [lllllllllll] 2026-11-10 08-00';
      for (final f in DownloadManager.recordFiles(stem)) {
        File(f)
          ..createSync(recursive: true)
          ..writeAsStringSync('data');
      }
      File('${dir.path}/downloads.json').writeAsStringSync(jsonEncode({
        'tasks': [
          DownloadTask(
                  item: video('lllllllllll').withLiveStatus('is_live'),
                  quality: DownloadQuality.best,
                  directory: '${dir.path}/videos',
                  status: DownloadStatus.downloading,
                  filePath: stem)
              .toJson(),
        ],
      }));
      final m = manager(
          recorder: recorder,
          join: (r) async {
            File('${r.stem}.mp4').writeAsStringSync('joined');
            return (path: '${r.stem}.mp4', error: null, cut: const <(Duration, Duration)>[]);
          });
      await m.load();
      final task = m.taskFor('lllllllllll')!;
      await until(() => task.status == DownloadStatus.done);
      expect(recorder.stems, isEmpty);
      expect(task.filePath, '$stem.mp4');
    });

    test('times move past cut stretches', () {
      const sec = Duration(seconds: 1);
      final cut = [(sec * 2, sec * 6), (sec * 10, sec * 12)];
      expect([
        for (final t in [0, 2, 4, 6, 8, 11, 20])
          DownloadManager.shiftPastCuts(sec * t, cut).inSeconds
      ], [
        0,
        2,
        2,
        2,
        4,
        6,
        14
      ]);
    });

    test('progress ticks reach only the progress listenable, at most twice a second', () async {
      final m = manager();
      m.add(video('aaaaaaaaaaa'), DownloadQuality.best);
      await until(() => processes.isNotEmpty);
      var managerNotified = 0;
      var ticks = 0;
      m.addListener(() => managerNotified++);
      m.progress.addListener(() => ticks++);
      for (var i = 0; i < 20; i++) {
        processes[0].out('lumtub|downloading|${i * 10}|1000|NA|250.0|2');
        await Future<void>.delayed(const Duration(milliseconds: 10));
      }
      await settle();
      expect(managerNotified, 0);
      expect(ticks, inInclusiveRange(1, 2));
      expect(m.tasks.single.downloaded, 190);
    });

    test('saves are coalesced and flush writes a pending one', () async {
      final m = manager();
      final list = File('${dir.path}/downloads.json');
      m.add(video('aaaaaaaaaaa'), DownloadQuality.best);
      m.add(video('bbbbbbbbbbb'), DownloadQuality.best);
      await settle();
      expect(list.existsSync(), isFalse);
      await m.flush();
      expect((jsonDecode(list.readAsStringSync()) as Map<String, Object?>)['tasks'], hasLength(2));
    });

    test('keeps the list and the folder across restarts, and resumes interrupted downloads',
        () async {
      final m = manager();
      await m.setDirectory('${dir.path}/chosen');
      m.add(video('aaaaaaaaaaa'), DownloadQuality.audio);
      m.add(video('bbbbbbbbbbb'), DownloadQuality.best);
      await until(() => processes.length >= 2);
      await settle();
      final file = File('${dir.path}/chosen/a [aaaaaaaaaaa].m4a')..createSync(recursive: true);
      // The two downloads may start in either order.
      final a = processes[started.indexWhere((args) => args.last.endsWith('aaaaaaaaaaa'))];
      a.out('lumtub-file|${file.path}');
      await a.exit(0);
      // Done only once the offline info is saved, which takes real file work.
      await until(() => m.taskFor('aaaaaaaaaaa')!.status == DownloadStatus.done);
      await settle();
      expect(processes, hasLength(2));
      processes.clear();
      await m.flush();

      final restarted = manager();
      await restarted.load();
      await settle();
      expect(restarted.directory, '${dir.path}/chosen');
      expect(restarted.tasks.map((t) => t.id), ['bbbbbbbbbbb', 'aaaaaaaaaaa']);
      expect(restarted.taskFor('aaaaaaaaaaa')!.status, DownloadStatus.done);
      expect(restarted.taskFor('aaaaaaaaaaa')!.quality, DownloadQuality.audio);
      expect(restarted.taskFor('aaaaaaaaaaa')!.filePath, file.path);
      // The one that was running when the app closed starts again.
      expect(restarted.taskFor('bbbbbbbbbbb')!.status, DownloadStatus.downloading);
      expect(processes, hasLength(1));
      expect(await restarted.localVideo('aaaaaaaaaaa'), isNotNull);
    });

    test('remove can delete the files', () async {
      final m = manager();
      m.add(video('aaaaaaaaaaa'), DownloadQuality.best);
      await settle();
      final file = File('${dir.path}/videos/a [aaaaaaaaaaa].mp4')..createSync(recursive: true);
      final other = File('${dir.path}/videos/b [bbbbbbbbbbb].mp4')..createSync();
      processes[0].out('lumtub-file|${file.path}');
      await processes[0].exit(0);
      await settle();
      await m.remove('aaaaaaaaaaa', deleteFiles: true);
      // A download still finishing deletes its files once it has finished.
      await until(() => !file.existsSync());
      expect(file.existsSync(), isFalse);
      expect(other.existsSync(), isTrue);
      expect(m.tasks, isEmpty);
    });

    test('the process environment forces UTF-8 output', () async {
      final m = manager();
      m.add(video('aaaaaaaaaaa'), DownloadQuality.best);
      await settle();
      expect(lastEnvironment['PYTHONUTF8'], '1');
    });
  });

  test('a fixed folder takes over saved tasks, finished files following it', () {
    const old = '/var/mobile/Containers/Data/Application/A/Documents/Videos/Lumtub';
    const now = '/var/mobile/Containers/Data/Application/B/Documents/Videos/Lumtub';
    final done = DownloadManager.movedTo(
        {'directory': old, 'file': '$old/a [aaaaaaaaaaa].mp4', 'status': 'done'}, now)!;
    expect(done['directory'], now);
    expect(done['file'], '$now/a [aaaaaaaaaaa].mp4');
    expect(done['status'], 'done');
    final failed = DownloadManager.movedTo(
        {'directory': '/var/mobile/Containers/Data/Application/A/Videos/Lumtub'}, now)!;
    expect(failed['directory'], now);
    expect(failed.containsKey('file'), isFalse);
    final elsewhere = DownloadManager.movedTo({'directory': old, 'file': '/tmp/x.mp4'}, now)!;
    expect(elsewhere['file'], '/tmp/x.mp4');
  });

  test('the default folder is Videos/Lumtub, else a fallback', () {
    final env = Platform.isWindows ? {'USERPROFILE': 'C:/Users/me'} : {'HOME': '/nonexistent/me'};
    expect(DownloadManager.defaultDirectoryFor(env, 'F'),
        endsWith('${Platform.isMacOS ? 'Movies' : 'Videos'}${Platform.pathSeparator}Lumtub'));
    expect(DownloadManager.defaultDirectoryFor({}, 'F'), 'F');
  });

  test('a download of the sound only is told apart from one with a picture', () {
    LocalVideo local(String name, Map<String, dynamic> info) =>
        LocalVideo(File(name), info, const [], const []);
    expect(local('a.m4a', {'vcodec': 'none'}).soundOnly, isTrue);
    expect(local('a.webm', {'vcodec': 'none'}).soundOnly, isTrue);
    expect(local('a.webm', {'vcodec': 'vp09.00.40.08'}).soundOnly, isFalse);
    expect(local('a.mp4', {'vcodec': 'avc1.640028'}).soundOnly, isFalse);
    // A sidecar without the codec: the file's kind tells.
    expect(local('a.M4A', {}).soundOnly, isTrue);
    expect(local('a.opus', {}).soundOnly, isTrue);
    expect(local('a.mkv', {}).soundOnly, isFalse);
    expect(local('a.mp4', {'was_live': true}).soundOnly, isFalse);
  });

  test('saved subtitles in one language each become options; a bilingual file does not', () async {
    final dir = await Directory.systemTemp.createTemp('lumtub_local_subs');
    addTearDown(() => dir.delete(recursive: true));
    final media = File('${dir.path}/Talk [abc].mp4')..writeAsStringSync('x');
    for (final name in [
      'Talk [abc].en.srt',
      'Talk [abc].zh-Hans.srt',
      'Talk [abc].en-2.srt',
      'Talk [abc].en+zh-Hans.srt',
      'Talk [abc].en.ass',
      'Other [xyz].fr.srt'
    ]) {
      File('${dir.path}/$name').writeAsStringSync('1\n00:00:01,000 --> 00:00:02,000\nhi\n');
    }
    final options = LocalVideo.read(media).subtitleOptions;
    expect(options.map((o) => o.language).toList()..sort(), ['en', 'en', 'zh-Hans']);
    expect(
        options.every((o) => o.kind == SubtitleKind.uploaded && o.url.startsWith('file:')), isTrue);
  });

  test('the styled ASS kept beside a download takes the subtitle file name', () {
    expect(
        DownloadManager.sideAssFor('/d/Talk [abc].en+zh-Hans.srt'), '/d/Talk [abc].en+zh-Hans.ass');
    expect(DownloadManager.sideAssFor('/d/Talk [abc].ja.vtt'), '/d/Talk [abc].ja.ass');
  });
}

T _track<T>(List<T> list, T item) => (list..add(item)).last;

class _Cookies implements MembersCookies {
  @override
  bool signedIn = true;
  final written = <String>[];
  final wiped = <String>[];

  @override
  Future<bool> writeCookies(String path) async {
    written.add(path);
    await File(path).writeAsString('SAPISID=x\n');
    return true;
  }

  @override
  void wipeCookies(String path) {
    wiped.add(path);
    final file = File(path);
    if (file.existsSync()) file.deleteSync();
  }
}
