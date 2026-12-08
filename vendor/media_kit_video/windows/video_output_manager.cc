// This file is a part of media_kit
// (https://github.com/media-kit/media-kit).
//
// Copyright © 2021 & onwards, Hitesh Kumar Saini <saini123hitesh@gmail.com>.
// All rights reserved.
// Use of this source code is governed by MIT license that can be found in the
// LICENSE file.

#include "video_output_manager.h"

VideoOutputManager::VideoOutputManager(
    flutter::PluginRegistrarWindows* registrar)
    : registrar_(registrar) {}

void VideoOutputManager::Create(
    int64_t handle,
    VideoOutputConfiguration configuration,
    std::function<void(int64_t, int64_t, int64_t)> texture_update_callback) {
  lifecycle_thread_pool_->Post([=]() {
    if (video_outputs_.find(handle) == video_outputs_.end()) {
      auto instance = std::make_unique<VideoOutput>(
          handle, configuration, registrar_, thread_pool_.get());
      instance->SetTextureUpdateCallback(texture_update_callback);
      video_outputs_.insert(std::make_pair(handle, std::move(instance)));
    }
  });
}

void VideoOutputManager::SetSize(int64_t handle,
                                 std::optional<int64_t> width,
                                 std::optional<int64_t> height) {
  lifecycle_thread_pool_->Post([=]() {
    if (video_outputs_.find(handle) != video_outputs_.end()) {
      video_outputs_[handle]->SetSize(width, height);
    }
  });
}

void VideoOutputManager::TakeStats(int64_t handle,
                                   std::function<void(std::string)> callback) {
  lifecycle_thread_pool_->Post([=]() {
    auto it = video_outputs_.find(handle);
    callback(it == video_outputs_.end() ? std::string() : it->second->TakeStats());
  });
}

void VideoOutputManager::Dispose(int64_t handle,
                                 std::function<void()> callback) {
  lifecycle_thread_pool_->Post([=]() {
    video_outputs_.erase(handle);
    callback();
  });
}

void VideoOutputManager::SetDirect(int64_t handle, bool on, bool hdr,
                                   bool keep, HWND root, HWND view,
                                   std::function<void(bool)> callback) {
  lifecycle_thread_pool_->Post([=]() {
    auto it = video_outputs_.find(handle);
    callback(it == video_outputs_.end()
                 ? !on
                 : it->second->SetDirect(on, hdr, keep, root, view));
  });
}

void VideoOutputManager::SetDirectRect(int64_t handle, double x, double y,
                                       double width, double height) {
  lifecycle_thread_pool_->Post([=]() {
    auto it = video_outputs_.find(handle);
    if (it != video_outputs_.end()) {
      it->second->SetDirectRect(x, y, width, height);
    }
  });
}

VideoOutputManager::~VideoOutputManager() {
  lifecycle_thread_pool_->Post([this]() {
    if (VideoOutput::engine_closing_) {
      // Lumtub: Flutter's raster thread can still call a texture's callback
      // while the engine shuts down, and the callback uses its VideoOutput;
      // the outputs stop drawing and are left allocated as the app exits.
      for (auto& entry : video_outputs_) {
        entry.second->StopForEngineShutdown();
        static_cast<void>(entry.second.release());
      }
    }
    video_outputs_.clear();
  }).get();
  lifecycle_thread_pool_.reset();
  thread_pool_.reset();
}
