// This file is a part of media_kit
// (https://github.com/media-kit/media-kit).
//
// Copyright © 2021 & onwards, Hitesh Kumar Saini <saini123hitesh@gmail.com>.
// All rights reserved.
// Use of this source code is governed by MIT license that can be found in the
// LICENSE file.
#include "media_kit_video_plugin.h"
#include "utils.h"
#include "direct_output.h"

#include <Windows.h>

#include <cerrno>
#include <cmath>
#include <cstdlib>
#include <optional>
#include <vector>

namespace media_kit_video {

namespace {

// Lumtub: the build has no C++ exceptions (_HAS_EXCEPTIONS=0), so std::get on
// the wrong type or std::stoll on a bad number would end the app. Arguments
// are read with these instead, and a call they can't read answers an error.
using flutter::EncodableMap;
using flutter::EncodableValue;

const EncodableValue* Find(const EncodableMap& map, const char* name) {
  auto it = map.find(EncodableValue(name));
  return it == map.end() ? nullptr : &it->second;
}

const EncodableMap* MapOf(const EncodableValue* value) {
  return value ? std::get_if<EncodableMap>(value) : nullptr;
}

// A whole number sent as text ("null" for none); nullopt when unreadable.
std::optional<int64_t> NumberText(const EncodableValue* value) {
  const auto* text = value ? std::get_if<std::string>(value) : nullptr;
  if (!text || text->empty()) {
    return std::nullopt;
  }
  errno = 0;
  char* end = nullptr;
  const long long number = std::strtoll(text->c_str(), &end, 10);
  if (errno != 0 || end != text->c_str() + text->size()) {
    return std::nullopt;
  }
  return static_cast<int64_t>(number);
}

// A size sent as text: "null" is none, anything else must be a number.
bool SizeText(const EncodableValue* value, std::optional<int64_t>* size) {
  const auto* text = value ? std::get_if<std::string>(value) : nullptr;
  if (text && *text == "null") {
    *size = std::nullopt;
    return true;
  }
  *size = NumberText(value);
  return size->has_value() && **size >= 0 && **size <= (1 << 16);
}

std::optional<bool> Flag(const EncodableMap& map, const char* name) {
  const auto* value = Find(map, name);
  const auto* flag = value ? std::get_if<bool>(value) : nullptr;
  if (!flag) {
    return std::nullopt;
  }
  return *flag;
}

}  // namespace

MediaKitVideoPlugin* MediaKitVideoPlugin::instance_ = nullptr;

void MediaKitVideoPlugin::RegisterWithRegistrar(
    flutter::PluginRegistrarWindows* registrar,
    FlutterDesktopMessengerRef messenger) {
  auto plugin = std::make_unique<MediaKitVideoPlugin>(registrar, messenger);
  registrar->AddPlugin(std::move(plugin));
}

MediaKitVideoPlugin::MediaKitVideoPlugin(
    flutter::PluginRegistrarWindows* registrar,
    FlutterDesktopMessengerRef messenger)
    : registrar_(registrar),
      video_output_manager_(std::make_unique<VideoOutputManager>(registrar)) {
  instance_ = this;
  messenger_ = messenger ? FlutterDesktopMessengerAddRef(messenger) : nullptr;
  // Lumtub: video is drawn on the adapter Flutter renders on.
  if (auto adapter = registrar->GetView()->GetGraphicsAdapter()) {
    DXGI_ADAPTER_DESC description{};
    if (SUCCEEDED(adapter->GetDesc(&description))) {
      ANGLESurfaceManager::SetAdapter(description.AdapterLuid);
    }
    adapter->Release();
  }
  flutter_window_ =
      ::GetAncestor(registrar->GetView()->GetNativeWindow(), GA_ROOT);
  original_window_proc_ = reinterpret_cast<WNDPROC>(
      ::SetWindowLongPtr(flutter_window_, GWLP_WNDPROC,
                         reinterpret_cast<LONG_PTR>(WindowProcDelegate)));

  channel_ = std::make_unique<flutter::MethodChannel<flutter::EncodableValue>>(
      registrar->messenger(), "com.alexmercerind/media_kit_video",
      &flutter::StandardMethodCodec::GetInstance());
  channel_->SetMethodCallHandler(
      [&](const auto& call, auto result) { HandleMethodCall(call, result); });
}

MediaKitVideoPlugin::~MediaKitVideoPlugin() {
  // Lumtub: when the engine shuts down it lets go of the messenger before it
  // destroys the plugins, and removing the handler then read the engine that
  // was gone (flutter_windows.dll, FlutterDesktopMessengerSetCallback).
  if (messenger_) {
    FlutterDesktopMessengerLock(messenger_);
    if (FlutterDesktopMessengerIsAvailable(messenger_)) {
      channel_->SetMethodCallHandler(nullptr);
    }
    FlutterDesktopMessengerUnlock(messenger_);
    FlutterDesktopMessengerRelease(messenger_);
    messenger_ = nullptr;
  }
  // Lumtub: the engine is going away; its texture registrar can no longer be asked
  // to unregister anything (doing so crashed in flutter_windows.dll).
  VideoOutput::engine_closing_ = true;
  // Drain producers before their main-thread queue and mutex are destroyed.
  video_output_manager_.reset();
  if (flutter_window_ && original_window_proc_) {
    ::SetWindowLongPtr(flutter_window_, GWLP_WNDPROC,
                       reinterpret_cast<LONG_PTR>(original_window_proc_));
  }
  if (instance_ == this) {
    instance_ = nullptr;
  }
}

void MediaKitVideoPlugin::RunOnMainThread(std::function<void()> task) {
  if (!flutter_window_) {
    return;
  }

  {
    std::lock_guard<std::mutex> lock(main_thread_tasks_mutex_);
    main_thread_tasks_.push(std::move(task));
  }

  ::PostMessage(flutter_window_, kMainThreadTaskMessage, 0, 0);
}

LRESULT CALLBACK MediaKitVideoPlugin::WindowProcDelegate(HWND hwnd,
                                                         UINT message,
                                                         WPARAM wParam,
                                                         LPARAM lParam) {
  if (message == kMainThreadTaskMessage && instance_) {
    instance_->ProcessMainThreadTasks();
    return 0;
  }

  if (instance_ && instance_->original_window_proc_) {
    return ::CallWindowProc(instance_->original_window_proc_, hwnd, message,
                            wParam, lParam);
  }

  return ::DefWindowProc(hwnd, message, wParam, lParam);
}

void MediaKitVideoPlugin::ProcessMainThreadTasks() {
  std::queue<std::function<void()>> tasks_to_execute;

  {
    std::lock_guard<std::mutex> lock(main_thread_tasks_mutex_);
    tasks_to_execute.swap(main_thread_tasks_);
  }

  while (!tasks_to_execute.empty()) {
    auto task = std::move(tasks_to_execute.front());
    tasks_to_execute.pop();

    try {
      task();
    } catch (...) {
    }
  }
}

void MediaKitVideoPlugin::HandleMethodCall(
    const flutter::MethodCall<flutter::EncodableValue>& method_call,
    std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>>& result) {
  const std::string& method = method_call.method_name();
  if (method == "Utils.EnterNativeFullscreen" ||
      method == "Utils.ExitNativeFullscreen") {
    auto window =
        ::GetAncestor(registrar_->GetView()->GetNativeWindow(), GA_ROOT);
    if (method == "Utils.EnterNativeFullscreen") {
      Utils::EnterNativeFullscreen(window);
    } else {
      Utils::ExitNativeFullscreen(window);
    }
    result->Success(EncodableValue(std::monostate{}));
    return;
  }
  if (method == "VideoOutputManager.DirectHeadroom") {
    // Lumtub: how much brighter than SDR white the window's display shows
    // with HDR on (direct_output.h).
    double peak = 0;
    const double headroom = DirectOutput::Headroom(flutter_window_, &peak);
    result->Success(EncodableValue(EncodableMap{
        {EncodableValue("headroom"), EncodableValue(headroom)},
        {EncodableValue("peak"), EncodableValue(peak)},
    }));
    return;
  }
  // Every other call names a player by its handle.
  const EncodableMap* arguments = MapOf(method_call.arguments());
  const std::optional<int64_t> handle =
      arguments ? NumberText(Find(*arguments, "handle")) : std::nullopt;
  auto malformed = [&result]() {
    result->Error("invalid_arguments", "Malformed method call arguments.");
  };
  if (method == "VideoOutputManager.Create") {
    const EncodableMap* configuration =
        arguments ? MapOf(Find(*arguments, "configuration")) : nullptr;
    auto configuration_value = VideoOutputConfiguration{};
    const std::optional<bool> hardware =
        configuration ? Flag(*configuration, "enableHardwareAcceleration")
                      : std::nullopt;
    if (!handle || !configuration || !hardware ||
        !SizeText(Find(*configuration, "width"), &configuration_value.width) ||
        !SizeText(Find(*configuration, "height"),
                  &configuration_value.height)) {
      malformed();
      return;
    }
    configuration_value.enable_hardware_acceleration = *hardware;
    video_output_manager_->Create(
        *handle, configuration_value,
        [this, handle = *handle](auto id, auto width, auto height) {
          RunOnMainThread([=]() {
            channel_->InvokeMethod(
                "VideoOutput.Resize",
                std::make_unique<EncodableValue>(EncodableMap{
                    {EncodableValue("handle"), EncodableValue(handle)},
                    {EncodableValue("id"), EncodableValue(id)},
                    {
                        EncodableValue("rect"),
                        EncodableValue(EncodableMap{
                            {EncodableValue("left"), EncodableValue(0)},
                            {EncodableValue("top"), EncodableValue(0)},
                            {EncodableValue("width"), EncodableValue(width)},
                            {EncodableValue("height"), EncodableValue(height)},
                        }),
                    },
                }),
                nullptr);
          });
        });
    result->Success(EncodableValue(std::monostate{}));
  } else if (method == "VideoOutputManager.Dispose") {
    if (!handle) {
      malformed();
      return;
    }
    auto shared_result =
        std::shared_ptr<flutter::MethodResult<EncodableValue>>(
            std::move(result));
    video_output_manager_->Dispose(*handle, [this, shared_result]() {
      RunOnMainThread([shared_result]() {
        shared_result->Success(EncodableValue(std::monostate{}));
      });
    });
  } else if (method == "VideoOutputManager.Direct") {
    const std::optional<bool> on =
        arguments ? Flag(*arguments, "on") : std::nullopt;
    if (!handle || !on) {
      malformed();
      return;
    }
    // Lumtub: a standard range picture (hdr false), and a visual kept for a
    // quick return while the picture moves (keep, with on false).
    const bool hdr = Flag(*arguments, "hdr").value_or(true);
    const bool keep = Flag(*arguments, "keep").value_or(false);
    auto shared_result =
        std::shared_ptr<flutter::MethodResult<EncodableValue>>(
            std::move(result));
    video_output_manager_->SetDirect(
        *handle, *on, hdr, keep, flutter_window_,
        registrar_->GetView()->GetNativeWindow(),
        [this, shared_result](bool shown) {
          RunOnMainThread([shared_result, shown]() {
            shared_result->Success(EncodableValue(shown));
          });
        });
  } else if (method == "VideoOutputManager.DirectRect") {
    const EncodableValue* rect =
        arguments ? Find(*arguments, "rect") : nullptr;
    const auto* box = rect ? std::get_if<std::vector<double>>(rect) : nullptr;
    if (!handle || !box) {
      malformed();
      return;
    }
    bool valid = box->size() == 4 && (*box)[2] >= 0 && (*box)[3] >= 0;
    for (const double value : *box) {
      valid = valid && std::isfinite(value) && std::fabs(value) < 1e6;
    }
    if (valid) {
      video_output_manager_->SetDirectRect(*handle, (*box)[0], (*box)[1],
                                           (*box)[2], (*box)[3]);
    }
    result->Success(EncodableValue(std::monostate{}));
  } else if (method == "VideoOutputManager.Stats") {
    // Lumtub: frame timings for the log.
    if (!handle) {
      malformed();
      return;
    }
    auto shared_result =
        std::shared_ptr<flutter::MethodResult<EncodableValue>>(
            std::move(result));
    video_output_manager_->TakeStats(
        *handle, [this, shared_result](std::string stats) {
          RunOnMainThread([shared_result, stats]() {
            shared_result->Success(EncodableValue(stats));
          });
        });
  } else if (method == "VideoOutputManager.SetSize") {
    std::optional<int64_t> width;
    std::optional<int64_t> height;
    if (!handle || !SizeText(Find(*arguments, "width"), &width) ||
        !SizeText(Find(*arguments, "height"), &height)) {
      malformed();
      return;
    }
    video_output_manager_->SetSize(*handle, width, height);
    result->Success(EncodableValue(std::monostate{}));
  } else {
    result->NotImplemented();
  }
}

}  // namespace media_kit_video
