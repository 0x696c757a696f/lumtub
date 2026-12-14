/// This file is a part of media_kit (https://github.com/media-kit/media-kit).
///
/// Copyright © 2021 & onwards, Hitesh Kumar Saini <saini123hitesh@gmail.com>.
/// All rights reserved.
/// Use of this source code is governed by MIT license that can be found in the LICENSE file.
import 'dart:io';
import 'dart:async';
import 'dart:collection';
import 'dart:typed_data';
import 'dart:ui' show Rect;
import 'package:flutter/services.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:synchronized/synchronized.dart';

import 'package:media_kit/media_kit.dart';

import 'package:media_kit_video/src/ios_video_layer.dart';
import 'package:media_kit_video/src/utils/query_decoders.dart';
import 'package:media_kit_video/src/video_controller/platform_video_controller.dart';

/// {@template native_video_controller}
///
/// NativeVideoController
/// ---------------------
///
/// The [PlatformVideoController] implementation based on native C/C++ used on:
/// * Windows
/// * GNU/Linux
/// * macOS
/// * iOS
///
/// {@endtemplate}
class NativeVideoController extends PlatformVideoController {
  /// Whether [NativeVideoController] is supported on the current platform or not.
  static bool get supported =>
      Platform.isWindows ||
      Platform.isLinux ||
      Platform.isMacOS ||
      Platform.isIOS;

  /// Fixed width of the video output.
  int? width;

  /// Fixed height of the video output.
  int? height;

  /// Width of the video (from [VideoParams]).
  int? videoParamsWidth;

  /// Height of the video (from [VideoParams]).
  int? videoParamsHeight;

  /// [Lock] used to synchronize [onLoadHooks], [onUnloadHooks] & [subscription].
  final lock = Lock();

  NativePlayer get platform => player.platform as NativePlayer;

  Future<void> setProperty(String key, String value) async {
    await platform.setProperty(key, value, waitForInitialization: false);
  }

  Future<void> setProperties(Map<String, String> properties) async {
    // ORDER IS IMPORTANT.
    for (final entry in properties.entries) {
      await setProperty(entry.key, entry.value);
    }
  }

  /// [StreamSubscription] for listening to video [Rect].
  StreamSubscription<VideoParams>? videoParamsSubscription;

  /// {@macro native_video_controller}
  NativeVideoController._(
    super.player,
    super.configuration,
  )   : width = configuration.width,
        height = configuration.height {
    videoParamsSubscription = player.stream.videoParams.listen(
      (event) => lock.synchronized(() async {
        if ([0, null].contains(event.dw) || [0, null].contains(event.dh)) {
          return;
        }

        final int handle = await player.handle;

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

        if (videoParamsWidth == width && videoParamsHeight == height) {
          return;
        }

        videoParamsWidth = width;
        videoParamsHeight = height;

        // Lumtub: the iOS layer takes the video's own size; nothing native
        // to resize.
        if (layerHandle != null) {
          rect.value = Rect.fromLTWH(0, 0, width.toDouble(), height.toDouble());
          if (!waitUntilFirstFrameRenderedCompleter.isCompleted) {
            waitUntilFirstFrameRenderedCompleter.complete();
          }
          return;
        }

        // Lumtub: a size set through [setSize] stays when the video changes.
        if (this.width != null && this.height != null) {
          return;
        }

        await _channel.invokeMethod(
          'VideoOutputManager.SetSize',
          {
            'handle': handle.toString(),
            'width': width.toString(),
            'height': height.toString(),
          },
        );
      }),
    );
  }

  /// {@macro native_video_controller}
  static Future<PlatformVideoController> create(
    Player player,
    VideoControllerConfiguration configuration,
  ) async {
    // Update [configuration] to have default values.
    configuration = configuration.copyWith(
      vo: configuration.vo ?? 'libmpv',
      hwdec: configuration.hwdec ?? 'auto',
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
    final controller = NativeVideoController._(
      player,
      configuration,
    );

    // Register [_dispose] for execution upon [Player.dispose].
    player.platform?.release.add(controller._dispose);

    // Store the [NativeVideoController] in the [_controllers].
    _controllers[handle] = controller;

    // Lumtub: on iOS libmpv's avfoundation video output hands its pictures
    // to the plugin's VideoSink (its address as --wid), which shows them in
    // an AVSampleBufferDisplayLayer: picture in picture takes that layer, and
    // VideoToolbox's frames go to it as they are. Subtitles are shown in a
    // layer above it, and drawn into the frames while picture in picture is
    // open.
    if (Platform.isIOS) {
      final address = await _channel.invokeMethod<int>(
        'Layer.Create',
        {'handle': handle.toString()},
      );
      controller.layerHandle = handle;
      IosVideoLayer.current = handle;
      await controller.setProperties(
        {
          'wid': address.toString(),
          'vo': 'avfoundation',
          'hwdec': configuration.hwdec!,
          'vid': 'auto',
        },
      );
      controller.id.value = 0;
      return controller;
    }

    // Lumtub: on macOS an HDR picture can move to a layer of its own
    // ([showLayer]); its view reports to this handle.
    // On Linux and Windows it can move to a surface under the window.
    if (Platform.isMacOS || Platform.isLinux || Platform.isWindows) {
      controller.directHandle = handle;
    }

    // Lumtub: on Windows only the Direct3D 11 interop is loaded unless
    // zero-copy DXVA2 is asked for. Loading every interop made a Direct3D 9
    // device too, which held up drawing the window.
    final zeroCopyDxva2 = configuration.hwdec!.split(',').map((e) => e.trim()).contains('dxva2');
    await controller.setProperties(
      {
        if (Platform.isWindows) 'gpu-hwdec-interop': zeroCopyDxva2 ? 'auto' : 'd3d11-egl',
        'vo': configuration.vo!,
        'hwdec': configuration.hwdec!,
        'vid': 'auto',
      },
    );

    // Wait until first texture ID is received.
    // We are not waiting on the native-side itself because it will block the UI thread.
    final completer = Completer<void>();
    void listener() {
      final value = controller.id.value;
      if (value != null) {
        debugPrint('NativeVideoController: Texture ID: $value');
        completer.complete();
      }
    }

    controller.id.addListener(listener);

    await _channel.invokeMethod(
      'VideoOutputManager.Create',
      {
        'handle': handle.toString(),
        'configuration': {
          'width': configuration.width.toString(),
          'height': configuration.height.toString(),
          'enableHardwareAcceleration':
              configuration.enableHardwareAcceleration,
        },
      },
    );

    await completer.future;
    controller.id.removeListener(listener);

    // Return the [VideoController].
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
  }) async {
    final handle = await player.handle;
    if (layerHandle != null) return;
    if (this.width == width && this.height == height) {
      // No need to resize if the requested size is same as the current size.
      return;
    }
    if (width != null && height != null) {
      this.width = width;
      this.height = height;
      await _channel.invokeMethod(
        'VideoOutputManager.SetSize',
        {
          'handle': handle.toString(),
          'width': width.toString(),
          'height': height.toString(),
        },
      );
    } else {
      this.width = null;
      this.height = null;
      await _channel.invokeMethod(
        'VideoOutputManager.SetSize',
        {
          'handle': handle.toString(),
          'width': videoParamsWidth?.toString() ?? 'null',
          'height': videoParamsHeight?.toString() ?? 'null',
        },
      );
    }
  }

  /// Lumtub: on macOS, the address of the player's HDR layer's sink, which
  /// libmpv's avfoundation video output takes as --wid; null until the
  /// layer is first shown.
  int? _layerAddress;
  bool _layerShown = false;

  /// Lumtub: on macOS, sends the picture to the player's HDR layer ([on]:
  /// libmpv's avfoundation output into an AVSampleBufferDisplayLayer,
  /// which macOS shows as HDR on a screen that can) or back to the OpenGL
  /// texture. The video track opens again, as the decoder hands its frames
  /// to the output it was opened for. False where there is no such layer.
  Future<bool> showLayer(bool on, {bool hdr = true}) =>
      lock.synchronized(() async {
        if (Platform.isWindows && (!hdr || (!on && _underWindow))) {
          return _showUnderWindow(on);
        }
        if (Platform.isLinux || Platform.isWindows) return _showSubsurface(on, hdr: hdr);
        if (!Platform.isMacOS) return !on;
        if (on == _layerShown) return true;
        final handle = await player.handle;
        if (on) {
          try {
            _layerAddress ??= await _channel.invokeMethod<int>(
              'Layer.Create',
              {'handle': handle.toString()},
            );
          } catch (_) {
            _layerAddress = null;
          }
          final address = _layerAddress;
          if (address == null || address == 0) return false;
          directHandle = handle;
        }
        String vid;
        try {
          vid = (await platform.getProperty('vid', waitForInitialization: false)).trim();
        } catch (_) {
          vid = 'auto';
        }
        final reopen = vid != 'no';
        if (reopen) await setProperty('vid', 'no');
        if (on) {
          await setProperty('wid', _layerAddress.toString());
          await setProperty('vo', 'avfoundation');
        } else {
          await setProperty('vo', configuration.vo!);
        }
        if (reopen) {
          await setProperty('vid', vid);
          await player.seek(player.state.position);
        }
        if (!on) {
          // The layer leaves its place under Flutter's view.
          await _channel.invokeMethod('Layer.Under', {'handle': handle.toString()});
        }
        // Flutter's view goes clear while a layer shows under it.
        try {
          await const MethodChannel('lumtub/window_frame').invokeMethod('setVideoHole', on);
        } catch (_) {}
        _layerShown = on;
        directSurface.value = on;
        PlatformVideoController.anyDirectSurface.value = on;
        return true;
      });

  /// Lumtub: on a Wayland desktop that takes HDR surfaces, mpv draws into
  /// a 10-bit subsurface under the window described as PQ BT.2020; on
  /// Windows with HDR on, into a 10-bit HDR10 swap chain in a
  /// DirectComposition visual under the window. On Wayland, [hdr] false
  /// draws a standard range picture into an 8-bit subsurface under the
  /// window without colour management. The view leaves the picture's box
  /// clear ([setSubsurfaceRect]); [on] false goes back to the texture.
  /// False where the system cannot.
  Future<bool> _showSubsurface(bool on, {bool hdr = true}) async {
    if (on == _layerShown) return true;
    final handle = await player.handle;
    final mapped = on ? hdr : _subsurfaceHdr;
    if (on && hdr) {
      // The picture is tone mapped for the screen's own peak.
      final peak = _subsurfacePeak;
      await setProperty('target-trc', 'pq');
      await setProperty('target-prim', 'bt.2020');
      if (peak >= 100) await setProperty('target-peak', peak.round().toString());
    }
    bool shown;
    try {
      shown = await _channel.invokeMethod<bool>(
              'VideoOutputManager.Direct', {'handle': handle.toString(), 'on': on, 'hdr': hdr}) ??
          false;
    } catch (_) {
      shown = false;
    }
    if (mapped && (!on || !shown)) {
      await setProperty('target-trc', 'auto');
      await setProperty('target-prim', 'auto');
      await setProperty('target-peak', 'auto');
    }
    if (on && !shown) return false;
    try {
      await const MethodChannel('lumtub/window_frame').invokeMethod('setVideoHole', on);
    } catch (_) {}
    _subsurfaceHdr = on && hdr;
    _layerShown = on;
    directSurface.value = on;
    PlatformVideoController.anyDirectSurface.value = on;
    return true;
  }

  /// Whether the subsurface shown now is the HDR one.
  bool _subsurfaceHdr = false;

  static double _subsurfacePeak = 0;

  /// Lumtub: on Windows, a standard range picture in a visual under the
  /// window (8-bit sRGB content in a 10-bit swap chain): Flutter then draws
  /// only when its own drawing changes, not for every video frame, and the
  /// window is not composited again for each one. [on] false goes back to
  /// the texture. While the picture's box moves, or more than one view
  /// shows it, the picture goes to the texture for a while
  /// ([reportBox]), as the visual follows the box a frame late.
  Future<bool> _showUnderWindow(bool on) async {
    if (on == _underWindow) return true;
    final handle = await player.handle;
    _settle?.cancel();
    if (on) {
      final box = _boxes.length == 1 ? _boxes.values.single : null;
      if (box != null) await _sendBox(handle, box);
    }
    bool shown;
    try {
      shown = await _channel.invokeMethod<bool>(
              'VideoOutputManager.Direct',
              {'handle': handle.toString(), 'on': on, 'hdr': false}) ??
          false;
    } catch (_) {
      shown = false;
    }
    if (on && !shown) return false;
    try {
      await const MethodChannel('lumtub/window_frame')
          .invokeMethod('setVideoHole', on);
    } catch (_) {}
    _underWindow = on;
    _layerShown = on;
    directSurface.value = on;
    PlatformVideoController.anyDirectSurface.value = on;
    return true;
  }

  bool _underWindow = false;

  /// Lumtub: whether a standard range picture is wanted under the window
  /// (Windows), whether or not it is moved aside to the texture now.
  bool get underWindow => _underWindow;

  /// Lumtub: where each view shows the picture (its box in the window,
  /// logical pixels), and how many of its parts are laid out.
  final _boxes = <Object, Rect>{};
  final _views = <Object, int>{};
  Timer? _settle;

  /// How long the box stays still before the picture goes under the
  /// window again.
  static const settleTime = Duration(milliseconds: 400);

  /// Lumtub: a view of this controller ([view], the same object for its
  /// texture and its clear box) shows the picture at [rect] after a frame.
  /// A box that moved, or a second view, moves the picture to the texture
  /// until it has kept still for [settleTime]: the visual under the window
  /// follows the box a frame late, which would leave a gap at its edges.
  void reportBox(Object view, Rect rect) {
    final before = _boxes[view];
    _boxes[view] = rect;
    if (_underWindow && (before == null || !_sameBox(before, rect))) {
      _boxChanged();
    }
  }

  /// Lumtub: a part of a view of this controller was laid out
  /// ([attached]) or left. A view that only swapped its texture for its
  /// clear box (or back) within a frame does not count as leaving.
  void viewAttached(Object view, bool attached) {
    _views[view] = (_views[view] ?? 0) + (attached ? 1 : -1);
    if (attached) return;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if ((_views[view] ?? 0) > 0) return;
      _views.remove(view);
      if (_boxes.remove(view) != null && _underWindow) _boxChanged();
    });
    SchedulerBinding.instance.scheduleFrame();
  }

  static bool _sameBox(Rect a, Rect b) =>
      (a.left - b.left).abs() < 0.5 &&
      (a.top - b.top).abs() < 0.5 &&
      (a.right - b.right).abs() < 0.5 &&
      (a.bottom - b.bottom).abs() < 0.5;

  void _boxChanged() {
    _settle?.cancel();
    if (directSurface.value) unawaited(_moveAside(true));
    _settle = Timer(settleTime, () {
      if (_underWindow && _boxes.length == 1) unawaited(_moveAside(false));
    });
  }

  /// Draws into the texture while the box moves ([aside]), keeping the
  /// visual for the way back, or under the window again.
  Future<void> _moveAside(bool aside) => lock.synchronized(() async {
        if (!_underWindow || directSurface.value != aside) return;
        if (!aside && _boxes.length != 1) return;
        final handle = await player.handle;
        if (!aside) await _sendBox(handle, _boxes.values.single);
        bool done;
        try {
          done = await _channel
                  .invokeMethod<bool>('VideoOutputManager.Direct', {
                'handle': handle.toString(),
                'on': !aside,
                'hdr': false,
                'keep': true,
              }) ??
              false;
        } catch (_) {
          done = false;
        }
        if (done && _underWindow) directSurface.value = !aside;
      });

  Future<void> _sendBox(int handle, Rect rect) =>
      _channel.invokeMethod('VideoOutputManager.DirectRect', {
        'handle': handle.toString(),
        'rect': Float64List.fromList(
            [rect.left, rect.top, rect.width, rect.height]),
      });

  /// Lumtub: where the picture's box is in the view, in logical pixels,
  /// while it shows on the subsurface.
  Future<void> setSubsurfaceRect(Rect rect) async {
    if (!(Platform.isLinux || Platform.isWindows || Platform.isMacOS) || !_layerShown) {
      debugPrint('media_kit: subsurface box $rect not sent (shown $_layerShown)');
      return;
    }
    final handle = await player.handle;
    if (Platform.isMacOS) {
      // The system video layer's place under Flutter's view.
      await _channel.invokeMethod('Layer.Under', {
        'handle': handle.toString(),
        'rect': [rect.left, rect.top, rect.width, rect.height],
      });
      return;
    }
    await _channel.invokeMethod('VideoOutputManager.DirectRect', {
      'handle': handle.toString(),
      'rect': Float64List.fromList([rect.left, rect.top, rect.width, rect.height]),
    });
  }

  /// Lumtub: how much brighter than standard white the Mac's screens or
  /// the iPhone's or iPad's screen can show (EDR headroom): above 1 where
  /// HDR can be shown; 1 elsewhere.
  static Future<double> edrHeadroom() async {
    if (Platform.isLinux || Platform.isWindows) {
      try {
        final answer =
            await _channel.invokeMapMethod<String, Object?>('VideoOutputManager.DirectHeadroom');
        _subsurfacePeak = (answer?['peak'] as num?)?.toDouble() ?? 0;
        return (answer?['headroom'] as num?)?.toDouble() ?? 1;
      } catch (_) {
        return 1;
      }
    }
    if (!Platform.isMacOS && !Platform.isIOS) return 1;
    try {
      return (await _channel.invokeMethod<num>('Layer.EdrHeadroom'))?.toDouble() ?? 1;
    } catch (_) {
      return 1;
    }
  }

  /// Lumtub: how much brighter than standard white the Mac's, iPhone's or
  /// iPad's screen shows now: above 1 while it shows HDR (EDR) content;
  /// null where the system does not say (iOS before 16).
  static Future<double?> edrNow() async {
    if (!Platform.isMacOS && !Platform.isIOS) return 1;
    try {
      final now = await _channel.invokeMethod<num>('Layer.EdrNow');
      return Platform.isMacOS ? now?.toDouble() ?? 1 : now?.toDouble();
    } catch (_) {
      return Platform.isMacOS ? 1 : null;
    }
  }

  /// Lumtub: whether the iPhone or iPad is in Low Power Mode, in which iOS
  /// shows HDR video in standard range; false elsewhere.
  static Future<bool> lowPower() async {
    if (!Platform.isIOS) return false;
    try {
      return await _channel.invokeMethod<bool>('Layer.LowPower') ?? false;
    } catch (_) {
      return false;
    }
  }

  /// Lumtub: the warm light's colour (0xAARRGGBB, white for none) for every
  /// HDR layer; Core Animation multiplies it over the picture.
  static Future<bool> setLayerWarmth(int argb) async {
    if (!Platform.isMacOS) return false;
    try {
      return await _channel.invokeMethod<bool>('Layer.WarmthAll', {'argb': argb}) ?? false;
    } catch (_) {
      return false;
    }
  }

  /// Lumtub: mirrors the picture in the HDR layer (mpv's hflip filter
  /// can't take VideoToolbox frames).
  Future<void> setLayerMirror(bool on) async {
    if (!Platform.isMacOS || _layerAddress == null) return;
    final handle = await player.handle;
    await _channel.invokeMethod('Layer.Mirror', {'handle': handle.toString(), 'on': on});
  }

  /// Lumtub: releases the video output while the [Player] lives on, so a
  /// new [VideoController] can make one on a new graphics device.
  Future<void> release() => _dispose();

  bool _disposed = false;

  /// Disposes the instance. Releases allocated resources back to the system.
  Future<void> _dispose() async {
    if (_disposed) return;
    _disposed = true;
    super.dispose();
    await videoParamsSubscription?.cancel();
    final handle = await player.handle;
    _controllers.remove(handle);
    _settle?.cancel();
    if (_layerShown) PlatformVideoController.anyDirectSurface.value = false;
    // Lumtub: the layer stays, as mpv holds its address.
    if (layerHandle != null) return;
    await _channel.invokeMethod(
      'VideoOutputManager.Dispose',
      {
        'handle': handle.toString(),
      },
    );
  }

  /// Currently created [NativeVideoController]s.
  /// This is used to notify about updated texture IDs & [Rect]s through [_channel].
  static final _controllers = HashMap<int, NativeVideoController>();

  /// [MethodChannel] for invoking platform specific native implementation.
  static final _channel =
      const MethodChannel('com.alexmercerind/media_kit_video')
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
                    _controllers[handle]?.rect.value = rect;
                    _controllers[handle]?.id.value = id;
                    // Notify about the first frame being rendered.
                    if (rect.width > 0 && rect.height > 0) {
                      final completer = _controllers[handle]
                          ?.waitUntilFirstFrameRenderedCompleter;
                      if (!(completer?.isCompleted ?? true)) {
                        completer?.complete();
                      }
                    }
                    break;
                  }
                case 'Layer.Pip':
                  {
                    IosVideoLayer.handleEvent(
                      call.arguments['handle'] as int,
                      call.arguments['event'] as String,
                      (call.arguments['seconds'] as num?)?.toDouble(),
                    );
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
