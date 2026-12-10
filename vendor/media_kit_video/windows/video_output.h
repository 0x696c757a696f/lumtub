// This file is a part of media_kit
// (https://github.com/media-kit/media-kit).
//
// Copyright © 2021 & onwards, Hitesh Kumar Saini <saini123hitesh@gmail.com>.
// All rights reserved.
// Use of this source code is governed by MIT license that can be found in the
// LICENSE file.

#ifndef VIDEO_OUTPUT_H_
#define VIDEO_OUTPUT_H_

#include <optional>

#include <client.h>
#include <render.h>
#include <render_gl.h>

#include <future>
#include <memory>
#include <atomic>
#include <condition_variable>

#include <flutter/method_channel.h>
#include <flutter/plugin_registrar_windows.h>
#include <flutter/standard_method_codec.h>

#include "angle_surface_manager.h"
#include "direct_output.h"
#include "thread_pool.h"

typedef struct _VideoOutputConfiguration {
  std::optional<int64_t> width;
  std::optional<int64_t> height;
  bool enable_hardware_acceleration;

  _VideoOutputConfiguration(std::optional<int64_t> width = std::nullopt,
                            std::optional<int64_t> height = std::nullopt,
                            bool enable_hardware_acceleration = true)
      : width(width),
        height(height),
        enable_hardware_acceleration(enable_hardware_acceleration) {}
} VideoOutputConfiguration;

class VideoOutput {
 public:
  // Lumtub: set once the plugin is torn down with the engine; textures are then
  // left to the engine instead of being unregistered.
  static std::atomic<bool> engine_closing_;

  int64_t texture_id() const { return texture_id_; }
  int64_t width() const {
    std::lock_guard<std::mutex> lock(textures_mutex_);
    // H/W
    if (surface_manager_ != nullptr && texture_id_) {
      return surface_manager_->width();
    }
    // S/W
    if (pixel_buffer_ != nullptr && texture_id_) {
      auto it = pixel_buffer_textures_.find(texture_id_);
      if (it != pixel_buffer_textures_.end()) {
        return it->second->width;
      }
    }
    return width_.value_or(1);
  }
  int64_t height() const {
    std::lock_guard<std::mutex> lock(textures_mutex_);
    // H/W
    if (surface_manager_ != nullptr && texture_id_) {
      return surface_manager_->height();
    }
    // S/W
    if (pixel_buffer_ != nullptr && texture_id_) {
      auto it = pixel_buffer_textures_.find(texture_id_);
      if (it != pixel_buffer_textures_.end()) {
        return it->second->height;
      }
    }
    return height_.value_or(1);
  }

  VideoOutput(int64_t handle,
              VideoOutputConfiguration configuration,
              flutter::PluginRegistrarWindows* registrar,
              ThreadPool* thread_pool_ref);

  ~VideoOutput();

  void SetTextureUpdateCallback(
      std::function<void(int64_t, int64_t, int64_t)> callback);

  void SetSize(std::optional<int64_t> width, std::optional<int64_t> height);

  // Lumtub: frame timings since the last call, for the log.
  std::string TakeStats();

  // Lumtub: shows the picture in a 10-bit visual under |root| instead of
  // the texture (HDR10 when |hdr|), or stops; false when it cannot
  // (direct_output.h). Stopping with |keep| draws into the texture again
  // but keeps the visual, so the picture returns to it at once.
  bool SetDirect(bool on, bool hdr, bool keep, HWND root, HWND view);

  // Lumtub: the picture's box in the view while it shows under the window,
  // in logical pixels.
  void SetDirectRect(double x, double y, double width, double height);

  // Lumtub: stops libmpv's callbacks and rendering, keeping every texture
  // alive; the engine is closing and its raster thread may still read them,
  // so the object is then left allocated instead of destroyed.
  void StopForEngineShutdown();

 private:
  // Lumtub: draws the frame into |direct_|. Render thread.
  void DrawDirect();

  void NotifyRender();

  void Render();

  void CheckAndResize();

  void Resize(int64_t required_width, int64_t required_height);

  void UnregisterTexture(int64_t texture_id);

  void FreeRenderContext();

  int64_t GetVideoWidth();

  int64_t GetVideoHeight();

  std::optional<int64_t> height_ = std::nullopt;
  std::optional<int64_t> width_ = std::nullopt;
  VideoOutputConfiguration configuration_ = VideoOutputConfiguration{};

  mpv_handle* handle_ = nullptr;
  mpv_render_context* render_context_ = nullptr;
  int64_t texture_id_ = 0;
  // Lumtub: a H/W size the surface could not be made at, not tried again.
  int64_t failed_width_ = 0;
  int64_t failed_height_ = 0;
  flutter::PluginRegistrarWindows* registrar_ = nullptr;
  ThreadPool* thread_pool_ref_ = nullptr;
  // For preventing any asynchronous operations (primarily texture objects
  // deletion after unregister in |Resize|) access this object after
  // destruction.
  std::atomic<bool> destroyed_{false};
  std::atomic<bool> render_pending_{false};
  // Lumtub: frames libmpv announced while one was still waiting to be drawn.
  std::atomic<uint64_t> coalesced_{0};
  // Lumtub: frames presented under the window, which Flutter never takes.
  std::atomic<uint64_t> direct_frames_{0};
  FrameTiming render_timing_;

  mutable std::mutex textures_mutex_;
  std::condition_variable textures_unregistered_;
  size_t pending_texture_unregistrations_ = 0;

  std::unordered_map<int64_t, std::unique_ptr<flutter::TextureVariant>>
      texture_variants_ = {};

  // H/W rendering.

  std::unique_ptr<ANGLESurfaceManager> surface_manager_ = nullptr;
  std::unique_ptr<DirectOutput> direct_ = nullptr;
  // Lumtub: whether frames go to |direct_| (false while it is kept aside)
  // and whether it was made for HDR10.
  bool direct_active_ = false;
  bool direct_hdr_ = false;
  std::unordered_map<int64_t,
                     std::unique_ptr<FlutterDesktopGpuSurfaceDescriptor>>
      textures_ = {};

  // S/W rendering.

  std::unique_ptr<uint8_t[]> pixel_buffer_ = nullptr;
  std::unordered_map<int64_t, std::unique_ptr<FlutterDesktopPixelBuffer>>
      pixel_buffer_textures_ = {};

  // Public notifier. This is called when a new texture is registered & texture
  // ID is changed. Only happens when video output resolution changes.
  std::function<void(int64_t, int64_t, int64_t)> texture_update_callback_ =
      [](int64_t, int64_t, int64_t) {};
};

#endif  // VIDEO_OUTPUT_H_
