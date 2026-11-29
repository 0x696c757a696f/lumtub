import 'dart:async';
import 'dart:convert';

import 'package:fake_async/fake_async.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app/video_list_loader.dart';
import 'package:lumtub/video_repository.dart';

String _video(int i) =>
    jsonEncode({'id': 'v${i.toString().padLeft(10, '0')}', 'title': '$i', 'channel': ''});

/// A search whose videos each cost a language lookup and of which only one
/// in [every] is in the language picked, as Italian with a narrow viewpoint
/// and 4K: [asked] counts the lookups.
class _SparseSearch {
  _SparseSearch({required this.every});
  final int every;
  static const total = 3000;

  /// About 4.6 lookups a second, as an iPhone ran them (2026-11-20).
  static const lookup = Duration(milliseconds: 220);
  int asked = 0;

  /// Stops looking up once its reader cancels, as VideoLanguages.only does.
  Stream<String> open() {
    late StreamController<String> out;
    Timer? timer;
    var i = 0;
    out = StreamController<String>(
      onListen: () => timer = Timer.periodic(lookup, (_) {
        if (i >= total) {
          timer?.cancel();
          unawaited(out.close());
          return;
        }
        asked++;
        if (i % every == every - 1) out.add(_video(i));
        i++;
      }),
      onPause: () => timer?.cancel(),
      onResume: () => timer = Timer.periodic(lookup, (_) {
        if (i >= total) {
          timer?.cancel();
          unawaited(out.close());
          return;
        }
        asked++;
        if (i % every == every - 1) out.add(_video(i));
        i++;
      }),
      onCancel: () => timer?.cancel(),
    );
    return out.stream;
  }
}

typedef _Run = ({double? firstShown, double? settled, int asked, int shown, bool stopped});

_Run _measure({required int every, Duration? budget, Duration? emptyBudget, double? rank}) {
  late _Run out;
  fakeAsync((async) {
    final search = _SparseSearch(every: every);
    final loader = VideoListLoader(() => Listing(search.open, timeout: const Duration(hours: 1)),
        where: (_) => true,
        fill: 8,
        rank: rank == null ? null : (item) => rank,
        readAhead: false,
        budget: budget,
        emptyBudget: emptyBudget);
    double? first, settled;
    final clock = Stopwatch();
    final started = async.elapsed;
    double now() => (async.elapsed - started).inMilliseconds / 1000;
    loader.addListener(() {
      if (first == null && loader.items.isNotEmpty) first = now();
      if (settled == null && !loader.loading) settled = now();
    });
    clock.start();
    loader.loadMore();
    async.elapse(const Duration(minutes: 15));
    out = (
      firstShown: first,
      settled: settled,
      asked: search.asked,
      shown: loader.items.length,
      stopped: loader.stopped
    );
    loader.dispose();
    async.flushTimers();
  });
  return out;
}

void main() {
  const budget = Duration(seconds: 15), empty = Duration(seconds: 40);

  test('a sparse language filter shows its first find at once and stops in time', () {
    // One video in 40 in the language: before, nothing showed until a page
    // of 20 was together (about 3 minutes of lookups).
    final run = _measure(every: 40, budget: budget, emptyBudget: empty, rank: 1);
    printOnFailure('$run');
    expect(run.firstShown, lessThan(10));
    expect(run.settled, lessThanOrEqualTo(15.5));
    expect(run.stopped, isTrue);
    expect(run.asked, lessThan(80));
  });

  test('with nothing in the language it gives up within the longer budget', () {
    final run = _measure(every: 100000, budget: budget, emptyBudget: empty);
    expect(run.firstShown, isNull);
    expect(run.settled, lessThanOrEqualTo(40.5));
    expect(run.stopped, isTrue);
    expect(run.asked, lessThan(200));
  });

  test('keep looking goes on where the stopped round left off', () {
    fakeAsync((async) {
      final search = _SparseSearch(every: 40);
      final loader = VideoListLoader(() => Listing(search.open, timeout: const Duration(hours: 1)),
          where: (_) => true, fill: 8, readAhead: false, budget: budget, emptyBudget: empty);
      loader.loadMore();
      async.elapse(const Duration(seconds: 20));
      expect(loader.stopped, isTrue);
      final shown = loader.items.length;
      // Scrolling to the end reads no further.
      loader.loadMore();
      async.elapse(const Duration(seconds: 5));
      expect(loader.loading, isFalse);
      loader.keepLooking();
      async.elapse(const Duration(seconds: 20));
      expect(loader.items.length, greaterThan(shown));
      expect({for (final v in loader.items) v.id}, hasLength(loader.items.length));
      loader.dispose();
      async.flushTimers();
    });
  });

  test('a plentiful language fills its page well within the budget', () {
    final run = _measure(every: 1, budget: budget, emptyBudget: empty, rank: 1);
    expect(run.firstShown, lessThan(1));
    expect(run.stopped, isFalse);
    expect(run.shown, 20);
  });
}
