/// This file is a part of media_kit (https://github.com/media-kit/media-kit).
///
/// Copyright © 2021 & onwards, Hitesh Kumar Saini <saini123hitesh@gmail.com>.
/// All rights reserved.
/// Use of this source code is governed by MIT license that can be found in the LICENSE file.
import 'package:material_ui/material_ui.dart';
import 'package:synchronized/synchronized.dart';
import 'package:media_kit_video/media_kit_video.dart';

import 'package:media_kit_video/media_kit_video_controls/src/controls/methods/video_state.dart';

import 'package:media_kit_video/media_kit_video_controls/src/controls/widgets/video_controls_theme_data_injector.dart';

/// Whether a [Video] present in the current [BuildContext] is in fullscreen or not.
bool isFullscreen(BuildContext context) =>
    FullscreenInheritedWidget.maybeOf(context) != null;

/// Lumtub: how long the fullscreen view takes to come in and go; zero cuts
/// straight to it. Read as the view opens.
Duration Function() fullscreenTransition = () => Duration.zero;

/// Makes the [Video] present in the current [BuildContext] enter fullscreen.
Future<void> enterFullscreen(BuildContext context) {
  return lock.synchronized(() async {
    if (!isFullscreen(context)) {
      if (context.mounted) {
        final stateValue = state(context);
        // Lumtub: two asks in a row (turning the phone, 自动全屏) both read
        // the page's context before the first view opened.
        if (_routes[stateValue]?.isActive ?? false) return;
        final contextNotifierValue = contextNotifier(context);
        final videoViewParametersNotifierValue =
            videoViewParametersNotifier(context);
        final controllerValue = controller(context);
        final route = PageRouteBuilder<void>(
            pageBuilder: (_, __, ___) => Material(
              child: VideoControlsThemeDataInjector(
                // NOTE: Make various *VideoControlsThemeData from the parent context available in the fullscreen context.
                context: context,
                child: VideoStateInheritedWidget(
                  state: stateValue,
                  contextNotifier: contextNotifierValue,
                  videoViewParametersNotifier: videoViewParametersNotifierValue,
                  disposeNotifiers: false,
                  child: FullscreenInheritedWidget(
                    parent: stateValue,
                    // Another [VideoStateInheritedWidget] inside [FullscreenInheritedWidget] is important to notify about the fullscreen [BuildContext].
                    child: VideoStateInheritedWidget(
                      state: stateValue,
                      contextNotifier: contextNotifierValue,
                      videoViewParametersNotifier:
                          videoViewParametersNotifierValue,
                      disposeNotifiers: false,
                      child: Video(
                        controller: controllerValue,
                        // Do not restrict the video's width & height in fullscreen mode:
                        width: null,
                        height: null,
                        fit: videoViewParametersNotifierValue.value.fit,
                        fill: videoViewParametersNotifierValue.value.fill,
                        alignment:
                            videoViewParametersNotifierValue.value.alignment,
                        aspectRatio:
                            videoViewParametersNotifierValue.value.aspectRatio,
                        filterQuality: videoViewParametersNotifierValue
                            .value.filterQuality,
                        controls:
                            videoViewParametersNotifierValue.value.controls,
                        // Do not acquire or modify existing wakelock in fullscreen mode:
                        wakelock: false,
                        pauseUponEnteringBackgroundMode:
                            stateValue.widget.pauseUponEnteringBackgroundMode,
                        resumeUponEnteringForegroundMode:
                            stateValue.widget.resumeUponEnteringForegroundMode,
                        subtitleViewConfiguration:
                            videoViewParametersNotifierValue
                                .value.subtitleViewConfiguration,
                        focusNode:
                            videoViewParametersNotifierValue.value.focusNode,
                        onEnterFullscreen: stateValue.widget.onEnterFullscreen,
                        onExitFullscreen: stateValue.widget.onExitFullscreen,
                        still: stateValue.widget.still,
                      ),
                    ),
                  ),
                ),
              ),
            ),
            // Lumtub: fades in while growing to the window, when asked.
            transitionDuration: fullscreenTransition(),
            reverseTransitionDuration: fullscreenTransition(),
            transitionsBuilder: (_, animation, __, child) {
              final curved = CurvedAnimation(
                parent: animation,
                curve: const Cubic(0.22, 1, 0.36, 1),
                reverseCurve: Curves.easeInCubic,
              );
              return FadeTransition(
                opacity: curved,
                child: ScaleTransition(
                  scale: Tween(begin: 0.94, end: 1.0).animate(curved),
                  child: child,
                ),
              );
            },
          );
        _routes[stateValue] = route;
        Navigator.of(context, rootNavigator: true).push(route);
        await onEnterFullscreen(context)?.call();
      }
    }
  });
}

/// Makes the [Video] present in the current [BuildContext] exit fullscreen.
Future<void> exitFullscreen(BuildContext context) {
  return lock.synchronized(() async {
    if (isFullscreen(context)) {
      if (context.mounted) {
        // Lumtub: only the view this context is in, and only while it is
        // still there. Turning a phone upright reports its new size and then
        // its new safe area, so the page asks twice before the first exit
        // has run; the second ask used to pop whatever was on top by then,
        // the page under the view, which went back a page.
        // Looked up, not depended on: a dependency would build the view
        // again as its route changes on the way out.
        // The view's own [Video] (and its controls) asks with a state of
        // its own: the route is kept under the state that opened it.
        final opener = context
                .getInheritedWidgetOfExactType<FullscreenInheritedWidget>()
                ?.parent ??
            state(context);
        final route = _routes[opener];
        final navigator = route?.navigator;
        if (route == null || navigator == null || !route.isActive) return;
        if (!route.isCurrent) navigator.popUntil((other) => other == route);
        await navigator.maybePop();
        // It is known that this [context] will have a [FullscreenInheritedWidget] above it.
        if (context.mounted) {
          final parent = FullscreenInheritedWidget.of(context).parent;
          // Lumtub: the page that opened the view may be gone by now.
          if (parent.mounted) parent.refreshView();
        }
      }
      // [exitNativeFullscreen] is moved to [WillPopScope] in [FullscreenInheritedWidget].
      // This is because [exitNativeFullscreen] needs to be called when the user presses the back button.
    }
  });
}

/// Lumtub: the fullscreen route each [VideoState] opened.
final _routes = Expando<Route<void>>();

/// Lumtub: takes the fullscreen view of [state] away without leaving native
/// fullscreen and without its exit callbacks, for when the page holding
/// [state] goes away while the view is open (picture in picture shows the
/// video alone). A view left open would outlive its [Video] and call back
/// into a page that is gone. Returns whether a view was open.
bool dropFullscreen(VideoState state) {
  final route = _routes[state];
  _routes[state] = null;
  final navigator = route?.navigator;
  if (route == null || navigator == null || !route.isActive) return false;
  navigator.removeRoute(route);
  return true;
}

/// Toggles fullscreen for the [Video] present in the current [BuildContext].
Future<void> toggleFullscreen(BuildContext context) {
  if (isFullscreen(context)) {
    return exitFullscreen(context);
  } else {
    return enterFullscreen(context);
  }
}

/// For synchronizing [enterFullscreen] & [exitFullscreen] operations.
final Lock lock = Lock();
