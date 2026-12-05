/// This file is a part of media_kit (https://github.com/media-kit/media-kit).
///
/// Copyright © 2021 & onwards, Hitesh Kumar Saini <saini123hitesh@gmail.com>.
/// All rights reserved.
/// Use of this source code is governed by MIT license that can be found in the LICENSE file.
import 'dart:io';
import 'dart:async';
import 'dart:collection';
import 'package:flutter/services.dart';
import 'package:flutter/foundation.dart';
import 'package:synchronized/synchronized.dart';

import 'package:media_kit/media_kit.dart';

import 'package:media_kit_video/src/utils/query_decoders.dart';
import 'package:media_kit_video/src/video_controller/platform_video_controller.dart';

/// {@template android_video_controller}
///
/// AndroidVideoController
/// ----------------------
///
/// The [PlatformVideoController] implementation based on native JNI & C/C++ used on Android.
///
/// {@endtemplate}
class AndroidVideoController extends PlatformVideoController {
  /// Whether [AndroidVideoController] is supported on the current platform or not.
  static bool get supported => Platform.isAndroid;

  /// Pointer address to the global object reference of `android.view.Surface` i.e. `(intptr_t)(*android.view.Surface)`.
  final ValueNotifier<int?> wid = ValueNotifier<int?>(null);

  /// [Lock] used to synchronize [onLoadHooks], [onUnloadHooks] & [subscription].
  final lock = Lock();

  NativePlayer get platform => player.platform as NativePlayer;

  Future<void> setProperty(String key, String value) async {
    await platform.setProperty(key, value, waitForInitialization: false);
  }

  Future<void> setProperties(Map<String, String> properties) async {
    for (final entry in properties.entries) {
      await setProperty(entry.key, entry.value);
    }
  }

  /// Listener for updating the --wid property.
  ///
  /// Lumtub: while [_directOutput] is on, the output is the newest direct
  /// surface still alive, drawn by MediaCodec itself (mediacodec_embed).
  Future<void> widListener() {
    return lock.synchronized(() async {
      final direct = _directOutput;
      final surface = direct ? _directSurface : null;
      final width = direct ? surface?.width ?? 1 : rect.value?.width.toInt() ?? 1;
      final height = direct ? surface?.height ?? 1 : rect.value?.height.toInt() ?? 1;
      final androidSurfaceSizeValue = [width, height].join('x');
      final reference = direct ? surface?.wid : wid.value;
      final widValue = reference?.toString() ?? '0';
      final vo = direct ? 'mediacodec_embed' : configuration.vo!;
      // When --wid is 0, vo=null is required to avoid SIGSEGV.
      final voValue = widValue == '0' ? 'null' : vo;
      // MediaCodec is set up with its output surface, so the decoder opens
      // again for a new one, and when the picture leaves or comes back to
      // mpv's renderer. A track turned off (听视频) stays off. A track
      // parked while no surface was there comes back with the next one,
      // also when the picture left the direct surface meanwhile.
      final reopen = vo == 'mediacodec_embed' || _embedded || _parkedVid != null;
      _embedded = vo == 'mediacodec_embed' && widValue != '0';
      String? vidValue;
      if (reopen) {
        // Parked only while MediaCodec waits for a direct surface. Back in
        // mpv's renderer the track stays on with no texture yet: its
        // picture's size is what makes the texture (and a --wid) at all.
        if (widValue == '0' && direct) {
          final current = await _vid();
          if (current != 'no') _parkedVid = current;
          vidValue = 'no';
        } else {
          final current = await _vid();
          vidValue = current == 'no' ? _parkedVid ?? 'no' : current;
          _parkedVid = null;
          await setProperty('vid', 'no');
        }
      }
      // It is important to re-initialize --vo after --android-surface-size.
      await setProperty('vo', 'null');
      await setProperties(
        {
          // ORDER IS IMPORTANT.
          'android-surface-size': androidSurfaceSizeValue,
          'wid': widValue,
          'vo': voValue,
          // It is important to re-initialize --vid in-case of --vo=mediacodec_embed.
          // Not doing so causes error "Could not open codec." & video never gets rendered.
          if (vidValue != null) 'vid': vidValue,
        },
      );
      // Instead of seeking to the start (Duration.zero), seek to the current playback position
      // without jumping the user to the start of the media.
      final currentPosition = player.state.position;
      await player.seek(currentPosition);
    });
  }

  Future<String> _vid() async {
    try {
      return (await platform.getProperty('vid', waitForInitialization: false)).trim();
    } catch (_) {
      return 'auto';
    }
  }

  /// Lumtub: whether MediaCodec draws into a direct surface now.
  bool _embedded = false;

  /// Lumtub: whether the output goes to the direct surfaces. [directSurface]
  /// shows them; it turns on before this (a surface must exist first) and
  /// off after (mpv lets go of a surface before its view goes).
  bool _directOutput = false;

  /// Lumtub: the video track turned off while no direct surface was there.
  String? _parkedVid;

  /// Lumtub: the direct surfaces alive, by view, oldest first; the newest one
  /// shows the picture (a fullscreen view over the page's, say).
  final _directSurfaces = <int, _DirectSurface>{};
  _DirectSurface? get _directSurface =>
      _directSurfaces.isEmpty ? null : _directSurfaces.values.last;
  Completer<void>? _directSurfaceArrived;

  void _directSurfaceChanged(int view, int wid, int width, int height) {
    _directSurfaces.remove(view);
    if (wid != 0) _directSurfaces[view] = _DirectSurface(wid, width, height);
    if (wid != 0 && !(_directSurfaceArrived?.isCompleted ?? true)) {
      _directSurfaceArrived!.complete();
    }
    if (_directOutput) unawaited(widListener());
  }

  /// Lumtub: sends the picture to a direct surface ([on]) or back to the
  /// texture. The surface comes from a [Video] showing this controller;
  /// when none arrives within [wait], the texture stays and this answers
  /// false.
  Future<bool> showDirectSurface(bool on, {Duration wait = const Duration(seconds: 3)}) async {
    if (!on) {
      if (_directOutput) {
        _directOutput = false;
        await widListener();
      }
      _setDirectSurface(false);
      return true;
    }
    if (_directOutput) return true;
    _setDirectSurface(true);
    if (_directSurface == null) {
      final arrived = _directSurfaceArrived = Completer<void>();
      try {
        await arrived.future.timeout(wait);
      } on TimeoutException {
        _setDirectSurface(false);
        return false;
      } finally {
        _directSurfaceArrived = null;
      }
      // Turned off meanwhile.
      if (!directSurface.value) return false;
    }
    _directOutput = true;
    await widListener();
    return true;
  }

  void _setDirectSurface(bool on) {
    directSurface.value = on;
    PlatformVideoController.anyDirectSurface.value = on;
  }

  /// Lumtub: hands the warm light's colour (0xAARRGGBB, white for none) to
  /// the direct surfaces; true where they carry it (Android 16 and later
  /// with the display hardware's 3D lookup tables).
  static Future<bool> setDirectWarmth(int argb) async {
    try {
      return await _channel.invokeMethod<bool>('Utils.DirectWarmth', {'argb': argb}) ?? false;
    } catch (_) {
      return false;
    }
  }

  static bool? _directWarmthSupported;

  /// Lumtub: whether the direct surfaces can carry the warm light.
  static Future<bool> directWarmthSupported() async {
    final known = _directWarmthSupported;
    if (known != null) return known;
    try {
      final supported =
          await _channel.invokeMethod<bool>('Utils.DirectWarmthSupported') ?? false;
      _directWarmthSupported = supported;
      return supported;
    } catch (_) {
      return false;
    }
  }

  /// Lumtub: Android's API level, 0 when unknown.
  static Future<int> sdkInt() async {
    try {
      return await _channel.invokeMethod<int>('Utils.SdkInt') ?? 0;
    } catch (_) {
      return 0;
    }
  }

  /// Lumtub: the HDR kinds the screen shows as HDR now: 'pq', 'hlg'.
  static Future<List<String>> displayHdrTypes() async {
    try {
      final types = await _channel.invokeMethod<List<Object?>>('Utils.DisplayHdrTypes');
      return [
        for (final type in types ?? const <Object?>[])
          if (type is String) type
      ];
    } catch (_) {
      return const [];
    }
  }

  /// Lumtub: how much brighter than standard white the screen shows now
  /// (Android 14 and later); above 1 while HDR is on screen, null where
  /// the system does not say.
  static Future<double?> displayHdrSdrRatio() async {
    try {
      final ratio = await _channel.invokeMethod<double>('Utils.DisplayHdrSdrRatio');
      return ratio == null || ratio <= 0 ? null : ratio;
    } catch (_) {
      return null;
    }
  }

  /// [StreamSubscription] for listening to video [Rect].
  StreamSubscription<VideoParams>? videoParamsSubscription;

  /// {@macro android_video_controller}
  AndroidVideoController._(
    super.player,
    super.configuration,
  ) {
    wid.addListener(widListener);
    videoParamsSubscription = player.stream.videoParams.listen(
      (event) => lock.synchronized(() async {
        final int width;
        final int height;
        if (event.rotate == 0 || event.rotate == 180) {
          width = event.dw ?? 0;
          height = event.dh ?? 0;
        } else {
          // width & height are swapped for 90 or 270 degrees rotation.
          width = event.dh ?? 0;
          height = event.dw ?? 0;
        }

        final isZero = width == 0 || height == 0;
        final isSame = width == rect.value?.width.toInt() && height == rect.value?.height.toInt();
        if (isZero || isSame) {
          return;
        }

        final handle = await player.handle;

        await _channel.invokeMethod(
          'VideoOutputManager.SetSurfaceSize',
          {
            'handle': handle.toString(),
            'width': width.toString(),
            'height': height.toString(),
          },
        );

        rect.value = Rect.fromLTWH(
          0.0,
          0.0,
          width.toDouble(),
          height.toDouble(),
        );

        if (!waitUntilFirstFrameRenderedCompleter.isCompleted) {
          waitUntilFirstFrameRenderedCompleter.complete();
        }
      }),
    );
  }

  /// {@macro android_video_controller}
  static Future<PlatformVideoController> create(
    Player player,
    VideoControllerConfiguration configuration,
  ) async {
    Future<String> getDefaultHwdec() async {
      // Enforce software rendering in emulators.
      bool hw = configuration.enableHardwareAcceleration;
      final bool isEmulator = await _channel.invokeMethod('Utils.IsEmulator');
      if (isEmulator) {
        hw = false;
        debugPrint('media_kit: Emulator detected.');
        debugPrint('media_kit: Enforcing S/W rendering.');
      }
      return hw ? 'auto-safe' : 'no';
    }

    // Update [configuration] to have default values.
    configuration = configuration.copyWith(
      vo: configuration.vo ?? 'gpu',
      hwdec: configuration.hwdec ?? await getDefaultHwdec(),
    );

    // Retrieve the native handle of the [Player].
    final handle = await player.handle;
    // Return the existing [VideoController] if it's already created.
    if (_controllers.containsKey(handle)) {
      return _controllers[handle]!;
    }

    // In case no video-decoders are found, this means media_kit_libs_***_audio is being used.
    // Thus, --vid=no is required to prevent libmpv from trying to decode video (otherwise bad things may happen).
    //
    // Search for common H264 decoder to check if video support is available.
    final decoders = await queryDecoders(handle);
    if (!decoders.contains('h264')) {
      throw UnsupportedError(
        '[VideoController] is not available.'
        ' '
        'Please use media_kit_libs_***_video instead of media_kit_libs_***_audio.',
      );
    }

    // Creation:
    final controller = AndroidVideoController._(
      player,
      configuration,
    );

    controller.directHandle = handle;

    // Register [_dispose] for execution upon [Player.dispose].
    player.platform?.release.add(controller._dispose);

    // Store the [VideoController] in the [_controllers].
    _controllers[handle] = controller;

    await _channel.invokeMethod(
      'VideoOutputManager.Create',
      {
        'handle': handle.toString(),
      },
    );

    await controller.setProperties(
      {
        // It is necessary to set vo=null here to avoid SIGSEGV, --wid must be assigned before vo=gpu is set.
        'vo': 'null',
        'hwdec': configuration.hwdec!,
        'vid': 'auto',
        'opengl-es': 'yes',
        'force-window': 'yes',
        'gpu-context': 'android',
        'sub-use-margins': 'no',
        'sub-font-provider': 'none',
        'sub-scale-with-window': 'yes',
        'hwdec-codecs': 'h264,hevc,mpeg4,mpeg2video,vp8,vp9,av1',
      },
    );

    // Return the [PlatformVideoController].
    return controller;
  }

  /// Sets the required size of the video output.
  /// This may yield substantial performance improvements if a small [width] & [height] is specified.
  ///
  /// Remember:
  /// * “Premature optimization is the root of all evil”
  /// * “With great power comes great responsibility”
  @override
  Future<void> setSize({
    int? width,
    int? height,
  }) {
    throw UnsupportedError(
      '[AndroidVideoController.setSize] is not available on Android',
    );
  }

  /// Disposes the instance. Releases allocated resources back to the system.
  Future<void> _dispose() async {
    super.dispose();
    wid.removeListener(widListener);
    wid.dispose();
    if (directSurface.value) PlatformVideoController.anyDirectSurface.value = false;
    directSurface.dispose();
    await videoParamsSubscription?.cancel();
    final handle = await player.handle;
    _controllers.remove(handle);
    await _channel.invokeMethod(
      'VideoOutputManager.Dispose',
      {
        'handle': handle.toString(),
      },
    );
  }

  /// Currently created [AndroidVideoController]s.
  static final _controllers = HashMap<int, AndroidVideoController>();

  /// [MethodChannel] for invoking platform specific native implementation.
  static final _channel = const MethodChannel('com.alexmercerind/media_kit_video')
    ..setMethodCallHandler(
      (MethodCall call) async {
        try {
          debugPrint(call.method.toString());
          debugPrint(call.arguments.toString());
          switch (call.method) {
            case 'VideoOutput.Resize':
              {
                // Notify about updated texture ID & [Rect].
                final int handle = call.arguments['handle'];
                final Rect rect = Rect.fromLTWH(
                  call.arguments['rect']['left'] * 1.0,
                  call.arguments['rect']['top'] * 1.0,
                  call.arguments['rect']['width'] * 1.0,
                  call.arguments['rect']['height'] * 1.0,
                );
                final int id = call.arguments['id'];
                final int wid = call.arguments['wid'];
                _controllers[handle]?.rect.value = rect;
                _controllers[handle]?.id.value = id;
                _controllers[handle]?.wid.value = wid;
                break;
              }
            case 'VideoOutput.DirectSurface':
              {
                final arguments = call.arguments as Map<Object?, Object?>;
                final handle = arguments['handle']! as int;
                _controllers[handle]?._directSurfaceChanged(
                  arguments['view']! as int,
                  arguments['wid']! as int,
                  arguments['width'] as int? ?? 1,
                  arguments['height'] as int? ?? 1,
                );
                break;
              }
            case 'VideoOutput.WaitUntilFirstFrameRenderedNotify':
              {
                // Notify about updated texture ID & [Rect].
                final int handle = call.arguments['handle'];
                debugPrint(handle.toString());
                // Notify about the first frame being rendered.
                final completer = _controllers[handle]?.waitUntilFirstFrameRenderedCompleter;
                if (!(completer?.isCompleted ?? true)) {
                  completer?.complete();
                }
                break;
              }
            default:
              {
                break;
              }
          }
        } catch (exception, stacktrace) {
          debugPrint(exception.toString());
          debugPrint(stacktrace.toString());
        }
      },
    );
}

/// Lumtub: a direct surface's reference and size, in physical pixels.
class _DirectSurface {
  const _DirectSurface(this.wid, this.width, this.height);
  final int wid;
  final int width;
  final int height;
}
