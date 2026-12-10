// Lumtub: HDR video on a Wayland subsurface under the window
// (include/media_kit_video/direct_video.h).

#include "include/media_kit_video/direct_video.h"
#include "include/media_kit_video/texture_gl.h"

#include <dlfcn.h>
#include <unistd.h>
#include <epoxy/gl.h>
#include <gdk/gdkwayland.h>
#include <wayland-client.h>

#include <algorithm>
#include <cmath>
#include <condition_variable>
#include <cstring>
#include <mutex>
#include <thread>

#include "protocols/color-management-v1-client-protocol.h"
#include "protocols/viewporter-client-protocol.h"

#ifndef EGL_NO_CONFIG_KHR
#define EGL_NO_CONFIG_KHR ((EGLConfig)0)
#endif

namespace {

// libwayland-egl is loaded when first needed, so a system without it (an
// X11-only one) still loads the plugin.
struct wl_egl_window;
struct WaylandEgl {
  bool tried = false;
  wl_egl_window* (*create)(wl_surface*, int, int) = nullptr;
  void (*destroy)(wl_egl_window*) = nullptr;
  void (*resize)(wl_egl_window*, int, int, int, int) = nullptr;
};
WaylandEgl wayland_egl;

bool LoadWaylandEgl() {
  if (wayland_egl.tried) return wayland_egl.create != nullptr;
  wayland_egl.tried = true;
  void* library = dlopen("libwayland-egl.so.1", RTLD_NOW | RTLD_LOCAL);
  if (library == nullptr) return false;
  auto create = reinterpret_cast<decltype(wayland_egl.create)>(dlsym(library, "wl_egl_window_create"));
  auto destroy = reinterpret_cast<decltype(wayland_egl.destroy)>(dlsym(library, "wl_egl_window_destroy"));
  auto resize = reinterpret_cast<decltype(wayland_egl.resize)>(dlsym(library, "wl_egl_window_resize"));
  if (create == nullptr || destroy == nullptr || resize == nullptr) return false;
  wayland_egl.create = create;
  wayland_egl.destroy = destroy;
  wayland_egl.resize = resize;
  return true;
}

// The compositor's globals, bound once on a queue of their own: their
// events are read here, never by GTK's dispatch.
struct Globals {
  bool tried = false;
  wl_display* display = nullptr;
  wl_event_queue* queue = nullptr;
  wl_compositor* compositor = nullptr;
  wl_subcompositor* subcompositor = nullptr;
  wp_viewporter* viewporter = nullptr;
  wp_color_manager_v1* color = nullptr;
  uint32_t intents = 0;
  uint32_t features = 0;
  uint32_t transfers = 0;
  uint32_t primaries = 0;
};
Globals globals;

uint32_t Bit(uint32_t value) {
  return value < 32 ? 1u << value : 0;
}

void OnGlobal(void*, wl_registry* registry, uint32_t name, const char* interface, uint32_t version) {
  if (strcmp(interface, wl_compositor_interface.name) == 0 && globals.compositor == nullptr) {
    globals.compositor = static_cast<wl_compositor*>(
        wl_registry_bind(registry, name, &wl_compositor_interface, std::min(version, 4u)));
  } else if (strcmp(interface, wl_subcompositor_interface.name) == 0 && globals.subcompositor == nullptr) {
    globals.subcompositor =
        static_cast<wl_subcompositor*>(wl_registry_bind(registry, name, &wl_subcompositor_interface, 1));
  } else if (strcmp(interface, wp_viewporter_interface.name) == 0 && globals.viewporter == nullptr) {
    globals.viewporter = static_cast<wp_viewporter*>(wl_registry_bind(registry, name, &wp_viewporter_interface, 1));
  } else if (strcmp(interface, wp_color_manager_v1_interface.name) == 0 && globals.color == nullptr) {
    globals.color =
        static_cast<wp_color_manager_v1*>(wl_registry_bind(registry, name, &wp_color_manager_v1_interface, 1));
  }
}

void OnGlobalRemove(void*, wl_registry*, uint32_t) {}

const wl_registry_listener kRegistryListener = {OnGlobal, OnGlobalRemove};

const wp_color_manager_v1_listener kColorListener = {
    [](void*, wp_color_manager_v1*, uint32_t intent) { globals.intents |= Bit(intent); },
    [](void*, wp_color_manager_v1*, uint32_t feature) { globals.features |= Bit(feature); },
    [](void*, wp_color_manager_v1*, uint32_t tf) { globals.transfers |= Bit(tf); },
    [](void*, wp_color_manager_v1*, uint32_t primaries) { globals.primaries |= Bit(primaries); },
    [](void*, wp_color_manager_v1*) {},
};

// Binds the compositor's globals once. GTK thread.
void BindGlobals() {
  if (!globals.tried) {
    globals.tried = true;
    GdkDisplay* display = gdk_display_get_default();
    if (display == nullptr || !GDK_IS_WAYLAND_DISPLAY(display)) return;
    globals.display = gdk_wayland_display_get_wl_display(display);
    globals.queue = wl_display_create_queue(globals.display);
    auto* wrapper = static_cast<wl_display*>(wl_proxy_create_wrapper(globals.display));
    wl_proxy_set_queue(reinterpret_cast<wl_proxy*>(wrapper), globals.queue);
    wl_registry* registry = wl_display_get_registry(wrapper);
    wl_proxy_wrapper_destroy(wrapper);
    wl_registry_add_listener(registry, &kRegistryListener, nullptr);
    wl_display_roundtrip_queue(globals.display, globals.queue);
    if (globals.color != nullptr) {
      wp_color_manager_v1_add_listener(globals.color, &kColorListener, nullptr);
      wl_display_roundtrip_queue(globals.display, globals.queue);
    }
    wl_registry_destroy(registry);
    g_message("media_kit: DirectVideo: colour management %s (features 0x%x, transfers 0x%x, primaries 0x%x)",
              globals.color != nullptr ? "offered" : "not offered", globals.features, globals.transfers,
              globals.primaries);
  }
}

// True when the compositor takes a subsurface the window's picture can be
// drawn into: subsurfaces and viewports. GTK thread.
bool SurfacesReady() {
  BindGlobals();
  return globals.compositor != nullptr && globals.subcompositor != nullptr && globals.viewporter != nullptr;
}

// True when it also takes a PQ BT.2020 surface: colour management with
// parametric descriptions. GTK thread.
bool GlobalsReady() {
  return SurfacesReady() && globals.color != nullptr && (globals.features & Bit(WP_COLOR_MANAGER_V1_FEATURE_PARAMETRIC)) &&
         (globals.transfers & Bit(WP_COLOR_MANAGER_V1_TRANSFER_FUNCTION_ST2084_PQ)) &&
         (globals.primaries & Bit(WP_COLOR_MANAGER_V1_PRIMARIES_BT2020)) &&
         (globals.intents & Bit(WP_COLOR_MANAGER_V1_RENDER_INTENT_PERCEPTUAL));
}

wl_surface* ParentSurface(GtkWidget* view) {
  GtkWidget* toplevel = gtk_widget_get_toplevel(view);
  if (toplevel == nullptr) return nullptr;
  GdkWindow* window = gtk_widget_get_window(toplevel);
  if (window == nullptr || !GDK_IS_WAYLAND_WINDOW(window)) return nullptr;
  return gdk_wayland_window_get_wl_surface(window);
}

// Waits for an image description to be ready or to fail.
struct Description {
  bool ready = false;
  bool failed = false;
};

const wp_image_description_v1_listener kDescriptionListener = {
    [](void* data, wp_image_description_v1*, uint32_t, const char* message) {
      static_cast<Description*>(data)->failed = true;
      g_message("media_kit: DirectVideo: image description failed: %s", message != nullptr ? message : "");
    },
    [](void* data, wp_image_description_v1*, uint32_t) { static_cast<Description*>(data)->ready = true; },
};

bool WaitDescription(Description* state) {
  for (int i = 0; i < 4 && !state->ready && !state->failed; i++) {
    if (wl_display_roundtrip_queue(globals.display, globals.queue) < 0) break;
  }
  return state->ready;
}

struct Information {
  bool done = false;
  uint32_t max = 0;
  uint32_t reference = 0;
  uint32_t target_max = 0;
};

const wp_image_description_info_v1_listener kInformationListener = {
    [](void* data, wp_image_description_info_v1*) { static_cast<Information*>(data)->done = true; },
    [](void*, wp_image_description_info_v1*, int32_t icc, uint32_t) { close(icc); },
    [](void*, wp_image_description_info_v1*, int32_t, int32_t, int32_t, int32_t, int32_t, int32_t, int32_t,
       int32_t) {},
    [](void*, wp_image_description_info_v1*, uint32_t) {},
    [](void*, wp_image_description_info_v1*, uint32_t) {},
    [](void*, wp_image_description_info_v1*, uint32_t) {},
    [](void* data, wp_image_description_info_v1*, uint32_t, uint32_t max, uint32_t reference) {
      auto* info = static_cast<Information*>(data);
      info->max = max;
      info->reference = reference;
    },
    [](void*, wp_image_description_info_v1*, int32_t, int32_t, int32_t, int32_t, int32_t, int32_t, int32_t,
       int32_t) {},
    [](void* data, wp_image_description_info_v1*, uint32_t, uint32_t max) {
      static_cast<Information*>(data)->target_max = max;
    },
    [](void*, wp_image_description_info_v1*, uint32_t) {},
    [](void*, wp_image_description_info_v1*, uint32_t) {},
};

// A window config with |bits| per colour for mpv's context, which was made
// without one: 10 for HDR, 8 for a standard range picture.
EGLConfig WindowConfig(EGLDisplay display, EGLint bits) {
  const EGLint attributes[] = {EGL_SURFACE_TYPE, EGL_WINDOW_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT,
                               EGL_RED_SIZE,     bits,           EGL_GREEN_SIZE,      bits,
                               EGL_BLUE_SIZE,    bits,           EGL_NONE};
  EGLConfig configs[64];
  EGLint count = 0;
  if (!eglChooseConfig(display, attributes, configs, 64, &count)) return nullptr;
  for (EGLint i = 0; i < count; i++) {
    EGLint red = 0, green = 0, blue = 0;
    eglGetConfigAttrib(display, configs[i], EGL_RED_SIZE, &red);
    eglGetConfigAttrib(display, configs[i], EGL_GREEN_SIZE, &green);
    eglGetConfigAttrib(display, configs[i], EGL_BLUE_SIZE, &blue);
    if (red == bits && green == bits && blue == bits) return configs[i];
  }
  return nullptr;
}

}  // namespace

struct _DirectVideo {
  GtkWidget* view = nullptr;
  GtkWidget* toplevel = nullptr;
  gulong map_handler = 0;
  gulong unmap_handler = 0;
  EGLDisplay display = EGL_NO_DISPLAY;
  EGLContext context = EGL_NO_CONTEXT;
  EGLConfig config = nullptr;
  mpv_render_context* render_context = nullptr;
  TextureGL* texture = nullptr;

  // The Wayland and EGL objects: made and removed on the GTK thread, drawn
  // to on the render thread, under |objects|.
  std::mutex objects;
  wl_surface* parent = nullptr;
  uint32_t parent_id = 0;
  wl_surface* surface = nullptr;
  wl_subsurface* subsurface = nullptr;
  wp_viewport* viewport = nullptr;
  wp_color_management_surface_v1* color = nullptr;
  bool hdr = true;
  wl_egl_window* window = nullptr;
  EGLSurface egl_surface = EGL_NO_SURFACE;
  bool interval_set = false;
  bool drawn = false;
  const char* not_drawn_said = nullptr;
  int drawn_width = 0;
  int drawn_height = 0;
  int drawn_scale = 0;

  // What the render thread is asked for, under |state|.
  std::mutex state;
  std::condition_variable wake;
  bool stop = false;
  bool frame = false;
  bool dirty = false;
  int x = 0;
  int y = 0;
  int width = 0;
  int height = 0;
  int scale = 1;

  std::thread thread;
};

gboolean direct_video_possible(gboolean hdr) {
  return (hdr ? GlobalsReady() : SurfacesReady()) && LoadWaylandEgl();
}

double direct_video_headroom(GtkWidget* view, double* peak) {
  *peak = 0;
  if (!GlobalsReady()) return 1;
  wl_surface* parent = ParentSurface(view);
  if (parent == nullptr) return 1;
  wp_color_management_surface_feedback_v1* feedback =
      wp_color_manager_v1_get_surface_feedback(globals.color, parent);
  wp_image_description_v1* preferred = wp_color_management_surface_feedback_v1_get_preferred(feedback);
  Description state;
  wp_image_description_v1_add_listener(preferred, &kDescriptionListener, &state);
  Information info;
  if (WaitDescription(&state)) {
    wp_image_description_info_v1* reader = wp_image_description_v1_get_information(preferred);
    wp_image_description_info_v1_add_listener(reader, &kInformationListener, &info);
    for (int i = 0; i < 4 && !info.done; i++) {
      if (wl_display_roundtrip_queue(globals.display, globals.queue) < 0) break;
    }
    wl_proxy_destroy(reinterpret_cast<wl_proxy*>(reader));
  }
  wp_image_description_v1_destroy(preferred);
  wp_color_management_surface_feedback_v1_destroy(feedback);
  wl_display_flush(globals.display);
  const uint32_t brightest = info.target_max > 0 ? info.target_max : info.max;
  if (info.reference == 0 || brightest == 0) return 1;
  *peak = brightest;
  return static_cast<double>(brightest) / info.reference;
}

// Removes the subsurface and what draws to it. GTK thread.
static void Detach(DirectVideo* self) {
  std::lock_guard<std::mutex> lock(self->objects);
  if (self->egl_surface != EGL_NO_SURFACE) {
    eglDestroySurface(self->display, self->egl_surface);
    self->egl_surface = EGL_NO_SURFACE;
  }
  if (self->window != nullptr) {
    wayland_egl.destroy(self->window);
    self->window = nullptr;
  }
  if (self->color != nullptr) {
    wp_color_management_surface_v1_destroy(self->color);
    self->color = nullptr;
  }
  if (self->viewport != nullptr) {
    wp_viewport_destroy(self->viewport);
    self->viewport = nullptr;
  }
  if (self->subsurface != nullptr) {
    wl_subsurface_destroy(self->subsurface);
    self->subsurface = nullptr;
  }
  if (self->surface != nullptr) {
    wl_surface_destroy(self->surface);
    self->surface = nullptr;
  }
  self->parent = nullptr;
  self->parent_id = 0;
  self->interval_set = false;
  self->drawn_width = 0;
  self->drawn_height = 0;
  self->drawn_scale = 0;
  wl_display_flush(globals.display);
}

// Makes the subsurface under the window's current surface, described as
// PQ BT.2020 for HDR; a standard range one is left undescribed (sRGB, as
// the window's own). GTK thread.
static bool Attach(DirectVideo* self) {
  wl_surface* parent = ParentSurface(self->view);
  if (parent == nullptr) return false;
  wl_surface* surface = wl_compositor_create_surface(globals.compositor);
  wl_subsurface* subsurface = wl_subcompositor_get_subsurface(globals.subcompositor, surface, parent);
  // Under the window's own surface: GTK's surface and Flutter's subsurface
  // above it leave the picture's box clear.
  wl_subsurface_place_below(subsurface, parent);
  wl_subsurface_set_desync(subsurface);
  wl_region* nothing = wl_compositor_create_region(globals.compositor);
  wl_surface_set_input_region(surface, nothing);
  wl_region_destroy(nothing);
  wp_viewport* viewport = wp_viewporter_get_viewport(globals.viewporter, surface);
  wp_color_management_surface_v1* color = nullptr;
  bool ready = true;
  if (self->hdr) {
    color = wp_color_manager_v1_get_surface(globals.color, surface);
    wp_image_description_creator_params_v1* creator = wp_color_manager_v1_create_parametric_creator(globals.color);
    wp_image_description_creator_params_v1_set_tf_named(creator, WP_COLOR_MANAGER_V1_TRANSFER_FUNCTION_ST2084_PQ);
    wp_image_description_creator_params_v1_set_primaries_named(creator, WP_COLOR_MANAGER_V1_PRIMARIES_BT2020);
    wp_image_description_v1* description = wp_image_description_creator_params_v1_create(creator);
    Description state;
    wp_image_description_v1_add_listener(description, &kDescriptionListener, &state);
    ready = WaitDescription(&state);
    if (ready) {
      wp_color_management_surface_v1_set_image_description(color, description,
                                                            WP_COLOR_MANAGER_V1_RENDER_INTENT_PERCEPTUAL);
    }
    wp_image_description_v1_destroy(description);
  }
  int x, y, width, height, scale;
  {
    std::lock_guard<std::mutex> lock(self->state);
    x = self->x;
    y = self->y;
    width = self->width;
    height = self->height;
    scale = self->scale;
  }
  wl_egl_window* window = nullptr;
  EGLSurface egl_surface = EGL_NO_SURFACE;
  if (ready) {
    window = wayland_egl.create(surface, std::max(1, width * scale), std::max(1, height * scale));
    if (window != nullptr) {
      egl_surface = eglCreateWindowSurface(self->display, self->config,
                                           reinterpret_cast<EGLNativeWindowType>(window), nullptr);
    }
  }
  if (egl_surface == EGL_NO_SURFACE) {
    g_message("media_kit: DirectVideo: no %s surface (description %s, EGL 0x%x)",
              self->hdr ? "10-bit PQ" : "8-bit", ready ? "ready" : "refused", eglGetError());
    if (window != nullptr) wayland_egl.destroy(window);
    if (color != nullptr) wp_color_management_surface_v1_destroy(color);
    wp_viewport_destroy(viewport);
    wl_subsurface_destroy(subsurface);
    wl_surface_destroy(surface);
    wl_display_flush(globals.display);
    return false;
  }
  wl_subsurface_set_position(subsurface, x, y);
  {
    std::lock_guard<std::mutex> lock(self->objects);
    self->parent = parent;
    self->parent_id = wl_proxy_get_id(reinterpret_cast<wl_proxy*>(parent));
    self->surface = surface;
    self->subsurface = subsurface;
    self->viewport = viewport;
    self->color = color;
    self->window = window;
    self->egl_surface = egl_surface;
  }
  wl_display_flush(globals.display);
  {
    std::lock_guard<std::mutex> lock(self->state);
    self->dirty = true;
  }
  self->wake.notify_one();
  // The subsurface and its place show with the window's next commit.
  gtk_widget_queue_draw(self->view);
  return true;
}

// Draws mpv's picture into the subsurface. Render thread, |objects| held.
// Says once why nothing was drawn, while nothing has been. Render thread.
static void NotDrawn(DirectVideo* self, const char* why) {
  if (self->drawn || self->not_drawn_said == why) return;
  self->not_drawn_said = why;
  g_message("media_kit: DirectVideo: no frame yet: %s", why);
}

static void Draw(DirectVideo* self, int width, int height, int scale) {
  if (self->egl_surface == EGL_NO_SURFACE) return NotDrawn(self, "no surface");
  if (!texture_gl_lock(self->texture)) {
    texture_gl_unlock(self->texture);
    return NotDrawn(self, "the video output is gone");
  }
  if (!eglMakeCurrent(self->display, self->egl_surface, self->egl_surface, self->context)) {
    const EGLint error = eglGetError();
    texture_gl_unlock(self->texture);
    static const char kMakeCurrent[] = "eglMakeCurrent failed";
    if (!self->drawn && self->not_drawn_said != kMakeCurrent) {
      self->not_drawn_said = kMakeCurrent;
      g_message("media_kit: DirectVideo: no frame yet: %s (0x%x)", kMakeCurrent, error);
    }
    return;
  }
  if (width <= 0 || height <= 0) {
    // The frame is still taken: libmpv's output waits up to 0.2 s for each
    // one left, which holds the picture and playback still.
    int skip = 1;
    mpv_opengl_fbo none{0, 1, 1, 0};
    mpv_render_param skipped[] = {
        {MPV_RENDER_PARAM_OPENGL_FBO, &none},
        {MPV_RENDER_PARAM_SKIP_RENDERING, &skip},
        {MPV_RENDER_PARAM_INVALID, nullptr},
    };
    mpv_render_context_render(self->render_context, skipped);
    eglMakeCurrent(self->display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
    texture_gl_unlock(self->texture);
    return NotDrawn(self, "no box from the view yet");
  }
  if (!self->interval_set) {
    // Never wait for the compositor in eglSwapBuffers: a hidden window gets
    // no frame callbacks, and mpv paces the video itself.
    eglSwapInterval(self->display, 0);
    self->interval_set = true;
  }
  const int buffer_width = width * scale;
  const int buffer_height = height * scale;
  if (width != self->drawn_width || height != self->drawn_height || scale != self->drawn_scale) {
    wayland_egl.resize(self->window, buffer_width, buffer_height, 0, 0);
    wp_viewport_set_destination(self->viewport, width, height);
    wl_region* opaque = wl_compositor_create_region(globals.compositor);
    wl_region_add(opaque, 0, 0, width, height);
    wl_surface_set_opaque_region(self->surface, opaque);
    wl_region_destroy(opaque);
    self->drawn_width = width;
    self->drawn_height = height;
    self->drawn_scale = scale;
  }
  mpv_render_context_update(self->render_context);
  mpv_opengl_fbo fbo{0, buffer_width, buffer_height, self->hdr ? GL_RGB10_A2 : GL_RGBA8};
  int flip = 1;
  mpv_render_param params[] = {
      {MPV_RENDER_PARAM_OPENGL_FBO, &fbo},
      {MPV_RENDER_PARAM_FLIP_Y, &flip},
      {MPV_RENDER_PARAM_INVALID, nullptr},
  };
  mpv_render_context_render(self->render_context, params);
  const EGLBoolean swapped = eglSwapBuffers(self->display, self->egl_surface);
  if (!self->drawn) {
    self->drawn = true;
    g_message("media_kit: DirectVideo: first frame on the %s subsurface, %dx%d px (%s)",
              self->hdr ? "HDR" : "standard range", buffer_width, buffer_height, swapped ? "shown" : "swap failed");
  }
  eglMakeCurrent(self->display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
  texture_gl_unlock(self->texture);
  mpv_render_context_report_swap(self->render_context);
}

static void RenderLoop(DirectVideo* self) {
  for (;;) {
    int width, height, scale;
    {
      std::unique_lock<std::mutex> lock(self->state);
      self->wake.wait(lock, [self] { return self->stop || self->frame || self->dirty; });
      if (self->stop) return;
      self->frame = false;
      self->dirty = false;
      width = self->width;
      height = self->height;
      scale = self->scale;
    }
    std::lock_guard<std::mutex> lock(self->objects);
    Draw(self, width, height, scale);
  }
}

static void OnMap(DirectVideo* self) {
  if (self->surface == nullptr) Attach(self);
}

static void OnUnmap(DirectVideo* self) {
  // GTK has dropped the window's surface, and with it the place of ours.
  Detach(self);
}

DirectVideo* direct_video_new(GtkWidget* view,
                              EGLDisplay display,
                              EGLContext context,
                              mpv_render_context* render_context,
                              TextureGL* texture,
                              gboolean hdr) {
  if (view == nullptr || context == EGL_NO_CONTEXT || render_context == nullptr || texture == nullptr) {
    return nullptr;
  }
  if (!direct_video_possible(hdr)) {
    g_message("media_kit: DirectVideo: no %s or libwayland-egl", hdr ? "colour management" : "subsurfaces");
    return nullptr;
  }
  EGLConfig config = WindowConfig(display, hdr ? 10 : 8);
  if (config == nullptr) {
    g_message("media_kit: DirectVideo: no %d-bit EGL config", hdr ? 10 : 8);
    return nullptr;
  }
  auto* self = new DirectVideo();
  self->view = view;
  self->toplevel = gtk_widget_get_toplevel(view);
  self->display = display;
  self->context = context;
  self->config = config;
  self->hdr = hdr;
  self->render_context = render_context;
  self->texture = texture;
  self->scale = std::max(1, gtk_widget_get_scale_factor(view));
  if (!Attach(self)) {
    g_message("media_kit: DirectVideo: the subsurface could not be attached");
    delete self;
    return nullptr;
  }
  self->map_handler = g_signal_connect_swapped(self->toplevel, "map", G_CALLBACK(OnMap), self);
  self->unmap_handler = g_signal_connect_swapped(self->toplevel, "unmap", G_CALLBACK(OnUnmap), self);
  // Lumtub: cleared if the widgets are freed first, so direct_video_free
  // never touches a freed one.
  g_object_add_weak_pointer(G_OBJECT(self->toplevel), reinterpret_cast<gpointer*>(&self->toplevel));
  g_object_add_weak_pointer(G_OBJECT(self->view), reinterpret_cast<gpointer*>(&self->view));
  self->thread = std::thread(RenderLoop, self);
  return self;
}

void direct_video_set_rect(DirectVideo* self, double x, double y, double width, double height) {
  GtkWidget* toplevel = gtk_widget_get_toplevel(self->view);
  gint left = 0, top = 0;
  gtk_widget_translate_coordinates(self->view, toplevel, 0, 0, &left, &top);
  const int box_x = left + static_cast<int>(std::floor(x));
  const int box_y = top + static_cast<int>(std::floor(y));
  const int box_width = static_cast<int>(std::ceil(x + width)) - static_cast<int>(std::floor(x));
  const int box_height = static_cast<int>(std::ceil(y + height)) - static_cast<int>(std::floor(y));
  bool moved;
  {
    std::lock_guard<std::mutex> lock(self->state);
    if (self->width <= 0 && box_width > 0) {
      g_message("media_kit: DirectVideo: box %dx%d at %d,%d", box_width, box_height, box_x, box_y);
    }
    moved = box_x != self->x || box_y != self->y;
    self->x = box_x;
    self->y = box_y;
    self->width = box_width;
    self->height = box_height;
    self->scale = std::max(1, gtk_widget_get_scale_factor(self->view));
    self->dirty = true;
  }
  self->wake.notify_one();
  // GTK may have replaced the window's surface (hidden and shown again).
  wl_surface* parent = ParentSurface(self->view);
  if (self->surface != nullptr &&
      (parent != self->parent ||
       (parent != nullptr && wl_proxy_get_id(reinterpret_cast<wl_proxy*>(parent)) != self->parent_id))) {
    Detach(self);
  }
  if (self->surface == nullptr) {
    Attach(self);
  } else if (moved) {
    wl_subsurface_set_position(self->subsurface, box_x, box_y);
    wl_display_flush(globals.display);
    gtk_widget_queue_draw(self->view);
  }
}

void direct_video_frame(DirectVideo* self) {
  {
    std::lock_guard<std::mutex> lock(self->state);
    self->frame = true;
  }
  self->wake.notify_one();
}

void direct_video_free(DirectVideo* self) {
  if (self == nullptr) return;
  {
    std::lock_guard<std::mutex> lock(self->state);
    self->stop = true;
  }
  self->wake.notify_one();
  if (self->thread.joinable()) self->thread.join();
  if (self->toplevel != nullptr) {
    if (self->map_handler != 0) g_signal_handler_disconnect(self->toplevel, self->map_handler);
    if (self->unmap_handler != 0) g_signal_handler_disconnect(self->toplevel, self->unmap_handler);
    g_object_remove_weak_pointer(G_OBJECT(self->toplevel), reinterpret_cast<gpointer*>(&self->toplevel));
  }
  Detach(self);
  if (self->view != nullptr) {
    gtk_widget_queue_draw(self->view);
    g_object_remove_weak_pointer(G_OBJECT(self->view), reinterpret_cast<gpointer*>(&self->view));
  }
  delete self;
}
