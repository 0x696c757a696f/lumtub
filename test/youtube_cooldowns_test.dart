import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/video_repository.dart';
import 'package:lumtub/youtube_cooldowns.dart';

void main() {
  late Directory dir;
  late File file;
  setUp(() async {
    dir = await Directory.systemTemp.createTemp('lumtub_cooldowns');
    file = File('${dir.path}/youtube-cooldowns.json');
  });
  tearDown(() => dir.delete(recursive: true));

  Future<void> written() async {
    for (var i = 0; i < 100 && !file.existsSync(); i++) {
      await Future<void>.delayed(const Duration(milliseconds: 10));
    }
    // The write after the first may still be on its way.
    await Future<void>.delayed(const Duration(milliseconds: 50));
  }

  test('a pause is read back after a restart, and an ended one is not', () async {
    final now = DateTime.now();
    final first = await YoutubeCooldowns.open(file);
    first
      ..set('prefetch', now.add(const Duration(minutes: 10)))
      ..set('listLookups', now.add(const Duration(minutes: 5)))
      ..set('listLookups', null);
    await written();
    final again = await YoutubeCooldowns.open(file);
    expect(again.until('prefetch'), isNotNull);
    expect(again.until('listLookups'), isNull);
    // Ended by the time it is asked.
    expect(again.until('prefetch', now: now.add(const Duration(minutes: 11))), isNull);
    expect(again.until('prefetch'), isNull, reason: 'an ended pause is forgotten');
  });

  test('pauses too far ahead, ended, broken or of the wrong type are dropped', () async {
    final now = DateTime.utc(2026, 12, 19, 2);
    await file.writeAsString('{"far": "2026-12-19T05:00:00.000Z", '
        '"ended": "2026-12-19T01:59:00.000Z", "number": 5, "bad": "tomorrow", '
        '"kept": "2026-12-19T02:10:00.000Z"}');
    final read = await YoutubeCooldowns.open(file, now: now);
    expect(read.until('far', now: now), isNull, reason: 'past the longest pause: a clock change');
    expect(read.until('ended', now: now), isNull);
    expect(read.until('number', now: now), isNull);
    expect(read.until('bad', now: now), isNull);
    expect(read.until('kept', now: now), DateTime.utc(2026, 12, 19, 2, 10));

    await file.writeAsString('{not json');
    expect((await YoutubeCooldowns.open(file)).until('kept'), isNull);
    await file.writeAsString('[1, 2]');
    expect((await YoutubeCooldowns.open(file)).until('kept'), isNull);
  });

  test('the log never holds the words of a search address', () {
    expect(
        VideoRepository.withoutSearchWords('yt-dlp listed nothing for '
            'https://www.youtube.com/results?search_query=%E5%86%9B%E5%A7%94+x&sp=CAMSBAgDEAE%253D'),
        'yt-dlp listed nothing for https://www.youtube.com/results?search_query=…&sp=CAMSBAgDEAE%253D');
    expect(
        VideoRepository.withoutSearchWords('ERROR: [youtube:search_url] '
            'https://www.youtube.com/results?search_query=a+b: Unable to download'),
        'ERROR: [youtube:search_url] https://www.youtube.com/results?search_query=…: Unable to download');
  });
}
