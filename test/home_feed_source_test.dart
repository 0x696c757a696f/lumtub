import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/home_feed.dart';
import 'package:lumtub/feed_quality.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/recommendations.dart';

VideoItem _video(String prefix, int i) => VideoItem(
    id: '$prefix${i.toString().padLeft(2, '0')}'.padRight(11, '0'),
    title: '$prefix video $i',
    channel: '$prefix channel $i',
    channelId: 'UC$prefix$i',
    url: 'u');

void main() {
  var youtubeCalls = 0;
  var ownCalls = 0;

  HomeFeedSources sources(FeedSource source, {bool signedIn = true}) => HomeFeedSources(
        history: const [],
        related: (_) async {
          ownCalls++;
          return const [];
        },
        channelUploads: (_) async {
          ownCalls++;
          return const [];
        },
        search: (_) async {
          ownCalls++;
          return [for (var i = 0; i < 5; i++) _video('own', i)];
        },
        youtubeHome: signedIn
            ? () async {
                youtubeCalls++;
                return [for (var i = 0; i < 30; i++) _video('yt', i)];
              }
            : null,
        source: source,
      );

  setUp(() {
    youtubeCalls = 0;
    ownCalls = 0;
  });

  test("YouTube only shows YouTube's picks in YouTube's order and asks nothing else", () async {
    final feed = HomeFeed(NotInterested(null));
    addTearDown(feed.dispose);
    await feed.refresh(sources(FeedSource.youtube));
    expect(youtubeCalls, 1);
    expect(ownCalls, 0);
    expect(feed.items.map((item) => item.id),
        [for (var i = 0; i < HomeFeed.pageSize; i++) _video('yt', i).id]);
    await feed.loadMore();
    expect(feed.items.length, 30);
    expect(ownCalls, 0, reason: 'no suggestions are gathered for the next pages');
  });

  test('a page the filters hide entirely is followed by the next one', () async {
    final feed = HomeFeed(NotInterested(null));
    addTearDown(feed.dispose);
    final hidden = {for (var i = 0; i < 2 * HomeFeed.pageSize; i++) _video('yt', i).id};
    await feed.refresh(
        HomeFeedSources(
            history: const [],
            related: (_) async => const [],
            channelUploads: (_) async => const [],
            search: (_) async => const [],
            youtubeHome: () async =>
                [for (var i = 0; i < 3 * HomeFeed.pageSize; i++) _video('yt', i)],
            source: FeedSource.youtube),
        filter: (items) => items.where((item) => !hidden.contains(item.id)).toList());
    expect(feed.items, isNotEmpty);
    expect(feed.items.first.id, _video('yt', 2 * HomeFeed.pageSize).id);
  });

  test('a refresh that finds nothing keeps the videos shown', () async {
    final feed = HomeFeed(NotInterested(null));
    addTearDown(feed.dispose);
    await feed.refresh(sources(FeedSource.youtube));
    final shown = feed.items.map((item) => item.id).toList();
    expect(shown, isNotEmpty);
    await feed.refresh(HomeFeedSources(
        history: const [],
        related: (_) async => const [],
        channelUploads: (_) async => const [],
        search: (_) async => const [],
        youtubeHome: () async => const [],
        source: FeedSource.youtube));
    expect(feed.items.map((item) => item.id), shown);
    expect(feed.error, isNull);
  });

  test('YouTube only leaves out the videos marked not interested', () async {
    final notInterested = NotInterested(null)..videos.add(_video('yt', 0).id);
    final feed = HomeFeed(notInterested);
    addTearDown(feed.dispose);
    await feed.refresh(sources(FeedSource.youtube));
    expect(feed.items.first.id, _video('yt', 1).id);
  });

  test("Lumtub only never asks for YouTube's home feed", () async {
    final feed = HomeFeed(NotInterested(null));
    addTearDown(feed.dispose);
    await feed.refresh(sources(FeedSource.local));
    expect(youtubeCalls, 0);
    expect(ownCalls, greaterThan(0));
    expect(feed.items.every((item) => item.id.startsWith('own')), isTrue);
  });

  test('YouTube only when signed out falls back to Lumtub picks', () async {
    final feed = HomeFeed(NotInterested(null));
    addTearDown(feed.dispose);
    await feed.refresh(sources(FeedSource.youtube, signedIn: false));
    expect(ownCalls, greaterThan(0));
    expect(feed.items, isNotEmpty);
  });

  test('the mix asks both', () async {
    final feed = HomeFeed(NotInterested(null));
    addTearDown(feed.dispose);
    await feed.refresh(sources(FeedSource.mixed));
    expect(youtubeCalls, 1);
    expect(ownCalls, greaterThan(0));
  });

  test('the source is read back from saved settings, the mix by default', () {
    expect(FeedSource.parse('youtube', FeedSource.mixed), FeedSource.youtube);
    expect(FeedSource.parse(null, FeedSource.mixed), FeedSource.mixed);
    expect(FeedSource.parse(3, FeedSource.mixed), FeedSource.mixed);
  });
}
