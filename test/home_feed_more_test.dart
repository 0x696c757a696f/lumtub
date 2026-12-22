import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/home_feed.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/recommendations.dart';
import 'package:lumtub/ui/video_card.dart' show wholeRows;

VideoItem _video(String id) => VideoItem(
    id: id.padRight(11, '_'),
    title: 'video $id',
    channel: 'channel $id',
    channelId: 'UC$id',
    url: 'u');

void main() {
  test('the feed goes on from the watch history once the videos shown bring nothing new', () async {
    final feed = HomeFeed(NotInterested(null));
    addTearDown(feed.dispose);
    final history = [for (var i = 0; i < 40; i++) _video('h$i')];
    final asked = <String>[];
    final watched = {for (final item in history) item.id};
    await feed.refresh(HomeFeedSources(
      history: history,
      // Only the history's own videos have suggestions of their own.
      related: (id) async {
        asked.add(id);
        if (!watched.contains(id)) return const [];
        return [for (var i = 0; i < 12; i++) _video('${id.split('_').first}r$i')];
      },
      channelUploads: (_) async => const [],
      search: (_) async => const [],
    ));
    final first = feed.items.length;
    expect(first, greaterThan(0));
    for (var i = 0; i < 6; i++) {
      await feed.loadMore();
    }
    expect(feed.items.length, greaterThan(first + 3 * HomeFeed.pageSize),
        reason: 'suggestions of older watched videos fill the next pages');
    expect(feed.items.map((item) => item.id).toSet().length, feed.items.length);
  });

  test('a call that found nothing waits before asking again, and the last row then shows',
      () async {
    final feed = HomeFeed(NotInterested(null));
    addTearDown(feed.dispose);
    var asked = 0;
    await feed.refresh(HomeFeedSources(
      history: [for (var i = 0; i < 40; i++) _video('h$i')],
      related: (_) async {
        asked++;
        throw StateError('bot check');
      },
      channelUploads: (_) async => const [],
      search: (_) async => [for (var i = 0; i < 30; i++) _video('s$i')],
    ));
    await Future<void>.delayed(Duration.zero);
    while (feed.canGrow && !feed.loading) {
      final before = asked;
      await feed.loadMore();
      if (asked == before) break;
    }
    final after = asked;
    await feed.loadMore();
    await feed.loadMore();
    expect(asked, after, reason: 'no requests on every frame at the end');
    expect(feed.canGrow, isFalse);
  });

  test('a feed left a moment ago is not old when the app starts again', () async {
    final dir = await Directory.systemTemp.createTemp('feed');
    addTearDown(() => dir.delete(recursive: true));
    final file = File('${dir.path}/home_feed.json');
    final before = HomeFeed(NotInterested(null), cacheFile: file)
      ..items = [for (var i = 0; i < 30; i++) _video('k$i')];
    await before.keepShown();
    before.dispose();
    final after = HomeFeed(NotInterested(null), cacheFile: file);
    addTearDown(after.dispose);
    await after.restore();
    expect(after.items, hasLength(30));
    expect(after.stale, isFalse);
    expect(after.gathered, isFalse);
    expect(after.canGrow, isTrue, reason: 'reaching its end gathers more');
  });

  test('whole rows leave out a half row', () {
    final items = List.generate(10, (i) => i);
    expect(wholeRows(items, 4), [0, 1, 2, 3, 4, 5, 6, 7]);
    expect(wholeRows(items, 5), items);
    expect(wholeRows(items.take(3).toList(), 4), [0, 1, 2]);
    expect(wholeRows(items, 1), items);
  });

  test('换一批 tells when few videos are left to pick from', () async {
    final feed = HomeFeed(NotInterested(null));
    addTearDown(feed.dispose);
    await feed.refresh(HomeFeedSources(
      history: const [],
      related: (_) async => const [],
      channelUploads: (_) async => const [],
      search: (_) async => [for (var i = 0; i < 12; i++) _video('few$i')],
    ));
    expect(feed.items, isNotEmpty);
    expect(feed.runningLow, isTrue);
  });
}
