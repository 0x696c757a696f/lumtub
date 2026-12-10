// This file is a part of media_kit
// (https://github.com/media-kit/media-kit).
//
// Copyright © 2021 & onwards, Hitesh Kumar Saini <saini123hitesh@gmail.com>.
// All rights reserved.
// Use of this source code is governed by MIT license that can be found in the
// LICENSE file.

#include "include/media_kit_video/texture_sw.h"

struct _TextureSW {
  FlPixelBufferTexture parent_instance;
  guint32 current_width;
  guint32 current_height;
  // Lumtub: guards |video_output| between the raster thread's copies and
  // texture_sw_detach on the platform thread.
  GMutex mutex;
  VideoOutput* video_output;
  guint8* pixel_buffer;
};

G_DEFINE_TYPE(TextureSW, texture_sw, fl_pixel_buffer_texture_get_type())

static void texture_sw_init(TextureSW* self) {
  self->current_width = 1;
  self->current_height = 1;
  g_mutex_init(&self->mutex);
  self->video_output = NULL;
  self->pixel_buffer = NULL;
}

static void texture_sw_finalize(GObject* object) {
  TextureSW* self = TEXTURE_SW(object);
  g_free(self->pixel_buffer);
  self->pixel_buffer = NULL;
  g_mutex_clear(&self->mutex);
  G_OBJECT_CLASS(texture_sw_parent_class)->finalize(object);
}

static void texture_sw_class_init(TextureSWClass* klass) {
  FL_PIXEL_BUFFER_TEXTURE_CLASS(klass)->copy_pixels = texture_sw_copy_pixels;
  G_OBJECT_CLASS(klass)->finalize = texture_sw_finalize;
}

TextureSW* texture_sw_new(VideoOutput* video_output, guint8* pixel_buffer) {
  TextureSW* self = TEXTURE_SW(g_object_new(texture_sw_get_type(), NULL));
  self->video_output = video_output;
  self->pixel_buffer = pixel_buffer;
  return self;
}

void texture_sw_detach(TextureSW* self) {
  g_mutex_lock(&self->mutex);
  self->video_output = NULL;
  g_mutex_unlock(&self->mutex);
}

gboolean texture_sw_copy_pixels(FlPixelBufferTexture* texture,
                                const guint8** buffer,
                                guint32* width,
                                guint32* height,
                                GError** error) {
  TextureSW* self = TEXTURE_SW(texture);
  g_mutex_lock(&self->mutex);
  VideoOutput* video_output = self->video_output;
  if (video_output != NULL) {
    const gint64 required_width = video_output_get_width(video_output);
    const gint64 required_height = video_output_get_height(video_output);
    // The buffer holds at most the S/W size (video_output.cc clamps to it).
    if (required_width > 0 && required_height > 0 &&
        required_width <= SW_RENDERING_MAX_WIDTH &&
        required_height <= SW_RENDERING_MAX_HEIGHT &&
        (self->current_width != required_width ||
         self->current_height != required_height)) {
      self->current_width = (guint32)required_width;
      self->current_height = (guint32)required_height;
      // Notify Flutter about the change in texture's dimensions.
      video_output_notify_texture_update(video_output);
    }
  }
  *buffer = self->pixel_buffer;
  *width = self->current_width;
  *height = self->current_height;
  g_mutex_unlock(&self->mutex);
  return TRUE;
}
