// This file is a part of media_kit
// (https://github.com/media-kit/media-kit).
//
// Copyright © 2021 & onwards, Hitesh Kumar Saini <saini123hitesh@gmail.com>.
// All rights reserved.
// Use of this source code is governed by MIT license that can be found in the
// LICENSE file.

#include "include/media_kit_video/video_output.h"
#include "include/media_kit_video/direct_video.h"
#include "include/media_kit_video/texture_gl.h"
#include "include/media_kit_video/texture_sw.h"

#include <epoxy/egl.h>
#include <epoxy/glx.h>
#include <gdk/gdkwayland.h>
#include <gdk/gdkx.h>

#include <fcntl.h>
#include <unistd.h>
#include <cstdio>
#include <cstring>

#ifndef EGL_DRM_RENDER_NODE_FILE_EXT
#define EGL_DRM_RENDER_NODE_FILE_EXT 0x3377
#endif

struct _VideoOutput {
  GObject parent_instance;
  TextureGL* texture_gl;
  EGLDisplay egl_display; /* EGL display for mpv rendering (shared with flutter). */
  EGLContext egl_context; /* Isolated EGL context (non-shared). */
  EGLSurface egl_surface; /* Place holder surface for activating egl context */
  guint8* pixel_buffer;
  TextureSW* texture_sw;
  GMutex mutex; /* Only used in S/W rendering. */
  mpv_handle* handle;
  mpv_render_context* render_context;
  gint64 width;
  gint64 height;
  VideoOutputConfiguration configuration;
  TextureUpdateCallback texture_update_callback;
  gpointer texture_update_callback_context;
  GDestroyNotify texture_update_callback_context_destroy;
  FlTextureRegistrar* texture_registrar;
  gboolean destroyed;
  /* Lumtub: the GPU's render node, handed to mpv for VA-API (see below). */
  int drm_render_fd;
  mpv_opengl_drm_params_v2 drm_params;
  /* Lumtub: the view, and HDR video on a subsurface under it while one
     shows (direct_video.h); |direct_mutex| keeps it alive in mpv's update
     callback. */
  FlView* view;
  gboolean configless;
  DirectVideo* direct;
  GMutex direct_mutex;
  /* Lumtub: the picture's size as last told to Flutter while it shows on
   * the subsurface (the texture, which tells it otherwise, is not drawn),
   * and whether a check of it waits on the GTK thread. */
  gint64 direct_width;
  gint64 direct_height;
  gint direct_size_pending;
};

G_DEFINE_TYPE(VideoOutput, video_output, G_TYPE_OBJECT)

// Lumtub: an LGPL libmpv has no X11 code, so on X11 VA-API cannot get its
// display from the X11 connection. It opens the GPU's render node instead
// (MPV_RENDER_PARAM_DRM_DISPLAY_V2): the node of the GPU behind the EGL
// display when EGL can name it, else the first render node that opens.
static int open_render_node(EGLDisplay display) {
  auto query_display = (PFNEGLQUERYDISPLAYATTRIBEXTPROC)eglGetProcAddress("eglQueryDisplayAttribEXT");
  auto query_device = (PFNEGLQUERYDEVICESTRINGEXTPROC)eglGetProcAddress("eglQueryDeviceStringEXT");
  if (display != EGL_NO_DISPLAY && query_display != NULL && query_device != NULL) {
    EGLAttrib device = 0;
    if (query_display(display, EGL_DEVICE_EXT, &device) && device != 0) {
      const char* node = query_device((EGLDeviceEXT)device, EGL_DRM_RENDER_NODE_FILE_EXT);
      if (node != NULL) {
        int fd = open(node, O_RDWR | O_CLOEXEC);
        if (fd >= 0) {
          return fd;
        }
      }
    }
  }
  for (int i = 128; i < 136; i++) {
    char node[32];
    snprintf(node, sizeof(node), "/dev/dri/renderD%d", i);
    int fd = open(node, O_RDWR | O_CLOEXEC);
    if (fd >= 0) {
      return fd;
    }
  }
  return -1;
}

static void video_output_dispose(GObject* object) {
  VideoOutput* self = VIDEO_OUTPUT(object);
  self->destroyed = TRUE;
  video_output_set_direct(self, FALSE, FALSE);
  
  // Make sure that no more callbacks are invoked from mpv.
  if (self->render_context) {
    mpv_render_context_set_update_callback(self->render_context, NULL, NULL);
  }

  // H/W
  if (self->texture_gl) {
    // Lumtub: waits for a frame Flutter's raster thread is drawing and stops
    // later ones from using this object or the render context freed below.
    texture_gl_detach(self->texture_gl);
    fl_texture_registrar_unregister_texture(self->texture_registrar,
                                            FL_TEXTURE(self->texture_gl));
    
    // Save Flutter's current context before cleanup
    EGLDisplay current_display = eglGetCurrentDisplay();
    EGLContext flutter_context = eglGetCurrentContext();
    EGLSurface flutter_draw_surface = eglGetCurrentSurface(EGL_DRAW);
    EGLSurface flutter_read_surface = eglGetCurrentSurface(EGL_READ);
    
    // Free mpv_render_context with our own isolated EGL context
    if (self->render_context != NULL) {
      if (self->egl_context != EGL_NO_CONTEXT) {
        eglMakeCurrent(self->egl_display, EGL_NO_SURFACE, EGL_NO_SURFACE, self->egl_context);
      }
      mpv_render_context_free(self->render_context);
      self->render_context = NULL;
      
      // Restore Flutter's context
      if (flutter_context != EGL_NO_CONTEXT) {
        eglMakeCurrent(current_display, flutter_draw_surface, flutter_read_surface, flutter_context);
      } else if (self->egl_context != EGL_NO_CONTEXT) {
        // Lumtub: none was current; release ours so the destroy below
        // takes effect now.
        eglMakeCurrent(self->egl_display, EGL_NO_SURFACE, EGL_NO_SURFACE,
                       EGL_NO_CONTEXT);
      }
    }
    
    // Clean up EGL resources
    if (self->egl_context != EGL_NO_CONTEXT) {
      eglDestroyContext(self->egl_display, self->egl_context);
      self->egl_context = EGL_NO_CONTEXT;
    }
    
    g_object_unref(self->texture_gl);
    self->texture_gl = NULL;
  }
  if (self->drm_render_fd >= 0) {
    close(self->drm_render_fd);
    self->drm_render_fd = -1;
  }
  // S/W
  if (self->texture_sw) {
    // Lumtub: detached first, so a copy on the raster thread no longer calls
    // into this object; the texture frees the pixel buffer itself once
    // Flutter lets it go.
    texture_sw_detach(self->texture_sw);
    fl_texture_registrar_unregister_texture(self->texture_registrar,
                                            FL_TEXTURE(self->texture_sw));
    if (self->render_context != NULL) {
      mpv_render_context_free(self->render_context);
      self->render_context = NULL;
    }
    self->pixel_buffer = NULL;
    g_object_unref(self->texture_sw);
    self->texture_sw = NULL;
  }
  
  G_OBJECT_CLASS(video_output_parent_class)->dispose(object);
}

static void video_output_finalize(GObject* object) {
  VideoOutput* self = VIDEO_OUTPUT(object);
  if (self->texture_update_callback_context_destroy != NULL) {
    self->texture_update_callback_context_destroy(
        self->texture_update_callback_context);
  }
  g_mutex_clear(&self->mutex);
  g_mutex_clear(&self->direct_mutex);
  G_OBJECT_CLASS(video_output_parent_class)->finalize(object);
}

static void video_output_class_init(VideoOutputClass* klass) {
  G_OBJECT_CLASS(klass)->dispose = video_output_dispose;
  G_OBJECT_CLASS(klass)->finalize = video_output_finalize;
}

static void video_output_init(VideoOutput* self) {
  self->texture_gl = NULL;
  self->egl_display = EGL_NO_DISPLAY;
  self->egl_context = EGL_NO_CONTEXT;
  self->egl_surface = EGL_NO_SURFACE;
  self->texture_sw = NULL;
  self->pixel_buffer = NULL;
  self->handle = NULL;
  self->render_context = NULL;
  self->width = 0;
  self->height = 0;
  self->configuration = VideoOutputConfiguration{};
  self->texture_update_callback = NULL;
  self->texture_update_callback_context = NULL;
  self->texture_update_callback_context_destroy = NULL;
  self->texture_registrar = NULL;
  self->destroyed = FALSE;
  self->drm_render_fd = -1;
  self->view = NULL;
  self->configless = FALSE;
  self->direct = NULL;
  g_mutex_init(&self->mutex);
  g_mutex_init(&self->direct_mutex);
  self->direct_width = 0;
  self->direct_height = 0;
  self->direct_size_pending = 0;
}

// Lumtub: tells Flutter the picture's size while it shows on the
// subsurface, where no texture frame does. GTK thread.
static gboolean video_output_direct_size(gpointer data) {
  VideoOutput* self = VIDEO_OUTPUT(data);
  g_atomic_int_set(&self->direct_size_pending, 0);
  if (!self->destroyed && self->direct != NULL) {
    const gint64 width = video_output_get_width(self);
    const gint64 height = video_output_get_height(self);
    if (width > 0 && height > 0 && (width != self->direct_width || height != self->direct_height)) {
      self->direct_width = width;
      self->direct_height = height;
      video_output_notify_texture_update(self);
    }
  }
  g_object_unref(self);
  return G_SOURCE_REMOVE;
}

// Any thread, mpv's update callback included (which must not call mpv).
static void video_output_check_direct_size(VideoOutput* self) {
  if (g_atomic_int_compare_and_exchange(&self->direct_size_pending, 0, 1)) {
    g_idle_add(video_output_direct_size, g_object_ref(self));
  }
}

VideoOutput* video_output_new(FlTextureRegistrar* texture_registrar,
                              FlView* view,
                              gint64 handle,
                              VideoOutputConfiguration configuration) {
  VideoOutput* self = VIDEO_OUTPUT(g_object_new(video_output_get_type(), NULL));
  self->texture_registrar = texture_registrar;
  self->handle = (mpv_handle*)handle;
  self->view = view;
  self->width = configuration.width;
  self->height = configuration.height;
  self->configuration = configuration;
#ifndef MPV_RENDER_API_TYPE_SW
  // MPV_RENDER_API_TYPE_SW must be available for S/W rendering.
  if (!self->configuration.enable_hardware_acceleration) {
    g_printerr("media_kit: VideoOutput: S/W rendering is not supported.\n");
  }
  self->configuration.enable_hardware_acceleration = TRUE;
#endif
  mpv_set_option_string(self->handle, "video-sync", "audio");
  // Causes frame drops with `pulse` audio output. (SlotSun/dart_simple_live#42)
  // mpv_set_option_string(self->handle, "video-timing-offset", "0");
  gboolean hardware_acceleration_supported = FALSE;
  gboolean texture_gl_registered = FALSE;
  if (self->configuration.enable_hardware_acceleration) {
    // Get Flutter's current EGL display (DO NOT share context)
    EGLDisplay flutter_display = eglGetCurrentDisplay();
    EGLContext flutter_context = eglGetCurrentContext();
    EGLSurface flutter_draw_surface = eglGetCurrentSurface(EGL_DRAW);
    EGLSurface flutter_read_surface = eglGetCurrentSurface(EGL_READ);
    // Lumtub: Flutter 3.50 keeps no context current on the platform thread
    // (fl_view.cc clears it before the engine starts). Its display is the
    // one fl_opengl_manager.cc opens for GDK's display; EGL hands back the
    // same display for the same native display, so EGLImages still reach
    // Flutter's textures.
    if (flutter_context == EGL_NO_CONTEXT) {
      flutter_display = EGL_NO_DISPLAY;
      GdkDisplay* gdk_display = gdk_display_get_default();
      // Lumtub: epoxy aborts when a missing extension's function is called.
      if (!epoxy_has_egl_extension(EGL_NO_DISPLAY,
                                   "EGL_EXT_platform_base")) {
        gdk_display = NULL;
      }
      if (GDK_IS_WAYLAND_DISPLAY(gdk_display)) {
        flutter_display = eglGetPlatformDisplayEXT(
            EGL_PLATFORM_WAYLAND_EXT, gdk_wayland_display_get_wl_display(gdk_display), NULL);
      } else if (GDK_IS_X11_DISPLAY(gdk_display)) {
        flutter_display = eglGetPlatformDisplayEXT(
            EGL_PLATFORM_X11_EXT, gdk_x11_display_get_xdisplay(gdk_display), NULL);
      }
      if (flutter_display != EGL_NO_DISPLAY && !eglInitialize(flutter_display, NULL, NULL)) {
        flutter_display = EGL_NO_DISPLAY;
      }
    }
    
    if (flutter_display != EGL_NO_DISPLAY) {
      self->egl_display = flutter_display;
      
      // Bind OpenGL ES API (Flutter uses OpenGL ES on Linux)
      eglBindAPI(EGL_OPENGL_ES_API);
      
      // Query Flutter's EGL config and reuse it for compatibility
      EGLConfig config = NULL;
      EGLint config_id = 0;
      
      if (flutter_context == EGL_NO_CONTEXT) {
        // The attributes fl_opengl_manager.cc chooses Flutter's config by.
        const EGLint flutter_attribs[] = {EGL_RED_SIZE,   8, EGL_GREEN_SIZE,   8,
                                          EGL_BLUE_SIZE,  8, EGL_ALPHA_SIZE,   8,
                                          EGL_DEPTH_SIZE, 8, EGL_STENCIL_SIZE, 8,
                                          EGL_NONE};
        EGLint num_configs = 0;
        if (!eglChooseConfig(self->egl_display, flutter_attribs, &config, 1, &num_configs) || num_configs < 1) {
          config = NULL;
        }
      } else if (eglQueryContext(self->egl_display, flutter_context, EGL_CONFIG_ID, &config_id)) {
        g_print("media_kit: VideoOutput: Flutter's EGL config ID: %d\n", config_id);
        
        // Get Flutter's exact config
        EGLint num_configs = 0;
        EGLint config_attribs[] = { EGL_CONFIG_ID, config_id, EGL_NONE };
        
        if (eglChooseConfig(self->egl_display, config_attribs, &config, 1, &num_configs) && num_configs > 0) {
          g_print("media_kit: VideoOutput: Using Flutter's EGL config.\n");
        } else {
          g_printerr("media_kit: VideoOutput: Failed to get Flutter's EGL config by ID.\n");
          config = NULL;
        }
      } else {
        g_printerr("media_kit: VideoOutput: Failed to query Flutter's EGL config ID.\n");
      }
      
      if (config != NULL) {        
        // Create an isolated EGL context (NOT shared with Flutter)
        // This prevents OpenGL state pollution and resource contention
        EGLint context_attribs[] = {
            EGL_CONTEXT_CLIENT_VERSION, 2,
            EGL_NONE,
        };
        
        // Lumtub: where the compositor takes HDR surfaces, the context is
        // made without a config, so it can also draw to a 10-bit one
        // (direct_video.h). It draws surfaceless either way.
        EGLConfig context_config = config;
        if (view != NULL && epoxy_has_egl_extension(self->egl_display, "EGL_KHR_no_config_context")) {
          if (direct_video_possible(FALSE)) {
            context_config = EGL_NO_CONFIG_KHR;
            self->configless = TRUE;
          }
        } else if (view != NULL && direct_video_possible(FALSE)) {
          g_message("media_kit: DirectVideo: EGL has no EGL_KHR_no_config_context; video stays in the texture");
        }
        self->egl_context = eglCreateContext(self->egl_display, context_config, 
                                             EGL_NO_CONTEXT, context_attribs);
        if (self->egl_context == EGL_NO_CONTEXT && self->configless) {
          self->configless = FALSE;
          self->egl_context = eglCreateContext(self->egl_display, config,
                                               EGL_NO_CONTEXT, context_attribs);
        }
        
        if (self->egl_context != EGL_NO_CONTEXT) {
          // Make our isolated context current for initialization (surfaceless)
          if (eglMakeCurrent(self->egl_display, EGL_NO_SURFACE, EGL_NO_SURFACE, self->egl_context)) {
            // Create texture with our isolated context
            self->texture_gl = texture_gl_new(self);
            
            if (fl_texture_registrar_register_texture(
                    texture_registrar, FL_TEXTURE(self->texture_gl))) {
              texture_gl_registered = TRUE;
              // Initialize mpv with our isolated EGL context
              mpv_opengl_init_params gl_init_params{
                  [](auto, auto name) {
                    return (void*)eglGetProcAddress(name);
                  },
                  NULL,
              };
              
              mpv_render_param params[] = {
                  {MPV_RENDER_PARAM_API_TYPE, (void*)MPV_RENDER_API_TYPE_OPENGL},
                  {MPV_RENDER_PARAM_OPENGL_INIT_PARAMS, (void*)&gl_init_params},
                  {MPV_RENDER_PARAM_INVALID, (void*)0},
                  {MPV_RENDER_PARAM_INVALID, (void*)0},
                  {MPV_RENDER_PARAM_INVALID, (void*)0},
              };
              
              // VAAPI acceleration requires passing X11/Wayland display
              GdkDisplay* display = gdk_display_get_default();
              if (GDK_IS_WAYLAND_DISPLAY(display)) {
                params[2].type = MPV_RENDER_PARAM_WL_DISPLAY;
                params[2].data = gdk_wayland_display_get_wl_display(display);
              } else if (GDK_IS_X11_DISPLAY(display)) {
                params[2].type = MPV_RENDER_PARAM_X11_DISPLAY;
                params[2].data = gdk_x11_display_get_xdisplay(display);
                self->drm_render_fd = open_render_node(self->egl_display);
                if (self->drm_render_fd >= 0) {
                  memset(&self->drm_params, 0, sizeof(self->drm_params));
                  self->drm_params.fd = -1;
                  self->drm_params.render_fd = self->drm_render_fd;
                  params[3].type = MPV_RENDER_PARAM_DRM_DISPLAY_V2;
                  params[3].data = &self->drm_params;
                }
              }
              
              if (mpv_render_context_create(&self->render_context, self->handle, params) == 0) {
                mpv_render_context_set_update_callback(
                    self->render_context,
                    [](void* data) {
                      VideoOutput* self = (VideoOutput*)data;
                      if (self->destroyed) {
                        return;
                      }
                      g_mutex_lock(&self->direct_mutex);
                      DirectVideo* direct = self->direct;
                      if (direct != NULL) {
                        direct_video_frame(direct);
                      }
                      g_mutex_unlock(&self->direct_mutex);
                      if (direct != NULL) {
                        video_output_check_direct_size(self);
                        return;
                      }
                      fl_texture_registrar_mark_texture_frame_available(
                          self->texture_registrar, FL_TEXTURE(self->texture_gl));
                    },
                    self);
                hardware_acceleration_supported = TRUE;
                g_print("media_kit: VideoOutput: H/W rendering with isolated EGL context.\n");
              } else {
                g_printerr("media_kit: VideoOutput: Failed to create mpv_render_context.\n");
              }
            } else {
              g_printerr("media_kit: VideoOutput: Failed to register texture.\n");
            }
            
            // Restore Flutter's context
            eglMakeCurrent(flutter_display, flutter_draw_surface, flutter_read_surface, flutter_context);
          } else {
            g_printerr("media_kit: VideoOutput: Failed to make isolated EGL context current. Error: 0x%x\n", eglGetError());
          }
        } else {
          g_printerr("media_kit: VideoOutput: Failed to create isolated EGL context. Error: 0x%x\n", eglGetError());
        }
      } else {
        g_printerr("media_kit: VideoOutput: Could not obtain Flutter's EGL config.\n");
      }
    } else {
      g_printerr("media_kit: VideoOutput: EGL display or context is invalid.\n");
    }
  }
#ifdef MPV_RENDER_API_TYPE_SW
  if (!hardware_acceleration_supported) {
    g_printerr("media_kit: VideoOutput: S/W rendering.\n");
    // H/W rendering failed. Fallback to S/W rendering.
    self->pixel_buffer = g_new0(guint8, SW_RENDERING_PIXEL_BUFFER_SIZE);
    // Lumtub: undo what the H/W attempt made before it failed.
    if (self->texture_gl != NULL) {
      if (texture_gl_registered) {
        fl_texture_registrar_unregister_texture(texture_registrar,
                                                FL_TEXTURE(self->texture_gl));
      }
      texture_gl_detach(self->texture_gl);
      g_object_unref(self->texture_gl);
      self->texture_gl = NULL;
    }
    if (self->egl_context != EGL_NO_CONTEXT) {
      eglDestroyContext(self->egl_display, self->egl_context);
      self->egl_context = EGL_NO_CONTEXT;
    }
    if (self->drm_render_fd >= 0) {
      close(self->drm_render_fd);
      self->drm_render_fd = -1;
    }
    // Lumtub: a configured size reaches here unclamped; the buffer holds
    // at most the S/W size.
    self->width = CLAMP(self->width, 0, SW_RENDERING_MAX_WIDTH);
    self->height = CLAMP(self->height, 0, SW_RENDERING_MAX_HEIGHT);
    self->texture_sw = texture_sw_new(self, self->pixel_buffer);
    if (fl_texture_registrar_register_texture(texture_registrar,
                                              FL_TEXTURE(self->texture_sw))) {
      mpv_render_param params[] = {
          {MPV_RENDER_PARAM_API_TYPE, (void*)MPV_RENDER_API_TYPE_SW},
          {MPV_RENDER_PARAM_INVALID, (void*)0},
      };
      if (mpv_render_context_create(&self->render_context, self->handle,
                                    params) == 0) {
        mpv_render_context_set_update_callback(
            self->render_context,
            [](void* data) {
              gdk_threads_add_idle(
                  [](gpointer data) -> gboolean {
                    VideoOutput* self = (VideoOutput*)data;
                    if (self->destroyed) {
                      g_object_unref(self);
                      return FALSE;
                    }
                    g_mutex_lock(&self->mutex);
                    gint64 width = video_output_get_width(self);
                    gint64 height = video_output_get_height(self);
                    if (width > 0 && height > 0) {
                      gint32 size[]{(gint32)width, (gint32)height};
                      gint32 pitch = 4 * (gint32)width;
                      mpv_render_param params[]{
                          {MPV_RENDER_PARAM_SW_SIZE, size},
                          {MPV_RENDER_PARAM_SW_FORMAT, (void*)"rgb0"},
                          {MPV_RENDER_PARAM_SW_STRIDE, &pitch},
                          {MPV_RENDER_PARAM_SW_POINTER, self->pixel_buffer},
                          {MPV_RENDER_PARAM_INVALID, (void*)0},
                      };
                      mpv_render_context_render(self->render_context, params);
                      fl_texture_registrar_mark_texture_frame_available(
                          self->texture_registrar,
                          FL_TEXTURE(self->texture_sw));
                    }
                    g_mutex_unlock(&self->mutex);
                    g_object_unref(self);
                    return FALSE;
                  },
                  g_object_ref(data));
            },
            self);
      }
    }
  }
#endif
  return self;
}

void video_output_set_texture_update_callback(
    VideoOutput* self,
    TextureUpdateCallback texture_update_callback,
    gpointer texture_update_callback_context,
    GDestroyNotify texture_update_callback_context_destroy) {
  self->texture_update_callback = texture_update_callback;
  self->texture_update_callback_context = texture_update_callback_context;
  self->texture_update_callback_context_destroy =
      texture_update_callback_context_destroy;
  // Notify initial dimensions as (1, 1) if |width| & |height| are 0 i.e.
  // texture & video frame size is based on playing file's resolution. This
  // will make sure that `Texture` widget on Flutter's widget tree is actually
  // mounted & |fl_texture_registrar_mark_texture_frame_available| actually
  // invokes the |TextureGL| or |TextureSW| callbacks. Otherwise it will be a
  // never ending deadlock where no video frames are ever rendered.
  gint64 texture_id = video_output_get_texture_id(self);
  if (self->width == 0 || self->height == 0) {
    self->texture_update_callback(texture_id, 1, 1,
                                  self->texture_update_callback_context);
  } else {
    self->texture_update_callback(texture_id, self->width, self->height,
                                  self->texture_update_callback_context);
  }
}

void video_output_set_size(VideoOutput* self, gint64 width, gint64 height) {
  // Ideally, a mutex should be used here & |video_output_get_width| +
  // |video_output_get_height|. However, that is throwing everything into a
  // deadlock. Flutter itself seems to have some synchronization mechanism in
  // rendering & platform channels AFAIK.

  // H/W
  if (self->texture_gl) {
    self->width = width;
    self->height = height;
  }
  // S/W
  if (self->texture_sw) {
    self->width = CLAMP(width, 0, SW_RENDERING_MAX_WIDTH);
    self->height = CLAMP(height, 0, SW_RENDERING_MAX_HEIGHT);
  }
}

mpv_render_context* video_output_get_render_context(VideoOutput* self) {
  return self->render_context;
}

EGLDisplay video_output_get_egl_display(VideoOutput* self) {
  return self->egl_display;
}

EGLContext video_output_get_egl_context(VideoOutput* self) {
  return self->egl_context;
}

EGLSurface video_output_get_egl_surface(VideoOutput* self) {
  return self->egl_surface;
}

guint8* video_output_get_pixel_buffer(VideoOutput* self) {
  return self->pixel_buffer;
}

gint64 video_output_get_width(VideoOutput* self) {
  // Fixed width.
  if (self->width) {
    return self->width;
  }

  // Video resolution dependent width.
  gint64 width = 0;
  gint64 height = 0;

  mpv_node params{};
  int error = mpv_get_property(self->handle, "video-out-params", MPV_FORMAT_NODE, &params);

  int64_t dw = 0, dh = 0, rotate = 0;
  if (error == 0 && params.format == MPV_FORMAT_NODE_MAP) {
    for (int32_t i = 0; i < params.u.list->num; i++) {
      char* key = params.u.list->keys[i];
      auto value = params.u.list->values[i];
      if (value.format == MPV_FORMAT_INT64) {
        if (strcmp(key, "dw") == 0) {
          dw = value.u.int64;
        }
        if (strcmp(key, "dh") == 0) {
          dh = value.u.int64;
        }
        if (strcmp(key, "rotate") == 0) {
          rotate = value.u.int64;
        }
      }
    }
  }
  if (error == 0) {
    mpv_free_node_contents(&params);
  }

  width = rotate == 0 || rotate == 180 ? dw : dh;
  height = rotate == 0 || rotate == 180 ? dh : dw;

  if (self->texture_sw != NULL) {
    // Make sure |width| & |height| fit between |SW_RENDERING_MAX_WIDTH| &
    // |SW_RENDERING_MAX_HEIGHT| while maintaining aspect ratio.
    if (width >= SW_RENDERING_MAX_WIDTH) {
      return SW_RENDERING_MAX_WIDTH;
    }
    if (height >= SW_RENDERING_MAX_HEIGHT) {
      return (gint64)((double)width / height * SW_RENDERING_MAX_HEIGHT);
    }
  }

  return width;
}

gint64 video_output_get_height(VideoOutput* self) {
  // Fixed height.
  if (self->width) {
    return self->height;
  }

  // Video resolution dependent height.
  gint64 width = 0;
  gint64 height = 0;

  mpv_node params{};
  int error = mpv_get_property(self->handle, "video-out-params", MPV_FORMAT_NODE, &params);

  int64_t dw = 0, dh = 0, rotate = 0;
  if (error == 0 && params.format == MPV_FORMAT_NODE_MAP) {
    for (int32_t i = 0; i < params.u.list->num; i++) {
      char* key = params.u.list->keys[i];
      auto value = params.u.list->values[i];
      if (value.format == MPV_FORMAT_INT64) {
        if (strcmp(key, "dw") == 0) {
          dw = value.u.int64;
        }
        if (strcmp(key, "dh") == 0) {
          dh = value.u.int64;
        }
        if (strcmp(key, "rotate") == 0) {
          rotate = value.u.int64;
        }
      }
    }
  }
  if (error == 0) {
    mpv_free_node_contents(&params);
  }

  width = rotate == 0 || rotate == 180 ? dw : dh;
  height = rotate == 0 || rotate == 180 ? dh : dw;

  if (self->texture_sw != NULL) {
    // Make sure |width| & |height| fit between |SW_RENDERING_MAX_WIDTH| &
    // |SW_RENDERING_MAX_HEIGHT| while maintaining aspect ratio.
    if (height >= SW_RENDERING_MAX_HEIGHT) {
      return SW_RENDERING_MAX_HEIGHT;
    }
    if (width >= SW_RENDERING_MAX_WIDTH) {
      return (gint64)((double)height / width * SW_RENDERING_MAX_WIDTH);
    }
  }

  return height;
}

gint64 video_output_get_texture_id(VideoOutput* self) {
  // H/W
  if (self->texture_gl) {
    return (gint64)self->texture_gl;
  }
  // S/W
  if (self->texture_sw) {
    return (gint64)self->texture_sw;
  }
  // Lumtub: no texture could be made; the caller gets no id instead of the
  // app ending.
  return -1;
}

void video_output_notify_texture_update(VideoOutput* self) {
  gint64 id = video_output_get_texture_id(self);
  gint64 width = video_output_get_width(self);
  gint64 height = video_output_get_height(self);
  gpointer context = self->texture_update_callback_context;
  if (self->texture_update_callback != NULL) {
    self->texture_update_callback(id, width, height, context);
  }
}

gboolean video_output_set_direct(VideoOutput* self, gboolean on, gboolean hdr) {
  if (!on) {
    g_mutex_lock(&self->direct_mutex);
    DirectVideo* direct = self->direct;
    self->direct = NULL;
    g_mutex_unlock(&self->direct_mutex);
    if (direct != NULL) {
      direct_video_free(direct);
      // Flutter's texture takes the picture again.
      if (self->texture_gl != NULL && !self->destroyed) {
        fl_texture_registrar_mark_texture_frame_available(self->texture_registrar,
                                                          FL_TEXTURE(self->texture_gl));
      }
    }
    return TRUE;
  }
  if (self->direct != NULL) {
    return TRUE;
  }
  if (!self->configless || self->texture_gl == NULL || self->render_context == NULL || self->destroyed) {
    g_message("media_kit: DirectVideo: not made (configless %d, OpenGL %d)", self->configless,
              self->texture_gl != NULL && self->render_context != NULL);
    return FALSE;
  }
  DirectVideo* direct = direct_video_new(GTK_WIDGET(self->view), self->egl_display, self->egl_context,
                                         self->render_context, self->texture_gl, hdr);
  if (direct == NULL) {
    return FALSE;
  }
  g_mutex_lock(&self->direct_mutex);
  self->direct = direct;
  g_mutex_unlock(&self->direct_mutex);
  // The view leaves the picture's box clear once it knows its size, which
  // it may not yet if no texture frame came before this.
  self->direct_width = 0;
  self->direct_height = 0;
  video_output_check_direct_size(self);
  direct_video_frame(direct);
  return TRUE;
}

void video_output_set_direct_rect(VideoOutput* self, double x, double y, double width, double height) {
  if (self->direct != NULL) {
    direct_video_set_rect(self->direct, x, y, width, height);
  }
}
