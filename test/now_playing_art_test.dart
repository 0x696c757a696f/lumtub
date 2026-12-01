import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:lumtub/now_playing_art.dart';

void main() {
  late Directory cache;
  setUp(() => cache = Directory.systemTemp.createTempSync('art'));
  tearDown(() => cache.deleteSync(recursive: true));

  test('the picture is fetched by the app once, into a file, and others go', () async {
    var asked = 0;
    final client = MockClient((request) async {
      asked++;
      return http.Response.bytes([1, 2, 3], 200);
    });
    final a = await NowPlayingArt.fetch(client, cache, 'abc', 'https://i.ytimg.com/vi/abc/hq.jpg');
    expect(a!.readAsBytesSync(), [1, 2, 3]);
    expect(await NowPlayingArt.fetch(client, cache, 'abc', 'https://i.ytimg.com/vi/abc/hq.jpg'),
        isNotNull);
    expect(asked, 1);
    final b = await NowPlayingArt.fetch(client, cache, 'x/../y', 'https://i.ytimg.com/vi/y/hq.jpg');
    expect(b!.parent.path, a.parent.path);
    expect(a.existsSync(), isFalse);
  });

  test('only https, and nothing for a failed answer', () async {
    final client = MockClient((request) async => http.Response('', 404));
    expect(await NowPlayingArt.fetch(client, cache, 'a', 'http://i.ytimg.com/a.jpg'), isNull);
    expect(await NowPlayingArt.fetch(client, cache, 'a', 'file:///etc/passwd'), isNull);
    expect(await NowPlayingArt.fetch(client, cache, 'a', 'https://i.ytimg.com/a.jpg'), isNull);
  });
}
