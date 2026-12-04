import 'dart:async';
import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/video_output_size.dart';

void main() {
  test('fits the video into the largest box, never above its own size', () {
    const video = Size(3840, 2160);
    expect(VideoOutputSize.target(video, const [Size(1240, 698), Size(320, 180)]), (1240, 698));
    expect(VideoOutputSize.target(video, const [Size(1000, 1000)]), (1000, 562));
    expect(VideoOutputSize.target(video, const [Size(3840, 2400)]), isNull);
    expect(VideoOutputSize.target(video, const []), isNull);
    expect(VideoOutputSize.target(Size.zero, const [Size(100, 100)]), isNull);
  });

  test('covers the box when the picture is zoomed or stretched', () {
    final (w, h) =
        VideoOutputSize.target(const Size(1920, 800), const [Size(1280, 720)], cover: true)!;
    expect(h, greaterThanOrEqualTo(720));
    expect(w / h, closeTo(1920 / 800, 0.01));
    expect(VideoOutputSize.target(const Size(1280, 720), const [Size(1920, 1080)], cover: true),
        isNull);
  });

  test('draws the player\'s shape for subtitles beside a picture of another shape', () {
    // A portrait video in a wide player: the whole player, the picture in
    // its middle at the fitted size.
    expect(VideoOutputSize.target(const Size(1080, 1920), const [Size(1280, 720)], canvas: true),
        (1280, 720));
    // A player larger than the picture: the picture at its own size, the
    // drawing still the player's shape.
    expect(VideoOutputSize.target(const Size(720, 1280), const [Size(2560, 1440)], canvas: true),
        (2276, 1280));
    // The same shape: as without.
    expect(VideoOutputSize.target(const Size(1920, 1080), const [Size(3840, 2160)], canvas: true),
        isNull);
    expect(VideoOutputSize.target(const Size(1920, 1080), const [Size(1280, 720)], canvas: true),
        (1280, 720));
    // Covering the player wins.
    expect(
        VideoOutputSize.target(const Size(1080, 1920), const [Size(1280, 720)],
            canvas: true, cover: true),
        isNull);
  });

  test('takes the player\'s shape at once when subtitles are drawn by libmpv', () async {
    final applied = <(int?, int?)>[];
    final size = VideoOutputSize((w, h) async => applied.add((w, h)),
        delay: const Duration(milliseconds: 1));
    size.video = const Size(1080, 1920);
    size.show(Object(), const Size(1280, 720));
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(applied.last, (406, 720));
    size.canvas = true;
    expect(size.canvasShaped, isTrue);
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(applied.last, (1280, 720));
    size.cover = true;
    expect(size.canvasShaped, isFalse);
    size.dispose();
  });

  test('applies the size once things settle, and keeps it while a page covers the video', () async {
    final applied = <(int?, int?)>[];
    final size = VideoOutputSize((w, h) async => applied.add((w, h)),
        delay: const Duration(milliseconds: 10));
    Future<void> settle() => Future.delayed(const Duration(milliseconds: 50));
    final page = Object();
    size.video = const Size(3840, 2160);
    size.show(page, const Size(800, 600));
    size.show(page, const Size(1280, 720));
    await settle();
    expect(applied, [(1280, 720)]);
    size.show(page, const Size(1280, 720));
    await settle();
    expect(applied, [(1280, 720)]);
    size.hide(page);
    await settle();
    expect(applied, [(1280, 720)]);
    expect(size.onScreen, isFalse);
  });

  test('draws small once a page has covered the video a while, full size at once on return',
      () async {
    final applied = <(int?, int?)>[];
    final size = VideoOutputSize((w, h) async => applied.add((w, h)),
        delay: const Duration(milliseconds: 10),
        coveredAfter: const Duration(milliseconds: 100));
    Future<void> settle() => Future.delayed(const Duration(milliseconds: 50));
    final page = Object();
    size.video = const Size(1920, 1080);
    size.show(page, const Size(1280, 720));
    await settle();
    // A quick look at another page keeps the size.
    size.hide(page);
    await settle();
    size.show(page, const Size(1280, 720));
    await Future<void>.delayed(const Duration(milliseconds: 150));
    expect(applied, [(1280, 720)]);
    size.hide(page);
    await Future<void>.delayed(const Duration(milliseconds: 200));
    expect(applied.last, (320, 180));
    size.show(page, const Size(1280, 720));
    expect(applied.last, (1280, 720));
    size.dispose();
  });

  test('registers the texture again at the same size', () async {
    final applied = <(int?, int?)>[];
    final size = VideoOutputSize((w, h) async => applied.add((w, h)),
        delay: const Duration(milliseconds: 10));
    size.video = const Size(1920, 1080);
    size.show(Object(), const Size(1280, 720));
    await Future<void>.delayed(const Duration(milliseconds: 50));
    await size.refresh();
    expect(applied, [(1280, 720), (1280, 722), (1280, 720)]);
  });

  test('draws small while the window is hidden and full size at once on return', () async {
    final applied = <(int?, int?)>[];
    final size = VideoOutputSize((w, h) async => applied.add((w, h)),
        delay: const Duration(milliseconds: 10));
    Future<void> settle() => Future.delayed(const Duration(milliseconds: 50));
    final page = Object();
    size.video = const Size(1920, 1080);
    size.show(page, const Size(1280, 720));
    await settle();
    size.hidden = true;
    await settle();
    expect(applied.last, (320, 180));
    size.hidden = false;
    expect(applied.last, (1280, 720));
  });

  test('sets one size at a time, the latest of those waiting, and survives a failure', () async {
    final applied = <(int?, int?)>[];
    final errors = <Object>[];
    var running = 0, most = 0;
    final size = VideoOutputSize((w, h) async {
      running++;
      most = running > most ? running : most;
      await Future<void>.delayed(const Duration(milliseconds: 30));
      running--;
      applied.add((w, h));
      if (w == 960) throw StateError('texture lost');
    }, delay: const Duration(milliseconds: 1), onError: errors.add);
    final page = Object();
    size.video = const Size(1920, 1080);
    size.show(page, const Size(960, 540));
    await Future<void>.delayed(const Duration(milliseconds: 10));
    size.show(page, const Size(1280, 720));
    await Future<void>.delayed(const Duration(milliseconds: 3));
    size.show(page, const Size(1600, 900));
    await Future<void>.delayed(const Duration(milliseconds: 120));
    expect(most, 1);
    expect(applied, [(960, 540), (1600, 900)]);
    expect(errors, hasLength(1));
  });

  test('sets nothing more once disposed, not even a size already waiting', () async {
    final applied = <(int?, int?)>[];
    // The first size is held being set until after dispose, whatever the
    // timers of a slow machine do.
    final first = Completer<void>();
    final started = Completer<void>();
    final size = VideoOutputSize((w, h) async {
      if (!started.isCompleted) {
        started.complete();
        await first.future;
      }
      applied.add((w, h));
    }, delay: const Duration(milliseconds: 1));
    final page = Object();
    size.video = const Size(1920, 1080);
    size.show(page, const Size(960, 540));
    await started.future;
    size.show(page, const Size(1280, 720));
    await Future<void>.delayed(const Duration(milliseconds: 20));
    size.dispose();
    size.hidden = true;
    await size.refresh();
    first.complete();
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(applied, [(960, 540)]);
  });
}
