// This file is a part of media_kit
// (https://github.com/media-kit/media-kit).
//
// Copyright © 2021 & onwards, Hitesh Kumar Saini <saini123hitesh@gmail.com>.
// All rights reserved.
// Use of this source code is governed by MIT license that can be found in the
// LICENSE file.

#include "include/media_kit_video/media_kit_video_plugin.h"

#ifndef MEDIA_KIT_LIBS_NOT_FOUND

#include <gtk/gtk.h>

#include "include/media_kit_video/utils.h"
#include "include/media_kit_video/video_output_manager.h"
#include "include/media_kit_video/direct_video.h"

#include <cerrno>
#include <cmath>

#define MEDIA_KIT_VIDEO_PLUGIN(obj)                                     \
  (G_TYPE_CHECK_INSTANCE_CAST((obj), media_kit_video_plugin_get_type(), \
                              MediaKitVideoPlugin))

struct _MediaKitVideoPlugin {
  GObject parent_instance;
  FlMethodChannel* channel;
  FlView* view;
  VideoOutputManager* video_output_manager;
};

G_DEFINE_TYPE(MediaKitVideoPlugin, media_kit_video_plugin, g_object_get_type())

// Lumtub: arguments are read with their types checked; a call they can't
// read answers an error instead of passing NULL on.
static FlValue* argument_of(FlValue* map, const char* name) {
  if (map == NULL || fl_value_get_type(map) != FL_VALUE_TYPE_MAP) {
    return NULL;
  }
  return fl_value_lookup_string(map, name);
}

// A whole number sent as text.
static gboolean number_text(FlValue* value, gint64* number) {
  if (value == NULL || fl_value_get_type(value) != FL_VALUE_TYPE_STRING) {
    return FALSE;
  }
  const gchar* text = fl_value_get_string(value);
  gchar* end = NULL;
  errno = 0;
  *number = g_ascii_strtoll(text, &end, 10);
  return errno == 0 && end != text && *end == '\0';
}

// A size sent as text: "null" is none (0), anything else must be a number.
static gboolean size_text(FlValue* value, gint64* size) {
  if (value != NULL && fl_value_get_type(value) == FL_VALUE_TYPE_STRING &&
      g_strcmp0(fl_value_get_string(value), "null") == 0) {
    *size = 0;
    return TRUE;
  }
  return number_text(value, size) && *size >= 0 && *size <= (1 << 16);
}

static void respond_malformed(FlMethodCall* method_call) {
  g_autoptr(FlMethodResponse) response =
      FL_METHOD_RESPONSE(fl_method_error_response_new(
          "invalid_arguments", "Malformed method call arguments.", NULL));
  fl_method_call_respond(method_call, response, nullptr);
}

static void media_kit_video_plugin_handle_method_call(
    MediaKitVideoPlugin* self,
    FlMethodCall* method_call) {
  g_autoptr(FlMethodResponse) response = NULL;
  const gchar* method = fl_method_call_get_name(method_call);
  if (g_strcmp0(method, "VideoOutputManager.Create") == 0) {
    FlValue* arguments = fl_method_call_get_args(method_call);
    FlValue* configuration = argument_of(arguments, "configuration");
    FlValue* hardware =
        argument_of(configuration, "enableHardwareAcceleration");
    gint64 handle_value = 0;
    gint64 width_value = 0;
    gint64 height_value = 0;
    if (!number_text(argument_of(arguments, "handle"), &handle_value) ||
        !size_text(argument_of(configuration, "width"), &width_value) ||
        !size_text(argument_of(configuration, "height"), &height_value) ||
        hardware == NULL || fl_value_get_type(hardware) != FL_VALUE_TYPE_BOOL) {
      respond_malformed(method_call);
      return;
    }
    VideoOutputConfiguration configuration_value = {};
    configuration_value.width = width_value;
    configuration_value.height = height_value;
    configuration_value.enable_hardware_acceleration =
        fl_value_get_bool(hardware);

    typedef struct _VideoOutputTextureUpdateCallbackData {
      FlMethodChannel* channel;
      gint64 handle;
    } VideoOutputTextureUpdateCallbackData;
    // Lumtub: freed with the VideoOutput (it leaked before).
    VideoOutputTextureUpdateCallbackData* data =
        g_new0(VideoOutputTextureUpdateCallbackData, 1);
    data->channel = self->channel;
    data->handle = handle_value;
    video_output_manager_create(
        self->video_output_manager, handle_value, configuration_value,
        [](gint64 id, gint64 width, gint64 height, gpointer context) {
          auto data = (VideoOutputTextureUpdateCallbackData*)context;
          FlMethodChannel* channel = data->channel;
          gint64 handle = data->handle;
          FlValue* rect = fl_value_new_map();
          fl_value_set_string_take(rect, "left", fl_value_new_int(0));
          fl_value_set_string_take(rect, "top", fl_value_new_int(0));
          fl_value_set_string_take(rect, "width", fl_value_new_int(width));
          fl_value_set_string_take(rect, "height", fl_value_new_int(height));
          FlValue* result = fl_value_new_map();
          fl_value_set_string_take(result, "handle", fl_value_new_int(handle));
          fl_value_set_string_take(result, "id", fl_value_new_int(id));
          fl_value_set_string_take(result, "rect", rect);
          
          typedef struct {
            FlMethodChannel* channel;
            FlValue* result;
          } IdleCallbackData;
          
          IdleCallbackData* idle_data = g_new0(IdleCallbackData, 1);
          idle_data->channel = channel;
          idle_data->result = result;

          // `fl_method_channel_invoke_method` should be called from PlatformThread.
          g_idle_add([](gpointer user_data) -> gboolean {
            IdleCallbackData* idle_data = (IdleCallbackData*)user_data;
            fl_method_channel_invoke_method(idle_data->channel, "VideoOutput.Resize", 
                                          idle_data->result, NULL, NULL, NULL);
            // Lumtub: the call copies the arguments; this one was leaked.
            fl_value_unref(idle_data->result);
            g_free(idle_data);
            return G_SOURCE_REMOVE;
          }, idle_data);
        },
        data, g_free);
    g_autoptr(FlValue) result = fl_value_new_null();
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(result));
  } else if (g_strcmp0(method, "VideoOutputManager.SetSize") == 0) {
    FlValue* arguments = fl_method_call_get_args(method_call);
    gint64 handle_value = 0;
    gint64 width_value = 0;
    gint64 height_value = 0;
    if (!number_text(argument_of(arguments, "handle"), &handle_value) ||
        !size_text(argument_of(arguments, "width"), &width_value) ||
        !size_text(argument_of(arguments, "height"), &height_value)) {
      respond_malformed(method_call);
      return;
    }
    video_output_manager_set_size(self->video_output_manager, handle_value,
                                  width_value, height_value);
    g_autoptr(FlValue) result = fl_value_new_null();
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(result));
  } else if (g_strcmp0(method, "VideoOutputManager.Dispose") == 0) {
    FlValue* arguments = fl_method_call_get_args(method_call);
    gint64 handle_value = 0;
    if (!number_text(argument_of(arguments, "handle"), &handle_value)) {
      respond_malformed(method_call);
      return;
    }
    video_output_manager_dispose(self->video_output_manager, handle_value);
    g_autoptr(FlValue) result = fl_value_new_null();
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(result));

  } else if (g_strcmp0(method, "VideoOutputManager.DirectHeadroom") == 0) {
    // Lumtub: how much brighter than reference white the window's screen
    // shows, where HDR video can go to a subsurface (direct_video.h).
    double peak = 0;
    double headroom = 1;
    if (direct_video_possible(TRUE)) {
      headroom = direct_video_headroom(GTK_WIDGET(self->view), &peak);
    }
    g_autoptr(FlValue) result = fl_value_new_map();
    fl_value_set_string_take(result, "headroom", fl_value_new_float(headroom));
    fl_value_set_string_take(result, "peak", fl_value_new_float(peak));
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(result));
  } else if (g_strcmp0(method, "VideoOutputManager.Direct") == 0) {
    FlValue* arguments = fl_method_call_get_args(method_call);
    FlValue* handle = fl_value_lookup_string(arguments, "handle");
    FlValue* on = fl_value_lookup_string(arguments, "on");
    // Without "hdr", an HDR picture, as before standard range ones could go.
    FlValue* hdr = fl_value_lookup_string(arguments, "hdr");
    const gboolean hdr_value =
        hdr == NULL || fl_value_get_type(hdr) != FL_VALUE_TYPE_BOOL || fl_value_get_bool(hdr);
    gboolean shown = FALSE;
    if (handle != NULL && fl_value_get_type(handle) == FL_VALUE_TYPE_STRING && on != NULL &&
        fl_value_get_type(on) == FL_VALUE_TYPE_BOOL) {
      gint64 handle_value = g_ascii_strtoll(fl_value_get_string(handle), NULL, 10);
      shown = video_output_manager_set_direct(self->video_output_manager, handle_value,
                                              fl_value_get_bool(on), hdr_value);
    }
    g_autoptr(FlValue) result = fl_value_new_bool(shown);
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(result));
  } else if (g_strcmp0(method, "VideoOutputManager.DirectRect") == 0) {
    FlValue* arguments = fl_method_call_get_args(method_call);
    FlValue* handle = fl_value_lookup_string(arguments, "handle");
    FlValue* rect = fl_value_lookup_string(arguments, "rect");
    if (handle != NULL && fl_value_get_type(handle) == FL_VALUE_TYPE_STRING && rect != NULL &&
        fl_value_get_type(rect) == FL_VALUE_TYPE_FLOAT_LIST && fl_value_get_length(rect) == 4) {
      const double* box = fl_value_get_float_list(rect);
      gboolean finite = TRUE;
      for (int i = 0; i < 4; i++) {
        finite = finite && std::isfinite(box[i]) && std::fabs(box[i]) < 1e6;
      }
      if (finite && box[2] >= 0 && box[3] >= 0) {
        gint64 handle_value = g_ascii_strtoll(fl_value_get_string(handle), NULL, 10);
        video_output_manager_set_direct_rect(self->video_output_manager, handle_value, box[0], box[1],
                                             box[2], box[3]);
      }
    }
    g_autoptr(FlValue) result = fl_value_new_null();
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(result));
  } else if (g_strcmp0(method, "Utils.EnterNativeFullscreen") == 0) {
    utils_enter_native_fullscreen(
        gtk_widget_get_toplevel(GTK_WIDGET(self->view)));
    g_autoptr(FlValue) result = fl_value_new_null();
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(result));
  } else if (g_strcmp0(method, "Utils.ExitNativeFullscreen") == 0) {
    utils_exit_native_fullscreen(
        gtk_widget_get_toplevel(GTK_WIDGET(self->view)));
    g_autoptr(FlValue) result = fl_value_new_null();
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(result));
  } else {
    response = FL_METHOD_RESPONSE(fl_method_not_implemented_response_new());
  }
  fl_method_call_respond(method_call, response, nullptr);
}

static void media_kit_video_plugin_dispose(GObject* object) {
  G_OBJECT_CLASS(media_kit_video_plugin_parent_class)->dispose(object);
}

static void media_kit_video_plugin_class_init(MediaKitVideoPluginClass* klass) {
  G_OBJECT_CLASS(klass)->dispose = media_kit_video_plugin_dispose;
}

static void media_kit_video_plugin_init(MediaKitVideoPlugin* self) {
  self->channel = NULL;
  self->video_output_manager = NULL;
}

static void method_call_cb(FlMethodChannel* channel,
                           FlMethodCall* method_call,
                           gpointer user_data) {
  MediaKitVideoPlugin* plugin = MEDIA_KIT_VIDEO_PLUGIN(user_data);
  media_kit_video_plugin_handle_method_call(plugin, method_call);
}

static MediaKitVideoPlugin* media_kit_video_plugin_new(
    FlPluginRegistrar* registrar) {
  MediaKitVideoPlugin* self = MEDIA_KIT_VIDEO_PLUGIN(
      g_object_new(media_kit_video_plugin_get_type(), nullptr));
  g_autoptr(FlMethodCodec) codec =
      FL_METHOD_CODEC(fl_standard_method_codec_new());
  self->channel =
      fl_method_channel_new(fl_plugin_registrar_get_messenger(registrar),
                            "com.alexmercerind/media_kit_video", codec);
  fl_method_channel_set_method_call_handler(self->channel, method_call_cb, self,
                                            g_object_unref);
  FlTextureRegistrar* texture_registrar =
      fl_plugin_registrar_get_texture_registrar(registrar);
  FlView* view = fl_plugin_registrar_get_view(registrar);
  self->view = view;
  self->video_output_manager =
      video_output_manager_new(texture_registrar, view);
  return self;
}

void media_kit_video_plugin_register_with_registrar(
    FlPluginRegistrar* registrar) {
  media_kit_video_plugin_new(registrar);
}

#else

#include <iostream>

void media_kit_video_plugin_register_with_registrar(
    FlPluginRegistrar* registrar) {
  std::cout << "media_kit: WARNING: package:media_kit_libs_*** not found."
            << std::endl;
}

#endif
