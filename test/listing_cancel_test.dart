import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/video_repository.dart';

String _video(String id) => jsonEncode({
      '_type': 'url',
      'ie_key': 'Youtube',
      'id': id,
      'title': id,
      'url': 'https://www.youtube.com/watch?v=$id'
    });

void main() {
  test('a source failing after the listing went idle is no unhandled error', () async {
    final failed = Completer<void>();
    Stream<String> broken() async* {
      await Future<void>.delayed(const Duration(milliseconds: 50));
      failed.complete();
      throw StateError('ERROR: [youtube:tab] @gone/videos: HTTP Error 404: Not Found');
    }

    Stream<String> working() async* {
      for (var i = 0; i < 3; i++) {
        yield _video('abcdefghij$i');
      }
      await Future<void>.delayed(const Duration(seconds: 1));
    }

    final listing = Listing(() => VideoRepository.interleave([working, broken]));
    final taken = await listing.next(1).toList();
    expect(taken, hasLength(1));
    // Idle: the sources are closed while one still waits for its answer.
    listing.interrupt();
    await failed.future;
    await Future<void>.delayed(const Duration(milliseconds: 50));
  });
}
