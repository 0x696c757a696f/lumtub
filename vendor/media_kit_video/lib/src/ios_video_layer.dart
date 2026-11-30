// Lumtub: picture in picture on iOS, through the display layer libmpv's
// avfoundation video output draws into (ios/Classes/plugin/PlayerLayer.swift).
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

/// What the picture-in-picture window asks for or tells.
enum IosPipEvent {
  /// About to open (also when iOS opens it on going home).
  willStart,
  started,
  stopped,

  /// Its button to go back to the app was pressed.
  restore,

  /// The app came back from the background with the window open: it is
  /// being closed.
  returned,
  play,
  pause,

  /// Skip by [IosVideoLayer.onEvent]'s seconds (negative: back).
  skip,
  failed,
}

/// The iOS player's display layer and its picture-in-picture window.
class IosVideoLayer {
  IosVideoLayer._();

  static const _channel = MethodChannel('com.alexmercerind/media_kit_video');

  /// The handle of the player whose layer was made last.
  static int? current;

  /// Called for what the picture-in-picture window does: the event, the
  /// seconds of a skip, and an error's text for [IosPipEvent.failed].
  static void Function(IosPipEvent event, double? seconds, String? error)? onEvent;

  /// Whether picture in picture is open now.
  static final ValueNotifier<bool> active = ValueNotifier(false);

  static bool get available => Platform.isIOS && current != null;

  static Map<String, Object?> _args([Map<String, Object?> more = const {}]) => {'handle': current.toString(), ...more};

  /// Where playback is: the window's progress bar and its play button show
  /// it.
  static Future<void> update({required Duration position, required Duration duration, required bool playing, required double rate, required bool live}) async {
    if (!available) return;
    await _channel.invokeMethod('Layer.Update', _args({
      'position': position.inMilliseconds / 1000,
      'duration': duration.inMilliseconds / 1000,
      'playing': playing,
      'rate': rate,
      'live': live,
    }));
  }

  /// Opens picture in picture; false when this device or the moment can't.
  static Future<bool> start() async => available && (await _channel.invokeMethod<bool>('Layer.StartPip', _args()) ?? false);

  static Future<void> stop() async {
    if (available) await _channel.invokeMethod('Layer.StopPip', _args());
  }

  /// Whether going to the Home Screen while the video plays opens picture
  /// in picture.
  static Future<void> setAuto(bool on) async {
    if (available) await _channel.invokeMethod('Layer.AutoPip', _args({'on': on}));
  }

  static int _warmth = 0xFFFFFFFF;

  /// The eye-care warm light over the picture, as the colour white becomes
  /// (opaque white: none). It is multiplied into the picture by Core
  /// Animation above the layer: Flutter draws over the platform view and
  /// has nothing of the picture to multiply. Picture in picture shows the
  /// layer alone, unwarmed.
  static Future<void> setWarmth(int argb) async {
    if (!available || argb == _warmth) return;
    _warmth = argb;
    await _channel.invokeMethod('Layer.Warmth', _args({'argb': argb}));
  }

  /// Mirrors the picture in libmpv's video output (mpv's hflip filter
  /// can't take VideoToolbox frames). Stays for the player's life, so it is
  /// set again whenever it may have changed.
  static Future<void> setMirror(bool on) async {
    if (!available) return;
    await _channel.invokeMethod('Layer.Mirror', _args({'on': on}));
  }

  /// Subtitles the app shows where libmpv draws none, for picture in
  /// picture, drawn natively: [lines] top to bottom, each with 'text',
  /// 'font', 'size' and 'outline' in canvas pixels, 'color' ARGB, 'bold'
  /// and 'box' (ARGB or null), centred on a canvas [canvasWidth] by
  /// [canvasHeight] the picture's shape, the last one's bottom at [bottom].
  /// No lines take them away. Used only while the window is open, in place
  /// of libmpv's.
  static Future<void> setSubtitles(List<Map<String, Object?>> lines, {double canvasWidth = 0, double canvasHeight = 0, double bottom = 0, double spacing = 0}) async {
    if (!available) return;
    await _channel.invokeMethod('Layer.Subtitles', _args({
      'lines': lines,
      'canvasWidth': canvasWidth,
      'canvasHeight': canvasHeight,
      'bottom': bottom,
      'spacing': spacing,
    }));
  }

  static Future<bool> supported() async => available && (await _channel.invokeMethod<bool>('Layer.PipSupported', _args()) ?? false);

  static final _byName = {for (final e in IosPipEvent.values) e.name: e};

  /// From the native side, through NativeVideoController's channel handler.
  static void handleEvent(int handle, String event, double? seconds) {
    if (handle != current) return;
    final failed = event.startsWith('failed:');
    final kind = failed ? IosPipEvent.failed : _byName[event];
    if (kind == null) return;
    if (kind == IosPipEvent.willStart || kind == IosPipEvent.started) {
      active.value = true;
    } else if (kind == IosPipEvent.stopped || kind == IosPipEvent.failed) {
      active.value = false;
    }
    onEvent?.call(kind, seconds, failed ? event.substring('failed:'.length) : null);
  }
}
