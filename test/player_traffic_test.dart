import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/youtube_cooldowns.dart';
import 'package:lumtub/youtube_player_probe.dart';

const _page = '<script>ytcfg.set({"VISITOR_DATA":"CgtTaGFyZWQxMjM"})</script>';
const _refusal =
    '{"responseContext":{"visitorData":"CgtGcmVzaDQ1Ng%3D%3D"},"playabilityStatus":{"status":"LOGIN_REQUIRED","reason":"Sign in to confirm you’re not a bot"}}';
const _playable = '{"playabilityStatus":{"status":"OK"},"videoDetails":{"videoId":"aaaaaaaaaaa"}}';

/// As the Rust core counts them (crates/lumtub-discover/src/list_lookups.rs).
const _refusalsBeforeRest = 5;

Map<String, String> _headers() => {'Content-Type': 'application/json'};
Map<String, Object?> _body() => {
      'context': {
        'client': {'clientName': 'VISIONOS', 'clientVersion': '1.02'},
      },
      'videoId': 'aaaaaaaaaaa',
    };

void main() {
  final core = NativeCore.instance == null ? 'needs LUMTUB_CORE_DLL' : null;
  setUp(() {
    YoutubePlayerProbe.forgetVisitor();
    YoutubePlayerProbe.resetTraffic();
  });

  test(
      'a start refused as the shared visitor asks again at once as the one the refusal names, and keeps it',
      () async {
    final visitors = <String?>[];
    final client = MockClient((request) async {
      if (request.method == 'GET') return http.Response(_page, 200);
      final visitor = request.headers['X-Goog-Visitor-Id'];
      visitors.add(visitor);
      return http.Response.bytes(
          utf8.encode(visitor == 'CgtTaGFyZWQxMjM' ? _refusal : _playable), 200);
    });
    final first = await YoutubePlayerProbe.post(client, _headers(), _body(), playing: true);
    expect(utf8.decode(first.bodyBytes), _playable);
    expect(visitors, ['CgtTaGFyZWQxMjM', 'CgtGcmVzaDQ1Ng%3D%3D']);
    visitors.clear();
    await YoutubePlayerProbe.post(client, _headers(), _body(), playing: true);
    expect(visitors, ['CgtGcmVzaDQ1Ng%3D%3D'], reason: 'playback keeps its own visitor');
    visitors.clear();
    YoutubePlayerProbe.resetTraffic();
    await YoutubePlayerProbe.post(client, _headers(), _body());
    expect(visitors, ['CgtTaGFyZWQxMjM'], reason: 'lookups for lists stay the shared visitor');
  });

  test('lookups for lists wait while a video starts', () async {
    final order = <String>[];
    final client = MockClient((request) async {
      if (request.method == 'GET') return http.Response(_page, 200);
      final playing = request.headers['X-Test'] == 'play';
      order.add(playing ? 'play' : 'list');
      if (playing) await Future<void>.delayed(const Duration(milliseconds: 300));
      return http.Response(_playable, 200);
    });
    final play =
        YoutubePlayerProbe.post(client, {..._headers(), 'X-Test': 'play'}, _body(), playing: true);
    await Future<void>.delayed(const Duration(milliseconds: 20));
    final watch = Stopwatch()..start();
    await YoutubePlayerProbe.post(client, _headers(), _body());
    await play;
    expect(order, ['play', 'list']);
    expect(watch.elapsed, greaterThanOrEqualTo(const Duration(seconds: 3)));
  }, skip: core);

  test('a lookup of another endpoint does not hold lookups for lists back', () async {
    final client = MockClient((request) async {
      if (request.method == 'GET') return http.Response(_page, 200);
      return http.Response(_playable, 200);
    });
    await YoutubePlayerProbe.post(client, _headers(), _body(), endpoint: 'next');
    final list = YoutubePlayerProbe.post(client, _headers(), _body());
    expect(await list.timeout(const Duration(seconds: 2)), isA<http.Response>());
  });

  test('lookups for lists rest after YouTube took several in a row for a bot\'s', () async {
    var posts = 0;
    final client = MockClient((request) async {
      if (request.method == 'GET') return http.Response(_page, 200);
      posts++;
      return http.Response.bytes(utf8.encode(_refusal), 200);
    });
    for (var i = 0; i < _refusalsBeforeRest; i++) {
      await YoutubePlayerProbe.post(client, _headers(), _body());
    }
    expect(posts, _refusalsBeforeRest);
    final resting = await YoutubePlayerProbe.post(client, _headers(), _body());
    expect(resting.statusCode, 429);
    expect(posts, _refusalsBeforeRest, reason: 'nothing more is asked while resting');
    await YoutubePlayerProbe.post(client, _headers(), _body(), playing: true);
    expect(posts, greaterThan(_refusalsBeforeRest), reason: 'a start still asks');
  }, skip: core);

  test('the rest of lookups for lists goes on after a restart', () async {
    final dir = await Directory.systemTemp.createTemp('lumtub_rest');
    addTearDown(() => dir.delete(recursive: true));
    final saved = File('${dir.path}/youtube-cooldowns.json');
    YoutubePlayerProbe.cooldowns = await YoutubeCooldowns.open(saved);
    var posts = 0;
    final client = MockClient((request) async {
      if (request.method == 'GET') return http.Response(_page, 200);
      posts++;
      return http.Response.bytes(utf8.encode(_refusal), 200);
    });
    for (var i = 0; i < _refusalsBeforeRest; i++) {
      await YoutubePlayerProbe.post(client, _headers(), _body());
    }
    await YoutubePlayerProbe.cooldowns!.saved;
    // A new process: nothing in memory, the file read again.
    YoutubePlayerProbe.resetTraffic();
    YoutubePlayerProbe.cooldowns = await YoutubeCooldowns.open(saved);
    final asked = posts;
    final resting = await YoutubePlayerProbe.post(client, _headers(), _body());
    expect(resting.statusCode, 429);
    expect(posts, asked, reason: 'the restart does not ask again while resting');
  }, skip: core);

  test('a video refused is asked about once, not whole or again', () async {
    var posts = 0;
    final client = MockClient((request) async {
      if (request.method == 'GET') return http.Response(_page, 200);
      posts++;
      return http.Response.bytes(utf8.encode(_refusal), 200);
    });
    await expectLater(
        YoutubePlayerProbe(client)
            .fetch('aaaaaaaaaaa', 'videoDetails.title', expect: 'videoDetails'),
        throwsA(isA<YoutubeRefused>()));
    expect(posts, 1);
  });
}
