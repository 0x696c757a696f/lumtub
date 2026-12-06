import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/stream_config.dart';

void main() {
  late Directory data;
  setUp(() async => data = await Directory.systemTemp.createTemp('lumtub_streams'));
  tearDown(() => data.delete(recursive: true));

  test('keeps the values built in while nothing is published', () async {
    final asked = <String>[];
    final config = StreamConfig(
        client: MockClient((request) async {
          asked.add(request.url.path.split('/').last);
          return http.Response('Not Found', 404);
        }),
        data: data);
    config.load();
    expect(await config.check(), isFalse);
    expect(StreamConfig.ytDlpClients, 'visionos');
    expect(StreamConfig.ytDlpPhone, isNull, reason: 'no limit on yt-dlp without a file');
    expect(asked, unorderedEquals(['streams.json', 'streams.json.sig']));
  });

  test('refuses a file whose signature does not hold, and asks again only after an hour', () async {
    if (NativeCore.instance?.hasStreamConfig != true) return;
    var asks = 0;
    final config = StreamConfig(
        client: MockClient((request) async {
          asks++;
          return request.url.path.endsWith('.sig')
              ? http.Response.bytes(List.filled(64, 1), 200)
              : http.Response(
                  '{"version":99999999999,"quick":{"id":5,"context":{"clientName":"X",'
                  '"clientVersion":"1","userAgent":"U"}},"ytDlpClients":"web"}',
                  200);
        }),
        data: data);
    expect(await config.refresh(), isFalse);
    expect(StreamConfig.ytDlpClients, 'visionos');
    expect(await config.refresh(), isFalse);
    expect(asks, 2, reason: 'the second failure within the hour asks nothing');
    expect(data.listSync(recursive: true).whereType<File>(), isEmpty,
        reason: 'nothing unverified is kept');
  });
}
