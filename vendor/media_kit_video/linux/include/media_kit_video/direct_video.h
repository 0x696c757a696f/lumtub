// Lumtub: HDR video on a Wayland subsurface under the window.
//
// On a Wayland desktop whose compositor takes colour-managed surfaces
// (wp_color_manager_v1 with PQ and BT.2020), mpv draws an HDR video into a
// 10-bit subsurface of its own, described to the compositor as PQ BT.2020,
// instead of into Flutter's 8-bit texture. The subsurface sits under the
// window's surface; Flutter leaves the video's box clear, so the picture
// shows through while the controls and subtitles drawn by Flutter stay on
// top.

#ifndef DIRECT_VIDEO_H_
#define DIRECT_VIDEO_H_

#include <flutter_linux/flutter_linux.h>
#include <epoxy/egl.h>

#include "mpv/render.h"

typedef struct _TextureGL TextureGL;
typedef struct _DirectVideo DirectVideo;

/**
 * @brief Whether the compositor takes subsurfaces and viewports and
 * libwayland-egl is there; with |hdr|, also HDR surfaces (colour
 * management with PQ and BT.2020). GTK thread.
 */
gboolean direct_video_possible(gboolean hdr);

/**
 * @brief How much brighter than reference white the window's screen shows,
 * from the compositor's preferred image description for the window; 1 when
 * the compositor does not say, or HDR video cannot go to a subsurface here.
 * |peak| gets the brightest the screen shows, in cd/m², 0 when unknown.
 * GTK thread.
 */
double direct_video_headroom(GtkWidget* view, double* peak);

/**
 * @brief Starts drawing with |render_context| into a subsurface under
 * |view|'s window, with mpv's |context| (one made without a config, so it
 * fits a 10-bit surface) and |texture|'s lock around every frame: a 10-bit
 * PQ BT.2020 one with |hdr|, else an 8-bit standard range one. NULL when
 * the compositor, EGL or the window cannot. GTK thread.
 */
DirectVideo* direct_video_new(GtkWidget* view,
                              EGLDisplay display,
                              EGLContext context,
                              mpv_render_context* render_context,
                              TextureGL* texture,
                              gboolean hdr);

/**
 * @brief The picture's box in |view|, in logical pixels. GTK thread.
 */
void direct_video_set_rect(DirectVideo* self, double x, double y, double width, double height);

/**
 * @brief mpv has a new frame. Any thread.
 */
void direct_video_frame(DirectVideo* self);

/**
 * @brief Stops drawing and removes the subsurface. GTK thread.
 */
void direct_video_free(DirectVideo* self);

#endif  // DIRECT_VIDEO_H_
