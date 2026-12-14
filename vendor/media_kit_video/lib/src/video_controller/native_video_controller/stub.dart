/// This file is a part of media_kit (https://github.com/media-kit/media-kit).
///
/// Copyright © 2021 & onwards, Hitesh Kumar Saini <saini123hitesh@gmail.com>.
/// All rights reserved.
/// Use of this source code is governed by MIT license that can be found in the LICENSE file.
import 'dart:ui' show Rect;

import 'package:media_kit/media_kit.dart';

import 'package:media_kit_video/src/video_controller/platform_video_controller.dart';

// Stub declaration for avoiding compilation errors on Dart JS using conditional imports.

class NativeVideoController extends PlatformVideoController {
  static const bool supported = false;

  NativeVideoController._(
    super.player,
    super.configuration,
  );

  static Future<PlatformVideoController> create(
    Player player,
    VideoControllerConfiguration configuration,
  ) =>
      throw UnimplementedError();

  @override
  Future<void> setSize({int? width, int? height}) => throw UnimplementedError();

  Future<void> release() => throw UnimplementedError();

  Future<bool> showLayer(bool on, {bool hdr = true}) async => !on;
  Future<void> setLayerMirror(bool on) async {}
  Future<void> setSubsurfaceRect(Rect rect) async {}
  static Future<double> edrHeadroom() async => 1;
  static Future<double?> edrNow() async => 1;
  static Future<bool> lowPower() async => false;
  static Future<bool> setLayerWarmth(int argb) async => false;
}
