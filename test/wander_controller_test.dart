import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/wander/wander_controller.dart';
import 'package:lumtub/wander/wander_models.dart';

String _collection(String title, List<String> ids, {bool live = false}) => jsonEncode({
      'schema_version': 1,
      'title': title,
      'author': 'Lumtub',
      'entries': [
        for (final id in ids)
          {
            'video_id': id,
            'title': 'Title $id',
            'languages': ['en'],
            'topics': ['nature'],
            if (live) 'live': true,
            'published_at': '2001-02-03',
          }
      ],
    });

void main() {
  final skip = NativeCore.instance == null ? 'needs LUMTUB_CORE_DLL' : null;

  late Directory folder;
  setUp(() async => folder = await Directory.systemTemp.createTemp('lumtub-wander'));
  // The core may still be writing its last save on Windows; a folder left
  // in the temp directory is harmless.
  tearDown(() async {
    for (var tries = 0; tries < 10; tries++) {
      try {
        await folder.delete(recursive: true);
        return;
      } on FileSystemException {
        await Future<void>.delayed(const Duration(milliseconds: 200));
      }
    }
  });

  WanderController make({Set<String> hidden = const {}, Set<String> aiLabeled = const {}}) =>
      WanderController(
        dataFolder: folder,
        hidden: (items) => {
          for (final item in items)
            if (hidden.contains(item.id)) item.id
        },
        hiddenOnceAsked: (item) async => aiLabeled.contains(item.id),
        clock: () => DateTime(2026, 11, 29),
        loadAsset: (asset) async => switch (asset) {
          'wander/daily-life.json' =>
            _collection('Walks', [for (var i = 0; i < 6; i++) 'EXAMPLE000$i']),
          'wander/poems.json' => _collection('Poems', ['POEM0000001', 'POEM0000002']),
          'wander/windows.json' => _collection('Cameras', ['CAMERA00001'], live: true),
          _ => throw StateError('no $asset'),
        },
      );

  test('a wander never shows what the block rules or the AI filter hide', () async {
    final wander = make(hidden: {'EXAMPLE0000', 'EXAMPLE0001'}, aiLabeled: {'EXAMPLE0002'});
    await wander.load();
    expect(wander.official.keys, containsAll(['daily-life', 'poems', 'windows']));
    await wander.setMode(WanderMode.diverse);
    final seen = <String>{};
    await wander.begin();
    while (wander.state == WanderState.ready) {
      expect(seen.add(wander.candidate!.videoId), isTrue);
      await wander.another();
    }
    expect(wander.state, WanderState.exhausted);
    expect(seen, isNot(contains('EXAMPLE0000')));
    expect(seen, isNot(contains('EXAMPLE0001')));
    expect(seen, isNot(contains('EXAMPLE0002')));
    expect(seen, containsAll(['EXAMPLE0003', 'EXAMPLE0004', 'EXAMPLE0005', 'CAMERA00001']));
  }, skip: skip);

  test('each way is its own rule, and the day is the same on every call', () async {
    final wander = make();
    await wander.load();
    wander.setWay(WanderWay.window);
    await wander.begin();
    expect(wander.candidate?.videoId, 'CAMERA00001');
    wander.setWay(WanderWay.timeCapsule);
    await wander.begin();
    expect(wander.state, WanderState.ready);
    // The first call checks the pick and the next one gives it, unless the
    // day's pick was already checked above (which picks it is depends on
    // the date).
    final first = wander.today('poem');
    expect(first == null || !wander.isChecking, isTrue);
    for (var i = 0; i < 100 && wander.isChecking; i++) {
      await Future<void>.delayed(const Duration(milliseconds: 10));
    }
    final poem = wander.today('poem');
    expect(poem, isNotNull);
    expect(wander.today('poem')?.videoId, poem!.videoId);
  }, skip: skip);

  test('collections the user adds are kept by the core', () async {
    final wander = make();
    await wander.load();
    final (preview, error) =
        WanderController.check(_collection('Mine', ['MINE0000001']), origin: 'mine.json');
    expect(error, isNull);
    expect(await wander.add(preview!), isNull);
    expect(wander.sources.single.collection.title, 'Mine');
    final again = make();
    await again.load();
    expect(again.sources.single.origin, 'mine.json');
    await again.setOfficialEnabled('poems', false);
    expect(again.disabledOfficial, contains('poems'));
    expect(await again.remove(again.sources.single), isNull);
    expect(again.sources, isEmpty);
  }, skip: skip);

  test('a postcard carries its moment and words', () {
    final item = const WanderEntry(videoId: 'EXAMPLE0001', title: 'A walk').item;
    final (link, error) = WanderController.postcard(item, '1:23', 'Listen here', 'B');
    expect(error, isNull);
    final (card, problem) = WanderController.readPostcard(link!);
    expect(problem, isNull);
    expect(card!['t'], 83);
    expect(card['at'], '1:23');
    expect(card['m'], 'Listen here');
    expect(WanderController.postcard(item, '1:75', '', '').$1, isNull);
    expect(WanderController.moment(const Duration(seconds: 3723)), '1:02:03');
  }, skip: skip);

  test('a video a search found is kept only once it tells its own language', () async {
    VideoItem video(String id, int views) => VideoItem(
        id: id,
        title: 'Niveau 1 tot 100 $id',
        channel: 'C',
        url: 'https://www.youtube.com/watch?v=$id',
        duration: 600,
        viewCount: views,
        published: DateTime(2020, 5, 2));
    final asked = <String>[];
    final wander = WanderController(
      dataFolder: folder,
      hidden: (_) => const {},
      clock: () => DateTime(2026, 11, 30),
      loadAsset: (asset) async => throw StateError('no $asset'),
      search: (query, language, {live = false, byViews = false}) async => live
          ? [
              const VideoItem(
                  id: 'HARBOURCAM1',
                  title: 'Harbour live',
                  channel: 'C',
                  url: 'https://www.youtube.com/watch?v=HARBOURCAM1',
                  liveStatus: 'is_live'),
            ]
          : byViews
              ? [video('SPOKENDUTCH', 2000000), video('TRANSLATED', 900000)]
              // Searched for little-known videos: one this popular is left
              // out before anything more is asked about it.
              : [video('SPOKENDUTCH', 20000), video('TOOPOPULAR', 900000)],
      spokenIn: (item, language) async {
        asked.add(item.id);
        return item.id == 'SPOKENDUTCH' ? 'Wandeling door de stad' : null;
      },
    );
    await wander.load();
    await wander.follow();
    for (var i = 0; i < 100 && (wander.official['found']?.videos ?? 0) == 0; i++) {
      await Future<void>.delayed(const Duration(milliseconds: 20));
    }
    expect(asked, containsAll(['SPOKENDUTCH', 'TRANSLATED']));
    expect(asked, isNot(contains('HARBOURCAM1')), reason: 'a camera is filed under no language');
    expect(asked, isNot(contains('TOOPOPULAR')), reason: 'too many views to be little known');
    expect(wander.official['found']?.videos, 2,
        reason: 'a title translated into the language searched in does not make it that language; '
            'the live camera is kept');
    wander.dispose();
  }, skip: skip);
}
