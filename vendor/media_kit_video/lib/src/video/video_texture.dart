/// This file is a part of media_kit (https://github.com/media-kit/media-kit).
///
/// Copyright © 2021 & onwards, Hitesh Kumar Saini <saini123hitesh@gmail.com>.
/// All rights reserved.
/// Use of this source code is governed by MIT license that can be found in the LICENSE file.
import 'dart:io';
import 'dart:async';
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter/services.dart';
import 'package:media_kit_video/media_kit_video_controls/media_kit_video_controls.dart';

import 'package:media_kit_video/src/subtitle/subtitle_view.dart';
import 'package:media_kit_video/src/video/video_obstruction.dart';
import 'package:media_kit_video/media_kit_video_controls/media_kit_video_controls.dart'
    as media_kit_video_controls;
import 'package:media_kit_video/src/utils/dispose_safe_notifer.dart';

import 'package:media_kit_video/src/utils/wakelock.dart';
import 'package:media_kit_video/src/video_view_parameters.dart';
import 'package:media_kit_video/src/video_controller/video_controller.dart';
import 'package:media_kit_video/src/video_controller/platform_video_controller.dart';
import 'package:media_kit_video/src/video_controller/native_video_controller/native_video_controller.dart';
import 'package:flutter/scheduler.dart';

/// {@template video}
///
/// Video
/// -----
/// [Video] widget is used to display video output.
///
/// Use [VideoController] to initialize & handle the video rendering.
///
/// **Example:**
///
/// ```dart
/// class MyScreen extends StatefulWidget {
///   const MyScreen({Key? key}) : super(key: key);
///   @override
///   State<MyScreen> createState() => MyScreenState();
/// }
///
/// class MyScreenState extends State<MyScreen> {
///   late final player = Player();
///   late final controller = VideoController(player);
///
///   @override
///   void initState() {
///     super.initState();
///     player.open(Media('https://user-images.githubusercontent.com/28951144/229373695-22f88f13-d18f-4288-9bf1-c3e078d83722.mp4'));
///   }
///
///   @override
///   void dispose() {
///     player.dispose();
///     super.dispose();
///   }
///
///   @override
///   Widget build(BuildContext context) {
///     return Scaffold(
///       body: Video(
///         controller: controller,
///       ),
///     );
///   }
/// }
/// ```
///
/// {@endtemplate}
class Video extends StatefulWidget {
  /// The [VideoController] reference to control this [Video] output.
  final VideoController controller;

  /// Width of this viewport.
  final double? width;

  /// Height of this viewport.
  final double? height;

  /// Fit of the viewport.
  final BoxFit fit;

  /// Background color to fill the video background.
  final Color fill;

  /// Alignment of the viewport.
  final Alignment alignment;

  /// Preferred aspect ratio of the viewport.
  final double? aspectRatio;

  /// Filter quality of the [Texture] widget displaying the video output.
  final FilterQuality filterQuality;

  /// Video controls builder.
  final VideoControlsBuilder? controls;

  /// Whether to acquire wake lock while playing the video.
  final bool wakelock;

  /// Whether to pause the video when application enters background mode.
  final bool pauseUponEnteringBackgroundMode;

  /// Whether to resume the video when application enters foreground mode.
  ///
  /// This attribute is only applicable if [pauseUponEnteringBackgroundMode] is `true`.
  ///
  final bool resumeUponEnteringForegroundMode;

  /// The configuration for subtitles e.g. [TextStyle] & padding etc.
  final SubtitleViewConfiguration subtitleViewConfiguration;

  /// The callback invoked when the [Video] enters fullscreen.
  final Future<void> Function() onEnterFullscreen;

  /// The callback invoked when the [Video] exits fullscreen.
  final Future<void> Function() onExitFullscreen;

  /// FocusNode for keyboard input.
  final FocusNode? focusNode;

  /// Lumtub: drawn over the picture and under the subtitles, such as a
  /// still while there is no picture.
  final Widget? still;

  /// {@macro video}
  const Video({
    super.key,
    required this.controller,
    this.width,
    this.height,
    this.fit = BoxFit.contain,
    this.fill = const Color(0xFF000000),
    this.alignment = Alignment.center,
    this.aspectRatio,
    this.filterQuality = FilterQuality.low,
    this.controls = media_kit_video_controls.AdaptiveVideoControls,
    this.wakelock = true,
    this.pauseUponEnteringBackgroundMode = true,
    this.resumeUponEnteringForegroundMode = false,
    this.subtitleViewConfiguration = const SubtitleViewConfiguration(),
    this.onEnterFullscreen = defaultEnterNativeFullscreen,
    this.onExitFullscreen = defaultExitNativeFullscreen,
    this.focusNode,
    this.still,
  });

  @override
  State<Video> createState() => VideoState();
}

class VideoState extends State<Video> with WidgetsBindingObserver {
  late final _contextNotifier = DisposeSafeNotifier<BuildContext?>(null);
  late ValueNotifier<VideoViewParameters> videoViewParametersNotifier;
  late bool _disposeNotifiers;
  final _subtitleViewKey = GlobalKey<SubtitleViewState>();
  final _wakelock = Wakelock();
  final _subscriptions = <StreamSubscription>[];
  late int? _width = widget.controller.player.state.width;
  late int? _height = widget.controller.player.state.height;
  late bool _visible = (_width ?? 0) > 0 && (_height ?? 0) > 0;

  bool _pauseDueToPauseUponEnteringBackgroundMode = false;
  // Public API:
  bool isFullscreen() {
    return media_kit_video_controls.isFullscreen(_contextNotifier.value!);
  }

  Future<void> enterFullscreen() {
    return media_kit_video_controls.enterFullscreen(_contextNotifier.value!);
  }

  Future<void> exitFullscreen() {
    return media_kit_video_controls.exitFullscreen(_contextNotifier.value!);
  }

  Future<void> toggleFullscreen() {
    return media_kit_video_controls.toggleFullscreen(_contextNotifier.value!);
  }

  /// Lumtub: takes the fullscreen view away without leaving native
  /// fullscreen or calling the exit callbacks, before this [Video] goes away
  /// under it. Returns whether a view was open.
  bool dropFullscreen() => media_kit_video_controls.dropFullscreen(this);

  void setSubtitleViewPadding(
    EdgeInsets padding, {
    Duration duration = const Duration(milliseconds: 100),
  }) {
    return _subtitleViewKey.currentState?.setPadding(
      padding,
      duration: duration,
    );
  }

  void update({
    double? width,
    double? height,
    BoxFit? fit,
    Color? fill,
    Alignment? alignment,
    double? aspectRatio,
    FilterQuality? filterQuality,
    VideoControlsBuilder? controls,
    SubtitleViewConfiguration? subtitleViewConfiguration,
    FocusNode? focusNode,
  }) {
    videoViewParametersNotifier.value =
        videoViewParametersNotifier.value.copyWith(
      width: width,
      height: height,
      fit: fit,
      fill: fill,
      alignment: alignment,
      aspectRatio: aspectRatio,
      filterQuality: filterQuality,
      controls: controls,
      subtitleViewConfiguration: subtitleViewConfiguration,
      focusNode: focusNode,
    );
  }

  @override
  void didChangeDependencies() {
    videoViewParametersNotifier =
        media_kit_video_controls.VideoStateInheritedWidget.maybeOf(
              context,
            )?.videoViewParametersNotifier ??
            ValueNotifier<VideoViewParameters>(
              VideoViewParameters(
                width: widget.width,
                height: widget.height,
                fit: widget.fit,
                fill: widget.fill,
                alignment: widget.alignment,
                aspectRatio: widget.aspectRatio,
                filterQuality: widget.filterQuality,
                controls: widget.controls,
                subtitleViewConfiguration: widget.subtitleViewConfiguration,
                focusNode: widget.focusNode,
              ),
            );
    _disposeNotifiers =
        media_kit_video_controls.VideoStateInheritedWidget.maybeOf(
              context,
            )?.disposeNotifiers ??
            true;
    super.didChangeDependencies();
  }

  @override
  void didUpdateWidget(Video oldWidget) {
    super.didUpdateWidget(oldWidget);

    final currentParams = videoViewParametersNotifier.value;

    final newParams = currentParams.copyWith(
      width:
          widget.width != oldWidget.width ? widget.width : currentParams.width,
      height: widget.height != oldWidget.height
          ? widget.height
          : currentParams.height,
      fit: widget.fit != oldWidget.fit ? widget.fit : currentParams.fit,
      fill: widget.fill != oldWidget.fill ? widget.fill : currentParams.fill,
      alignment: widget.alignment != oldWidget.alignment
          ? widget.alignment
          : currentParams.alignment,
      aspectRatio: widget.aspectRatio != oldWidget.aspectRatio
          ? widget.aspectRatio
          : currentParams.aspectRatio,
      filterQuality: widget.filterQuality != oldWidget.filterQuality
          ? widget.filterQuality
          : currentParams.filterQuality,
      controls: widget.controls != oldWidget.controls
          ? widget.controls
          : currentParams.controls,
      subtitleViewConfiguration: widget.subtitleViewConfiguration !=
              oldWidget.subtitleViewConfiguration
          ? widget.subtitleViewConfiguration
          : currentParams.subtitleViewConfiguration,
      focusNode: widget.focusNode != oldWidget.focusNode
          ? widget.focusNode
          : currentParams.focusNode,
    );

    if (newParams != currentParams) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        videoViewParametersNotifier.value = newParams;
      });
    }
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (widget.pauseUponEnteringBackgroundMode) {
      if ([
        AppLifecycleState.paused,
        AppLifecycleState.detached,
      ].contains(state)) {
        if (widget.controller.player.state.playing) {
          _pauseDueToPauseUponEnteringBackgroundMode = true;
          widget.controller.player.pause();
        }
      } else {
        if (widget.resumeUponEnteringForegroundMode &&
            _pauseDueToPauseUponEnteringBackgroundMode) {
          _pauseDueToPauseUponEnteringBackgroundMode = false;
          widget.controller.player.play();
        }
      }
    }
    super.didChangeAppLifecycleState(state);
  }

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    // --------------------------------------------------
    // Do not show the video frame until width & height are available.
    // Since [ValueNotifier<Rect?>] inside [VideoController] only gets updated by the render loop (i.e. it will not fire when video's width & height are not available etc.), it's important to handle this separately here.
    _subscriptions.addAll(
      [
        widget.controller.player.stream.width.listen(
          (value) {
            _width = value;
            final visible = (_width ?? 0) > 0 && (_height ?? 0) > 0;
            if (_visible != visible) {
              setState(() {
                _visible = visible;
              });
            }
          },
        ),
        widget.controller.player.stream.height.listen(
          (value) {
            _height = value;
            final visible = (_width ?? 0) > 0 && (_height ?? 0) > 0;
            if (_visible != visible) {
              setState(() {
                _visible = visible;
              });
            }
          },
        ),
      ],
    );
    // --------------------------------------------------
    if (widget.wakelock) {
      if (widget.controller.player.state.playing) {
        _wakelock.enable();
      }
      _subscriptions.add(
        widget.controller.player.stream.playing.listen(
          (value) {
            if (value) {
              _wakelock.enable();
            } else {
              _wakelock.disable();
            }
          },
        ),
      );
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _wakelock.disable();
    for (final subscription in _subscriptions) {
      subscription.cancel();
    }
    if (_disposeNotifiers) {
      videoViewParametersNotifier.dispose();
      _contextNotifier.dispose();
      VideoStateInheritedWidgetContextNotifierState.fallback.remove(this);
    }

    super.dispose();
  }

  void refreshView() {}

  @override
  Widget build(BuildContext context) {
    return media_kit_video_controls.VideoStateInheritedWidget(
      state: this as dynamic,
      contextNotifier: _contextNotifier,
      videoViewParametersNotifier: videoViewParametersNotifier,
      child: ValueListenableBuilder<VideoViewParameters>(
        valueListenable: videoViewParametersNotifier,
        builder: (context, videoViewParameters, _) {
          return Container(
            clipBehavior: Clip.none,
            width: videoViewParameters.width,
            height: videoViewParameters.height,
            color: videoViewParameters.fill,
            child: Stack(
              fit: StackFit.expand,
              children: [
                // Lumtub: the picture and its subtitles move out from under
                // a side panel open over the player; the controls stay.
                Positioned.fill(
                  child: VideoObstructionAvoider(
                    child: Stack(
                      fit: StackFit.expand,
                      children: [
                ClipRect(
                  child: ValueListenableBuilder<PlatformVideoController?>(
                    valueListenable: widget.controller.notifier,
                    // Lumtub: on iOS a fitted picture's layer takes the
                    // whole view and fits the picture in itself, so the
                    // subtitles shown over it can use the bars beside a
                    // picture of another shape (a portrait video's).
                    builder: (context, notifier, fitted) => notifier
                                    ?.layerHandle !=
                                null &&
                            videoViewParameters.fit == BoxFit.contain
                        ? _FillingLayer(
                            notifier: notifier!,
                            visible: _visible,
                            fill: videoViewParameters.fill,
                          )
                        // Lumtub: on Android the picture can go to a
                        // SurfaceView instead of the texture.
                        : notifier != null && notifier.directHandle != null
                            ? ValueListenableBuilder<bool>(
                                valueListenable: notifier.directSurface,
                                builder: (context, direct, _) => direct
                                    ? _DirectSurface(
                                        notifier: notifier,
                                        parameters: videoViewParameters,
                                        visible: _visible,
                                        view: this,
                                      )
                                    : fitted!,
                              )
                            : fitted!,
                    child: FittedBox(
                    fit: videoViewParameters.fit,
                    alignment: videoViewParameters.alignment,
                    child: ValueListenableBuilder<PlatformVideoController?>(
                      valueListenable: widget.controller.notifier,
                      builder: (context, notifier, _) => notifier == null
                          ? const SizedBox.shrink()
                          : ValueListenableBuilder<int?>(
                              valueListenable: notifier.id,
                              builder: (context, id, _) {
                                return ValueListenableBuilder<Rect?>(
                                  valueListenable: notifier.rect,
                                  builder: (context, rect, _) {
                                    if (id != null &&
                                        rect != null &&
                                        _visible) {
                                      return SizedBox(
                                        // Apply aspect ratio if provided.
                                        // Lumtub: 0 is the texture's own
                                        // shape too.
                                        width: (videoViewParameters
                                                        .aspectRatio ??
                                                    0) <=
                                                0
                                            ? rect.width
                                                : rect.height *
                                                    videoViewParameters
                                                        .aspectRatio!,
                                        height: rect.height,
                                        child: Stack(
                                          children: [
                                            const SizedBox(),
                                            Positioned.fill(
                                              // Lumtub: on iOS the picture
                                              // is a layer in a platform
                                              // view (IosVideoLayer).
                                              child: notifier.layerHandle !=
                                                      null
                                                  ? UiKitView(
                                                      viewType:
                                                          'com.alexmercerind/media_kit_video/layer',
                                                      creationParams: {
                                                        'handle': notifier
                                                            .layerHandle,
                                                      },
                                                      creationParamsCodec:
                                                          const StandardMessageCodec(),
                                                      hitTestBehavior:
                                                          PlatformViewHitTestBehavior
                                                              .transparent,
                                                    )
                                                  // Lumtub: where the
                                                  // picture is, for the
                                                  // way back under the
                                                  // window (Windows).
                                                  : notifier is NativeVideoController &&
                                                          Platform.isWindows
                                                      ? _BoxReport(
                                                          controller: notifier,
                                                          view: this,
                                                          child: Texture(
                                                            textureId: id,
                                                            filterQuality:
                                                                videoViewParameters
                                                                    .filterQuality,
                                                          ),
                                                        )
                                                      : Texture(
                                                          textureId: id,
                                                          filterQuality:
                                                              videoViewParameters
                                                                  .filterQuality,
                                                        ),
                                            ),
                                            // Keep the |Texture| hidden before the first frame renders. In native implementation, if no default frame size is passed (through VideoController), a starting 1 pixel sized texture/surface is created to initialize the render context & check for H/W support.
                                            // This is then resized based on the video dimensions & accordingly texture ID, texture, EGLDisplay, EGLSurface etc. (depending upon platform) are also changed. Just don't show that 1 pixel texture to the UI.
                                            // NOTE: Unmounting |Texture| causes the |MarkTextureFrameAvailable| to not do anything on GNU/Linux.
                                            if (rect.width <= 1.0 &&
                                                rect.height <= 1.0)
                                              Positioned.fill(
                                                child: Container(
                                                  color:
                                                      videoViewParameters.fill,
                                                ),
                                              ),
                                          ],
                                        ),
                                      );
                                    }
                                    return const SizedBox.shrink();
                                  },
                                );
                              },
                            ),
                    ),
                  ),
                  ),
                ),
                if (widget.still != null) Positioned.fill(child: widget.still!),
                // Lumtub: the configuration alone says whether this view
                // draws, as libass can be switched while the player runs.
                if (videoViewParameters.subtitleViewConfiguration.visible ||
                    videoViewParameters.subtitleViewConfiguration.ghost)
                  Positioned.fill(
                    child: SubtitleView(
                      controller: widget.controller,
                      key: _subtitleViewKey,
                      configuration:
                          videoViewParameters.subtitleViewConfiguration,
                    ),
                  ),
                      ],
                    ),
                  ),
                ),
                if (videoViewParameters.controls != null)
                  Positioned.fill(
                    child: videoViewParameters.controls!.call(this),
                  ),
                // Lumtub: words in the main line a tap looks up, above
                // the controls.
                if (videoViewParameters.subtitleViewConfiguration.onMainTap != null &&
                    videoViewParameters.subtitleViewConfiguration.visible &&
                    !videoViewParameters.subtitleViewConfiguration.ghost)
                  Positioned.fill(
                    child: MainLineTapArea(
                      configuration:
                          videoViewParameters.subtitleViewConfiguration,
                    ),
                  ),
                // Lumtub: a blurred secondary subtitle shows when the
                // pointer is over it or it is tapped, over the controls.
                if (videoViewParameters
                        .subtitleViewConfiguration.blurSecondary &&
                    (videoViewParameters.subtitleViewConfiguration.visible ||
                        videoViewParameters.subtitleViewConfiguration.ghost))
                  Positioned.fill(
                    child: SecondaryRevealArea(
                      rect: () =>
                          _subtitleViewKey.currentState?.secondaryRect(),
                      configuration:
                          videoViewParameters.subtitleViewConfiguration,
                    ),
                  ),
              ],
            ),
          );
        },
      ),
    );
  }
}

typedef VideoControlsBuilder = Widget Function(VideoState state);

// --------------------------------------------------

/// Makes the native window enter fullscreen.
Future<void> defaultEnterNativeFullscreen() async {
  try {
    if (Platform.isAndroid || Platform.isIOS) {
      await Future.wait(
        [
          SystemChrome.setEnabledSystemUIMode(
            SystemUiMode.immersiveSticky,
            overlays: [],
          ),
          SystemChrome.setPreferredOrientations(
            [
              DeviceOrientation.landscapeLeft,
              DeviceOrientation.landscapeRight,
            ],
          ),
        ],
      );
    } else if (Platform.isMacOS || Platform.isWindows || Platform.isLinux) {
      await const MethodChannel('com.alexmercerind/media_kit_video')
          .invokeMethod(
        'Utils.EnterNativeFullscreen',
      );
    }
  } catch (exception, stacktrace) {
    debugPrint(exception.toString());
    debugPrint(stacktrace.toString());
  }
}

/// Makes the native window exit fullscreen.
Future<void> defaultExitNativeFullscreen() async {
  try {
    if (Platform.isAndroid || Platform.isIOS) {
      await Future.wait(
        [
          SystemChrome.setEnabledSystemUIMode(
            SystemUiMode.manual,
            overlays: SystemUiOverlay.values,
          ),
          SystemChrome.setPreferredOrientations(
            [],
          ),
        ],
      );
    } else if (Platform.isMacOS || Platform.isWindows || Platform.isLinux) {
      await const MethodChannel('com.alexmercerind/media_kit_video')
          .invokeMethod(
        'Utils.ExitNativeFullscreen',
      );
    }
  } catch (exception, stacktrace) {
    debugPrint(exception.toString());
    debugPrint(stacktrace.toString());
  }
}
// --------------------------------------------------

/// Lumtub: the iOS player's layer filling the whole view; its display layer
/// fits the picture in itself (resizeAspect).
class _FillingLayer extends StatelessWidget {
  const _FillingLayer({required this.notifier, required this.visible, required this.fill});

  final PlatformVideoController notifier;
  final bool visible;
  final Color fill;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder<int?>(
        valueListenable: notifier.id,
        builder: (context, id, _) => ValueListenableBuilder<Rect?>(
          valueListenable: notifier.rect,
          builder: (context, rect, _) {
            if (id == null || rect == null || !visible) return const SizedBox.shrink();
            // Nothing to show before the first picture's size is known.
            if (rect.width <= 1.0 && rect.height <= 1.0) return ColoredBox(color: fill);
            return UiKitView(
              viewType: 'com.alexmercerind/media_kit_video/layer',
              creationParams: {'handle': notifier.layerHandle},
              creationParamsCodec: const StandardMessageCodec(),
              hitTestBehavior: PlatformViewHitTestBehavior.transparent,
            );
          },
        ),
      );
}

/// Lumtub: the Android SurfaceView MediaCodec decodes the picture into
/// (AndroidVideoController.showDirectSurface), laid out as the texture
/// would be. A hybrid composition view: Android composites the surface
/// itself, as HDR on an HDR screen, with Flutter's drawing above it.
class _DirectSurface extends StatelessWidget {
  const _DirectSurface(
      {required this.notifier,
      required this.parameters,
      required this.visible,
      required this.view});

  static const viewType = 'com.alexmercerind/media_kit_video/direct_surface';

  final PlatformVideoController notifier;
  final VideoViewParameters parameters;
  final bool visible;

  /// The [Video] showing it, the same for its texture ([_BoxReport]).
  final Object view;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder<Rect?>(
        valueListenable: notifier.rect,
        builder: (context, rect, _) {
          if (rect == null || !visible) {
            debugPrint('media_kit: direct view empty (rect $rect, visible $visible)');
            return const SizedBox.shrink();
          }
          if (rect.width <= 1.0 && rect.height <= 1.0) return ColoredBox(color: parameters.fill);
          // macOS: the player's HDR layer fills the view and fits the
          // picture in itself (resizeAspect), as on iOS.
          // Linux and Windows: mpv draws into a surface under the window;
          // the view leaves the box clear and tells where it is.
          final native = notifier;
          // Windows, a standard range picture: the clear box is the
          // picture's own, laid out as the texture is, and mpv fills it.
          final underWindow = Platform.isWindows &&
              native is NativeVideoController &&
              native.underWindow;
          if ((Platform.isLinux || Platform.isWindows) &&
              native is NativeVideoController &&
              !underWindow) {
            debugPrint('media_kit: subsurface hole for $rect');
            return _SubsurfaceHole(controller: native);
          }
          if (Platform.isMacOS) {
            return AppKitView(
              key: ValueKey(notifier.directHandle),
              viewType: 'com.alexmercerind/media_kit_video/layer',
              creationParams: {'handle': notifier.directHandle},
              creationParamsCodec: const StandardMessageCodec(),
              hitTestBehavior: PlatformViewHitTestBehavior.transparent,
            );
          }
          final aspect = parameters.aspectRatio ?? 0;
          final picture = Size(aspect <= 0 ? rect.width : rect.height * aspect, rect.height);
          return LayoutBuilder(builder: (context, constraints) {
            final box = constraints.biggest;
            if (!box.isFinite || box.isEmpty) return const SizedBox.shrink();
            final sizes = applyBoxFit(parameters.fit, picture, box);
            if (sizes.source.isEmpty) return const SizedBox.shrink();
            final size = Size(
              picture.width * sizes.destination.width / sizes.source.width,
              picture.height * sizes.destination.height / sizes.source.height,
            );
            if (underWindow) {
              return OverflowBox(
                alignment: parameters.alignment,
                minWidth: size.width,
                maxWidth: size.width,
                minHeight: size.height,
                maxHeight: size.height,
                child: _SubsurfaceHole(
                    controller: native, view: view),
              );
            }
            return OverflowBox(
              alignment: parameters.alignment,
              minWidth: size.width,
              maxWidth: size.width,
              minHeight: size.height,
              maxHeight: size.height,
              child: PlatformViewLink(
                key: ValueKey(notifier.directHandle),
                viewType: viewType,
                surfaceFactory: (context, controller) => AndroidViewSurface(
                  controller: controller as AndroidViewController,
                  gestureRecognizers: const {},
                  hitTestBehavior: PlatformViewHitTestBehavior.transparent,
                ),
                onCreatePlatformView: (params) {
                  final controller = PlatformViewsService.initExpensiveAndroidView(
                    id: params.id,
                    viewType: viewType,
                    layoutDirection: TextDirection.ltr,
                    creationParams: {'handle': notifier.directHandle},
                    creationParamsCodec: const StandardMessageCodec(),
                  )..addOnPlatformViewCreatedListener(params.onPlatformViewCreated);
                  unawaited(controller.create());
                  return controller;
                },
              ),
            );
          });
        },
      );
}

/// Lumtub: the box an HDR picture under the window (a Wayland subsurface,
/// a DirectComposition visual on Windows) shows through:
/// painted clear, so neither Flutter's drawing nor the window's background
/// covers the subsurface under them, and sent to the plugin whenever it
/// moves (checked every frame, as a moved ancestor does not repaint it).
class _SubsurfaceHole extends LeafRenderObjectWidget {
  const _SubsurfaceHole({required this.controller, this.view});

  final NativeVideoController controller;

  /// Set for a standard range picture under the window on Windows: the
  /// [Video] showing it, told to [NativeVideoController.reportBox].
  final Object? view;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderSubsurfaceHole(controller, view);

  @override
  void updateRenderObject(BuildContext context, _RenderSubsurfaceHole renderObject) {
    renderObject.controller = controller;
  }
}

class _RenderSubsurfaceHole extends RenderBox {
  _RenderSubsurfaceHole(this.controller, this.view);

  NativeVideoController controller;
  final Object? view;
  Rect? _sent;

  static final _shown = <_RenderSubsurfaceHole>{};
  static bool _watching = false;

  static void _afterFrame(Duration _) {
    for (final hole in _shown.toList()) {
      hole._report();
    }
  }

  void _report() {
    if (!attached || !hasSize) return;
    final rect = MatrixUtils.transformRect(getTransformTo(null), Offset.zero & size);
    final view = this.view;
    if (view != null) controller.reportBox(view, rect);
    if (rect == _sent) return;
    if (_sent == null) debugPrint('media_kit: subsurface box $rect');
    _sent = rect;
    unawaited(controller.setSubsurfaceRect(rect));
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    final view = this.view;
    if (view != null) controller.viewAttached(view, true);
    _shown.add(this);
    if (!_watching) {
      _watching = true;
      SchedulerBinding.instance.addPersistentFrameCallback((_) {
        if (_shown.isNotEmpty) SchedulerBinding.instance.addPostFrameCallback(_afterFrame);
      });
    }
  }

  @override
  void detach() {
    _shown.remove(this);
    _sent = null;
    final view = this.view;
    if (view != null) controller.viewAttached(view, false);
    super.detach();
  }

  @override
  bool get sizedByParent => true;

  @override
  Size computeDryLayout(BoxConstraints constraints) => constraints.biggest;

  @override
  void paint(PaintingContext context, Offset offset) {
    context.canvas.drawRect(offset & size, Paint()..blendMode = BlendMode.clear);
  }
}

/// Lumtub: on Windows, tells the controller where the texture shows the
/// picture after every frame ([NativeVideoController.reportBox]), so a
/// standard range picture goes back under the window once its box keeps
/// still.
class _BoxReport extends SingleChildRenderObjectWidget {
  const _BoxReport(
      {required this.controller, required this.view, required super.child});

  final NativeVideoController controller;
  final Object view;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderBoxReport(controller, view);
}

class _RenderBoxReport extends RenderProxyBox {
  _RenderBoxReport(this.controller, this.view);

  final NativeVideoController controller;
  final Object view;

  static final _shown = <_RenderBoxReport>{};
  static bool _watching = false;

  static void _afterFrame(Duration _) {
    for (final report in _shown.toList()) {
      if (!report.attached || !report.hasSize) continue;
      report.controller.reportBox(
          report.view,
          MatrixUtils.transformRect(
              report.getTransformTo(null), Offset.zero & report.size));
    }
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    controller.viewAttached(view, true);
    _shown.add(this);
    if (!_watching) {
      _watching = true;
      SchedulerBinding.instance.addPersistentFrameCallback((_) {
        if (_shown.isNotEmpty) {
          SchedulerBinding.instance.addPostFrameCallback(_afterFrame);
        }
      });
    }
  }

  @override
  void detach() {
    _shown.remove(this);
    controller.viewAttached(view, false);
    super.detach();
  }
}
