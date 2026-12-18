# media_kit_video 2.0.1, patched for Lumtub

`android/` is 2.0.1 with these changes: `VideoOutput.java` releases the
surface reference a size change replaces (it was kept for good before);
`pubspec.yaml` registers it again for the Android build.
`DirectSurfaceView.java`, `MediaKitVideoPlugin.java`,
`android_video_controller/real.dart`, `video_texture.dart`: the picture
can go to a SurfaceView that MediaCodec decodes into (mpv's
`mediacodec_embed` output with that surface as `wid`) instead of the
texture. `VideoController.showDirectSurface` turns it on and off; each
`Video` showing the controller then lays out a hybrid composition view
where the texture went, and the newest surface still alive gets the
picture. Android composites the surface itself, as HDR on an HDR screen
(`VideoController.displayHdrTypes`, `displayHdrSdrRatio`). A lost surface
(the app in the background) turns the video track off until a new one
comes; the decoder opens again on each change of surface.

Copied from pub.dev (MIT, see LICENSE) with the Windows, Linux and macOS
plugins kept.
The changes, marked "Lumtub" in the code:

- `linux/video_output.cc`: on X11, mpv also gets the GPU's render node
  (`MPV_RENDER_PARAM_DRM_DISPLAY_V2`; the node behind the EGL display when
  `EGL_EXT_device_query` names it, else the first one that opens). An LGPL
  libmpv has no X11 code, so VA-API takes its display from that node.

- `linux/texture_gl.cc`: each frame ends with an EGL fence instead of
  `glFinish()`. Flutter's context waits for that fence on the GPU
  (`EGL_KHR_wait_sync`), or the CPU waits for that frame alone, so the
  raster thread no longer blocks until the whole GPU queue is drained.
  Without `EGL_KHR_fence_sync`, or with `LUMTUB_GL_FINISH` set, it falls
  back to `glFinish()`.

- `windows/angle_surface_manager.cc`, `video_output.cc`: libmpv draws
  straight into a ring of four shared textures that Flutter samples, instead
  of into one texture copied into a second one for every frame shown (and
  Flutter's raster thread waiting for that copy). A frame is handed out only
  after `glFinish`, and a texture is drawn into again only once Flutter has
  taken two newer ones, so Flutter never samples a texture being drawn,
  which showed as black frames on some GPUs.
- `windows/video_output.cc` (`Resize`): resizing the texture freed it while
  Flutter's raster thread could still read it, and the texture callback
  used `at()` on a map entry that was not stored yet; both crashed the app
  when a video opened or the player changed size.
- `lib/media_kit_video_controls/src/controls/methods/fullscreen.dart`:
  `fullscreenTransition` lets the app give the fullscreen view a fade and
  zoom (Lumtub's 铺满窗口); it stays a cut by default.
- `lib/src/video/video_obstruction.dart`, `video_texture.dart`: while a
  side panel is open over the player, the app sets `videoObstruction` to
  the screen area it covers, and each `Video` draws its picture and
  subtitles (libass's, drawn into the picture, and Flutter's) in the room
  left beside it, when that is at least 30 % of its width; the controls
  keep the whole box.
- `lib/src/subtitle/subtitle_view.dart`: the secondary subtitle (the second
  entry of `Player.state.subtitle`) is drawn above the main one, not below,
  in its own style when `SubtitleViewConfiguration.secondaryStyle` is set.
  It is drawn only while `secondaryKey` names a chosen subtitle, and when
  that changes the old line goes at once: mpv reports the text of a track
  turned off as unavailable, which media_kit ignores.
  Each subtitle is kept to two lines where it can be (drawn down to 85 %
  of its size), its wrapped lines evened out, no wider than 90 % of the
  picture (`SubtitleLine`).
  `setPadding` (`VideoState.setSubtitleViewPadding`) sets room added to
  the configuration's padding instead of replacing it, and the view follows
  a changed configuration: before, the controls' lift set the padding to 0
  once they hid, so the subtitles sat on the picture's bottom edge and the
  subtitle position setting did nothing.
- `lib/src/video_controller/native_video_controller/real.dart`: a size set
  with `setSize` is kept when the next video's size arrives, instead of
  being replaced by the video's own size.
- `windows/frame_stats.h`, `video_output.cc`, `angle_surface_manager.cc`,
  `video_output_manager.cc`, `media_kit_video_plugin.cc`: time each frame's
  render, ANGLE draw (and its `glFinish` alone), how long a finished frame
  waits until Flutter takes it, and Flutter read, count frames announced while one was
  still waiting and frames drawn against frames Flutter took, and return them through `VideoOutputManager.Stats`, so the
  log shows where frames are lost.
- `lib/src/video_controller/native_video_controller/real.dart`: on Windows
  `gpu-hwdec-interop` is `d3d11-egl` unless zero-copy `dxva2` is in `hwdec`,
  so making the output does not also make a Direct3D 9 device for the
  DXVA2 interop.
- `lib/src/video_controller/video_controller.dart`, `native_video_controller/real.dart`:
  `VideoController.release` frees the video output while the player lives
  on, so Lumtub can make a new one, on a new Direct3D device, after the
  graphics device was lost (a driver reset).
- `windows/media_kit_video_plugin.cc`, `video_output.cc`, `video_output.h`
  (`engine_closing_`): when the plugin is destroyed with the engine at exit,
  video outputs no longer unregister their textures; the engine's texture
  registrar was already gone and the call crashed in flutter_windows.dll.
  The plugin also removes its method handler only while the engine's
  messenger still has an engine (`FlutterDesktopMessengerIsAvailable`
  under its lock): the engine lets go of the messenger before it destroys
  the plugins, and the removal read the engine that was gone.
- `lib/src/utils/query_decoders.dart`: uses the libmpv already opened
  instead of calling `NativeLibrary.ensureInitialized()` again, which
  searched the default library names and, in the Linux AppImage, opened the
  system's libmpv beside the packaged one.
- `macos/Classes/plugin/TextureHW.swift`, `gl/OpenGLHelpers.swift`,
  `VideoOutput.swift` (in `macos/Classes/plugin/common/` and
  `common/darwin/`): when no accelerated OpenGL pixel format, context or
  texture cache can be made (a Mac virtual machine), the video is drawn in
  software instead of the app stopping on a nil value or `exit(1)`.
- `linux/texture_gl.cc`: each frame mpv draws is copied into a second
  texture, and the EGLImage Flutter reads refers to that one, not to mpv's
  render target. On Mesa (Intel Xe2, Mesa 25) a texture an EGLImage is made
  from stops receiving mpv's drawing, and the video stayed black. Taken from
  media-kit/media-kit#1464 (Starfallan/media-kit 85f0a69).
- `lib/src/video/video_texture.dart`: the subtitle view shows whenever its
  configuration is visible, not only when the player was made without
  libass, so switching libass off while playing brings the subtitles back
  at once instead of after a restart.
- `windows/media_kit_video_plugin.cc`, `angle_surface_manager.cc`
  (`SetAdapter`): the shared textures and the ANGLE display libmpv draws and
  decodes with are made on the adapter Flutter renders on (its LUID, through
  `EGL_PLATFORM_ANGLE_D3D_LUID_*`), not on the system default. The graphics
  card setting (`GpuPreference` in the runner) then moves the video too,
  and a texture is never shared across two adapters.

- `ios/`: the iOS plugin from 2.0.1, with `Classes/plugin/common` copied
  from `common/darwin` (so it has the macOS fixes above), registered again
  in `pubspec.yaml`. `TextureHW.swift` returns nil instead of ending the
  app when libmpv cannot render with OpenGL ES, so the video falls back to
  software like on macOS. It also draws no frame while the app is in the
  background (`BackgroundState`): iOS ends an app that sends OpenGL ES
  commands there. `VideoOutput` neither resizes nor draws until the app is
  active again (`didBecomeActive`, which posts `BackgroundState.resumed`
  and draws what waited).
- `ios/Classes/plugin/PlayerLayer.swift`, `VideoSink.swift`,
  `common/MediaKitVideoPlugin.swift`,
  `lib/src/ios_video_layer.dart`, `native_video_controller/real.dart`,
  `video_texture.dart`: on iOS the picture is libmpv's `avfoundation`
  video output (media_kit_libs_ios_video's patched libmpv) instead of an
  OpenGL ES texture. That output is plain C: it hands each picture
  (CVPixelBuffer) and a picture of the subtitles and OSD (CGImage) to
  `VideoSink` through a struct of function pointers whose address mpv takes
  as `--wid` (`struct lumtub_vo_host`, laid out the same in the patch and
  in `VideoSink.swift`, checked by a magic number). `VideoSink` turns,
  mirrors and zooms the picture, enqueues it in the player's
  AVSampleBufferDisplayLayer (kept while the app runs), shows the
  subtitles in a layer above it, and draws them into the frames while
  picture in picture is open (`FrameComposer.swift`: a frame is made in the
  decoder's own YCbCr format and colour attachments without colour
  management, so it shows exactly as the frames shown as they are;
  `ios/packaging/frame-check` checks that on the iOS build's Mac). The
  eye-care warm light is a layer multiplied over the picture in the app;
  picture in picture shows the frames alone, so while it is open the light
  is drawn into them too (a multiply for standard range, a lookup table of
  the dimmed light for PQ and HLG) and the layer is hidden. The layer is shown in a
  platform view (`UiKitView` with view type
  `com.alexmercerind/media_kit_video/layer`) that Flutter lays out where the
  texture went. `IosVideoLayer` opens iOS picture in
  picture on that layer, arms it for going home, passes the window's play,
  pause and skip buttons on, and keeps the layer's clock at the player's
  position for the window's progress bar.
  With `BoxFit.contain` the layer's view fills the whole player (the
  display layer fits the picture in itself) and `VideoSink` tells the
  output the view's shape (`canvas_aspect`, 0 while picture in picture
  composites): the subtitles' canvas is the player, so a portrait video's
  subtitles use the bars beside it.
  `Layer.EdrHeadroom` says whether the screen can show HDR video
  (`AVPlayer.eligibleForHDRPlayback`, `potentialEDRHeadroom`);
  `Layer.EdrNow` (`currentEDRHeadroom`, iOS 16 and later) whether it shows
  HDR now, and `Layer.LowPower` whether Low Power Mode keeps it in standard
  range, for the decoding status.
- `video_texture.dart`: an `aspectRatio` of 0 shows the texture by its own
  shape. Lumtub draws the picture the player's shape while libmpv draws
  subtitles on the desktop (`VideoOutputSize.canvas`), so libass can put
  them in the bars beside a picture of another shape.
- `SubtitleView` can blur the secondary line (`blurSecondary`, shown plainly
  while `secondaryShown` is true) and can lay its lines out unseen (`ghost`)
  while libmpv draws them, so the secondary line's place is known.
  `SecondaryRevealArea`, above the controls in `video_texture.dart`, takes
  hovering and taps over that line only and passes every other pointer
  event on to the controls.
- `linux/texture_gl.cc`, `video_output.cc`, `video_output_manager.cc`,
  `media_kit_video_plugin.cc`: resource and lifetime fixes. A resize frees
  the copy texture, its framebuffer and the EGLImage too (each size change
  leaked a full-size texture). The render node's descriptor starts at -1
  and is closed at dispose (it leaked, and paths that never opened one
  closed descriptor 0). Dispose detaches the texture under its lock before
  freeing mpv's render context, so a frame Flutter's raster thread is
  drawing finishes first and later ones draw nothing. The software path's
  idle callbacks hold a reference to the output; a failed hardware attempt
  unregisters and frees its texture and EGL context. The texture update
  callback's data is freed with the output.
- `linux/video_output.cc`, `windows/video_output.cc`
  (`GetVideoWidth`/`GetVideoHeight`): `video-out-params` is read into a
  zeroed node and used only when mpv returns it (a failed read walked and
  freed stack garbage); the software size is computed in floating point.
- `windows/video_output.cc`, `video_output.h`: the software texture is
  stored before its id is published, under the textures' lock, and every
  reader takes that lock (the raster thread's `at()` threw). A hardware
  size is kept within Direct3D 11's texture limit, and when making the
  textures fails the previous size stays (the video was black until a
  restart).
- `windows/video_output_manager.cc`: when the engine closes, the outputs
  stop mpv and are left allocated instead of freed, since Flutter can still
  call their texture callbacks then.
- `windows/media_kit_video_plugin.cc`: malformed method-call arguments get
  an error reply instead of an exception that ended the app.
- `macos/Classes/plugin/TextureHW.swift`, `ios/Classes/plugin/TextureHW.swift`,
  `TextureSW.swift` (all three copies): mpv's update callback reaches the
  texture through a retained box holding a weak reference, released after
  the render context is freed, so a callback in flight no longer uses a
  freed texture; pointers given to mpv stay inside their `withUnsafe…`
  closures. On macOS a failed `mpv_render_context_create` returns nil
  (software drawing follows) instead of `exit(1)`.
- Material widgets come from `package:material_ui` (Flutter 3.50 deprecated
  `package:flutter/material.dart`), so the fullscreen route, subtitle view
  and controls read the app's own theme.
- `lib/src/video/video_texture.dart`, `fullscreen.dart`: `Video.still`, a
  widget drawn over the picture and under the subtitles (the thumbnail
  while a video has no picture), kept in fullscreen.
- `lib/media_kit_video_controls/src/controls/methods/fullscreen.dart`,
  `widgets/fullscreen_inherited_widget.dart`, `video_texture.dart`,
  `video_web.dart`: `VideoState.dropFullscreen()` takes the fullscreen view
  away without the exit callbacks, for when the page holding the `Video`
  goes (picture in picture shows the video alone); a view left open called
  back into the page that was gone. An error thrown by the exit callback is
  reported instead of stopping the navigator half way through the pop,
  which left the window blank. Two `enterFullscreen` calls in a row open
  one view, not two. `exitFullscreen` pops only the view its context is in
  (closing anything opened over it first), and nothing once that view is
  already leaving: a second call (turning a phone upright reports its size
  and then its safe area) used to pop the page under the view.
- `windows/media_kit_video_plugin.cc`, `linux/media_kit_video_plugin.cc`:
  method call arguments are read with their types checked (`get_if`,
  `strtoll` with a full-string check, typed `FlValue` lookups); a call they
  can't read answers `invalid_arguments`. Windows has no C++ exceptions, so
  `std::get`/`std::stoll` on a bad argument ended the app and the old
  `catch` never ran. Linux no longer leaks the resize arguments and null
  results.
- `windows/video_output.cc`, `video_output.h`: the texture id is set to 0
  under the lock before the old texture is unregistered, every software
  texture lookup uses `find`, the software size is clamped to the buffer
  in `Resize` (a configured size reached it unclamped), and `SetSize`
  writes the size under the lock its readers take.
- `windows/angle_surface_manager.cc`: a failed `CreateDXGIFactory` leaves
  the adapter to the system instead of calling through a null factory.
- `linux/texture_sw.cc`, `video_output.cc`: the software texture owns its
  pixel buffer and is detached under its own lock before the output goes,
  so the raster thread neither reads a freed buffer nor calls into a freed
  output. The configured size is clamped to the buffer. No texture gives
  id -1 instead of `g_assert_not_reached`. `eglGetPlatformDisplayEXT` is
  called only when `EGL_EXT_platform_base` is there (epoxy aborts
  otherwise), and mpv's context is released when Flutter had none current.
- `linux/texture_gl.cc`: nothing is drawn without a render context or the
  EGLImage functions; the fence functions are set up once and published
  only when all are found.
- `linux/direct_video.cc`: the view and its window are held by weak
  pointers, so freeing the output after the window is gone touches neither.
