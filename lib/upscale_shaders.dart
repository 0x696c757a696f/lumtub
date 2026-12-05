import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart' show rootBundle;

import 'app_log.dart';
import 'device.dart';
import 'player_settings.dart';

/// 画质增强: mpv user shaders (assets/shaders) that rebuild detail when a
/// picture is drawn larger than it is. Each one only runs when the player
/// is at least 1.2 to 1.4 times the picture's size, so a 1080p video on a
/// 1080p screen costs nothing extra.
///
/// libmpv reads shaders from files, and on Android the assets are inside
/// the package, so the chosen one is copied to the data folder first
/// ([prepare]); [option] is empty until it is there.
abstract final class UpscaleShaders {
  static Directory? _folder;
  static final _ready = <Upscaling>{};
  static final _descriptions = <String>{};

  /// The passes the prepared shaders name in their `//!DESC` lines. mpv's
  /// gpu renderer reports a pass as `user shader: <name>`, gpu-next by the
  /// bare name, so the names tell its passes from the renderer's own.
  static Set<String> get descriptions => _descriptions;

  /// The asset files of [tier], in the order mpv runs them.
  static List<String> files(Upscaling tier) => switch (tier) {
        Upscaling.off => const [],
        Upscaling.light => const ['ravu-lite-ar-r3.glsl'],
        Upscaling.strong => const ['FSRCNNX_x2_8-0-4-1.glsl'],
        Upscaling.anime => const ['anime4k-a.glsl'],
      };

  /// The tiers this device offers. iOS draws the picture with
  /// AVFoundation, where mpv's shaders do not run; a TV box's GPU has no
  /// room for them; a phone or tablet gets the light one only.
  static List<Upscaling> get offered {
    if (Platform.isIOS || Device.tv) return const [Upscaling.off];
    if (Platform.isAndroid) return const [Upscaling.off, Upscaling.light];
    return Upscaling.values;
  }

  /// [tier], or off where this device does not offer it.
  static Upscaling usable(Upscaling tier) => offered.contains(tier) ? tier : Upscaling.off;

  /// Copies [tier]'s shaders into [data]/upscale unless they are there
  /// already. Failing leaves the picture as it is.
  static Future<void> prepare(Directory? data, Upscaling tier) async {
    tier = usable(tier);
    if (data != null) _folder = Directory('${data.path}${Platform.pathSeparator}upscale');
    final folder = _folder;
    if (tier == Upscaling.off || folder == null || _ready.contains(tier)) return;
    try {
      await folder.create(recursive: true);
      for (final name in files(tier)) {
        final bytes = (await rootBundle.load('assets/shaders/$name')).buffer.asUint8List();
        for (final line in const LineSplitter().convert(latin1.decode(bytes))) {
          if (line.startsWith('//!DESC ')) _descriptions.add(line.substring(8).trim());
        }
        final file = File('${folder.path}${Platform.pathSeparator}$name');
        if (await file.exists() && await file.length() == bytes.length) continue;
        final part = File('${file.path}.part');
        await part.writeAsBytes(bytes, flush: true);
        await part.rename(file.path);
      }
      _ready.add(tier);
    } catch (e) {
      logWarn('Could not set up the upscaling shaders: $e');
    }
  }

  /// mpv's `glsl-shaders` for [tier]: the files joined with the system's
  /// path separator, or empty.
  static String option(Upscaling tier) {
    tier = usable(tier);
    final folder = _folder;
    if (folder == null || !_ready.contains(tier)) return '';
    return [for (final name in files(tier)) '${folder.path}${Platform.pathSeparator}$name']
        .join(Platform.isWindows ? ';' : ':');
  }
}

/// The 画质增强 shaders among the passes in mpv's `vo-passes` [json], by
/// the [names] in their `//!DESC` lines. The gpu renderer describes such a
/// pass as `user shader: <name> (<plane>)`, gpu-next as the name alone or
/// joined with other steps of the same pass.
Set<String> shaderPasses(String json, Set<String> names) {
  final found = <String>{};
  final Object? data;
  try {
    data = jsonDecode(json);
  } on FormatException {
    return found;
  }
  if (data is! Map) return found;
  for (final list in data.values) {
    if (list is! List) continue;
    for (final pass in list) {
      final desc = pass is Map ? pass['desc'] : null;
      if (desc is! String) continue;
      for (final name in names) {
        if (desc.contains(name)) found.add(name);
      }
    }
  }
  return found;
}
