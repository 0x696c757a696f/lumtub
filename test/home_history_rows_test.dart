import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/app_preferences.dart';
import 'package:lumtub/library_store.dart';
import 'package:lumtub/models.dart';

VideoItem _video(int i) => VideoItem(
    id: 'video$i'.padRight(11, '0'),
    title: 'video $i',
    channel: 'channel',
    channelId: 'UC0',
    url: 'u');

void main() {
  test('继续观看 and 最近观看 are hidden on Home until chosen, also when saved shown before', () {
    const defaults = AppPreferences();
    expect(defaults.homeShowContinue, isFalse);
    expect(defaults.homeShowRecent, isFalse);
    final before = AppPreferences.fromJson({'homeShowContinue': true, 'homeShowRecent': true});
    expect(before.homeShowContinue, isFalse);
    expect(before.homeShowRecent, isFalse);
    final chosen = defaults.copyWith(homeShowContinue: true, homeShowRecent: true);
    final again = AppPreferences.fromJson(chosen.toJson());
    expect(again.homeShowContinue, isTrue);
    expect(again.homeShowRecent, isTrue);
  });

  test('a video taken off 继续观看 forgets where it stopped', () {
    final store = LibraryStore(File('${Directory.systemTemp.path}/unused-library.json'));
    store.setProgress('a', const Duration(minutes: 3), const Duration(minutes: 10));
    expect(store.progressOf('a')?.resumable, isTrue);
    store.forgetProgress('a');
    expect(store.progressOf('a'), isNull);
    store.forgetProgress('missing');
  });

  test('a video taken off Up next leaves only that video out', () {
    final videos = [for (var i = 0; i < 4; i++) _video(i)];
    final controller = AppController()
      ..playing = videos[1]
      ..queue = videos;
    expect(controller.upNext.map((v) => v.id), [videos[2].id, videos[3].id]);
    controller.removeFromUpNext(videos[2].id);
    expect(controller.upNext.map((v) => v.id), [videos[3].id]);
    expect(controller.queue.map((v) => v.id), [videos[0].id, videos[1].id, videos[3].id]);
    controller.removeFromUpNext(videos[1].id);
    expect(controller.playing, videos[1], reason: 'the video playing stays');
    expect(controller.queue.length, 3);
  });
}
