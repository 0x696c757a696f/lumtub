import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/app/video_list_loader.dart';
import 'package:lumtub/explore_filters.dart';
import 'package:lumtub/search_options.dart';
import 'package:lumtub/ui/pages/explore_page.dart';
import 'package:lumtub/video_repository.dart';
import 'package:material_ui/material_ui.dart';

String _video(int i) => jsonEncode(
    {'id': 'f${i.toString().padLeft(10, '0')}', 'title': 'Found $i', 'channel': 'Channel $i'});

/// A search that finds [found] videos at once and then nothing more for
/// as long as anyone waits, as a language check over a narrow search.
Stream<String> _few(int found) async* {
  for (var i = 0; i < found; i++) {
    yield _video(i);
  }
  await Completer<void>().future;
}

Future<AppController> _open(WidgetTester tester, int found) async {
  tester.view.physicalSize = const Size(950, 1400);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final controller = AppController()..ready = true;
  controller.setExplore(quality: SearchQuality.uhd, region: ExploreRegion.values[1]);
  controller.explore = VideoListLoader(() => Listing(() => _few(found)),
      readAhead: false, where: (_) => true, fill: 8, budget: const Duration(seconds: 2))
    // ignore: invalid_use_of_protected_member, invalid_use_of_visible_for_testing_member
    ..addListener(controller.notifyListeners)
    ..loadMore();
  await tester.pumpWidget(MaterialApp(
      home: Scaffold(
          body: ListenableBuilder(
    listenable: controller,
    builder: (context, _) => ExplorePage(controller: controller),
  ))));
  await tester.pump();
  return controller;
}

void main() {
  testWidgets('few found: shows them, stops in time and offers to loosen each filter',
      (tester) async {
    final controller = await _open(tester, 2);
    await tester.pump(const Duration(milliseconds: 400));
    expect(find.text('Found 0'), findsOneWidget, reason: 'finds show before the page is full');
    await tester.pump(const Duration(seconds: 3));
    final loader = controller.explore!;
    expect(loader.loading, isFalse);
    expect(loader.stopped, isTrue);
    expect(find.text('Only 2 found with these filters so far'), findsOneWidget);
    expect(find.text('Keep looking'), findsOneWidget);
    expect(find.text('Without 4K'), findsOneWidget);
    expect(find.textContaining('Without ${ExploreRegion.values[1].label}'), findsOneWidget);

    await tester.tap(find.text('Without 4K'));
    await tester.pump();
    expect(controller.exploreQuality, SearchQuality.any);
    controller.explore?.dispose();
  });

  testWidgets('none found: an empty state that says what to do, not placeholders', (tester) async {
    final controller = await _open(tester, 0);
    await tester.pump(const Duration(seconds: 3));
    expect(controller.explore!.stopped, isTrue);
    expect(find.text('Nothing found with these filters yet'), findsOneWidget);
    expect(find.text('Keep looking'), findsOneWidget);
    expect(find.text('Without 4K'), findsOneWidget);
    controller.explore?.dispose();
  });
}
