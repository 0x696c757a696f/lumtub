// Lumtub: video in a DirectComposition visual under the window
// (direct_output.h).

#include "direct_output.h"

#include <GLES2/gl2ext.h>

#include <algorithm>
#include <cmath>
#include <iostream>
#include <vector>

#ifndef EGL_D3D_TEXTURE_2D_SHARE_HANDLE_ANGLE
#define EGL_D3D_TEXTURE_2D_SHARE_HANDLE_ANGLE 0x3200
#endif

#ifndef GL_RGB10_A2_EXT
#define GL_RGB10_A2_EXT 0x8059
#endif

using Microsoft::WRL::ComPtr;

namespace {

constexpr DXGI_FORMAT kFormat = DXGI_FORMAT_R10G10B10A2_UNORM;
constexpr UINT kBuffers = 2;

DWORD WindowsBuild() {
  using RtlGetVersion = LONG(WINAPI*)(PRTL_OSVERSIONINFOW);
  static const DWORD build = []() -> DWORD {
    auto get = reinterpret_cast<RtlGetVersion>(
        ::GetProcAddress(::GetModuleHandleW(L"ntdll.dll"), "RtlGetVersion"));
    RTL_OSVERSIONINFOW info{sizeof(info)};
    if (get == nullptr || get(&info) != 0) return 0;
    return info.dwBuildNumber;
  }();
  return build;
}

// Windows' SDR white level for the display |device| (a GDI name such as
// \\.\DISPLAY1), in cd/m²; 80 when it does not say.
double SdrWhite(const wchar_t* device) {
  UINT32 path_count = 0, mode_count = 0;
  if (::GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &path_count,
                                    &mode_count) != ERROR_SUCCESS) {
    return 80;
  }
  std::vector<DISPLAYCONFIG_PATH_INFO> paths(path_count);
  std::vector<DISPLAYCONFIG_MODE_INFO> modes(mode_count);
  if (::QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &path_count, paths.data(),
                           &mode_count, modes.data(),
                           nullptr) != ERROR_SUCCESS) {
    return 80;
  }
  for (UINT32 i = 0; i < path_count; i++) {
    DISPLAYCONFIG_SOURCE_DEVICE_NAME source{};
    source.header.type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
    source.header.size = sizeof(source);
    source.header.adapterId = paths[i].sourceInfo.adapterId;
    source.header.id = paths[i].sourceInfo.id;
    if (::DisplayConfigGetDeviceInfo(&source.header) != ERROR_SUCCESS ||
        wcscmp(source.viewGdiDeviceName, device) != 0) {
      continue;
    }
    DISPLAYCONFIG_SDR_WHITE_LEVEL white{};
    white.header.type = DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL;
    white.header.size = sizeof(white);
    white.header.adapterId = paths[i].targetInfo.adapterId;
    white.header.id = paths[i].targetInfo.id;
    if (::DisplayConfigGetDeviceInfo(&white.header) == ERROR_SUCCESS &&
        white.SDRWhiteLevel > 0) {
      return white.SDRWhiteLevel / 1000.0 * 80.0;
    }
  }
  return 80;
}

// The window's DPI (Windows 10 1607 and later have the call); 96 without.
UINT WindowDpi(HWND window) {
  using GetDpiForWindow = UINT(WINAPI*)(HWND);
  static const auto get = reinterpret_cast<GetDpiForWindow>(
      ::GetProcAddress(::GetModuleHandleW(L"user32.dll"), "GetDpiForWindow"));
  const UINT dpi = get != nullptr ? get(window) : 0;
  return dpi != 0 ? dpi : 96;
}

}  // namespace

double DirectOutput::Headroom(HWND window, double* peak) {
  *peak = 0;
  // The baseline: Windows 10 22H2, whose HDR composition is settled.
  if (WindowsBuild() < 19045) return 1;
  HMONITOR monitor = ::MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
  ComPtr<IDXGIFactory1> factory;
  if (FAILED(::CreateDXGIFactory1(IID_PPV_ARGS(&factory)))) return 1;
  ComPtr<IDXGIAdapter1> adapter;
  for (UINT a = 0; factory->EnumAdapters1(a, &adapter) != DXGI_ERROR_NOT_FOUND;
       a++) {
    ComPtr<IDXGIOutput> output;
    for (UINT o = 0; adapter->EnumOutputs(o, &output) != DXGI_ERROR_NOT_FOUND;
         o++) {
      DXGI_OUTPUT_DESC desc{};
      if (FAILED(output->GetDesc(&desc)) || desc.Monitor != monitor) continue;
      ComPtr<IDXGIOutput6> output6;
      DXGI_OUTPUT_DESC1 desc1{};
      if (FAILED(output.As(&output6)) || FAILED(output6->GetDesc1(&desc1))) {
        return 1;
      }
      if (desc1.ColorSpace != DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020) {
        return 1;
      }
      MONITORINFOEXW info{};
      info.cbSize = sizeof(info);
      const double white =
          ::GetMonitorInfoW(monitor, &info) ? SdrWhite(info.szDevice) : 80;
      if (desc1.MaxLuminance <= 0) return 1;
      *peak = desc1.MaxLuminance;
      return desc1.MaxLuminance / white;
    }
  }
  return 1;
}

std::unique_ptr<DirectOutput> DirectOutput::Create(ID3D11Device* device,
                                                   EGLDisplay display,
                                                   EGLContext context,
                                                   HWND root,
                                                   HWND view,
                                                   bool force_colour,
                                                   bool hdr) {
  if (device == nullptr || display == EGL_NO_DISPLAY ||
      context == EGL_NO_CONTEXT || root == nullptr || view == nullptr) {
    return nullptr;
  }
  std::unique_ptr<DirectOutput> self(new DirectOutput());
  self->device_ = device;
  device->GetImmediateContext(&self->device_context_);
  self->display_ = display;
  self->context_ = context;
  self->root_ = root;
  self->view_ = view;

  // A 10-bit pbuffer config for the shared texture mpv draws into.
  const EGLint attributes[] = {EGL_RED_SIZE,
                               10,
                               EGL_GREEN_SIZE,
                               10,
                               EGL_BLUE_SIZE,
                               10,
                               EGL_ALPHA_SIZE,
                               2,
                               EGL_SURFACE_TYPE,
                               EGL_PBUFFER_BIT,
                               EGL_BIND_TO_TEXTURE_RGBA,
                               EGL_TRUE,
                               EGL_NONE};
  EGLConfig configs[32];
  EGLint count = 0;
  eglChooseConfig(display, attributes, configs, 32, &count);
  for (EGLint i = 0; i < count && self->config_ == nullptr; i++) {
    EGLint red = 0;
    eglGetConfigAttrib(display, configs[i], EGL_RED_SIZE, &red);
    if (red == 10) self->config_ = configs[i];
  }
  if (self->config_ == nullptr) {
    std::cout << "media_kit: DirectOutput: no 10-bit EGL config" << std::endl;
    return nullptr;
  }

  ComPtr<IDXGIDevice> dxgi_device;
  ComPtr<IDXGIAdapter> adapter;
  ComPtr<IDXGIFactory2> factory;
  if (FAILED(device->QueryInterface(IID_PPV_ARGS(&dxgi_device))) ||
      FAILED(dxgi_device->GetAdapter(&adapter)) ||
      FAILED(adapter->GetParent(IID_PPV_ARGS(&factory)))) {
    return nullptr;
  }
  DXGI_SWAP_CHAIN_DESC1 desc{};
  desc.Width = 16;
  desc.Height = 16;
  desc.Format = kFormat;
  desc.SampleDesc.Count = 1;
  desc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
  desc.BufferCount = kBuffers;
  desc.Scaling = DXGI_SCALING_STRETCH;
  desc.SwapEffect = DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
  desc.AlphaMode = DXGI_ALPHA_MODE_IGNORE;
  ComPtr<IDXGISwapChain1> swap_chain;
  HRESULT hr = factory->CreateSwapChainForComposition(device, &desc, nullptr,
                                                      &swap_chain);
  if (FAILED(hr) || FAILED(swap_chain.As(&self->swap_chain_))) {
    std::cout << "media_kit: DirectOutput: no composition swap chain (0x"
              << std::hex << hr << std::dec << ")" << std::endl;
    return nullptr;
  }
  UINT support = 0;
  const bool hdr10 =
      hdr &&
      SUCCEEDED(self->swap_chain_->CheckColorSpaceSupport(
          DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020, &support)) &&
      (support & DXGI_SWAP_CHAIN_COLOR_SPACE_SUPPORT_FLAG_PRESENT) &&
      SUCCEEDED(self->swap_chain_->SetColorSpace1(
          DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020));
  if (hdr && !hdr10 && !force_colour) {
    std::cout << "media_kit: DirectOutput: the swap chain cannot be HDR10"
              << std::endl;
    return nullptr;
  }
  if (!hdr10) {
    // Standard range, as Flutter's own drawing.
    self->swap_chain_->SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
  }

  hr = ::DCompositionCreateDevice(dxgi_device.Get(),
                                  IID_PPV_ARGS(&self->composition_));
  // Under the window's own content (topmost FALSE): Flutter's drawing and
  // the window cover it except where they are clear.
  if (SUCCEEDED(hr)) {
    hr = self->composition_->CreateTargetForHwnd(root, FALSE,
                                                 &self->target_);
  }
  if (SUCCEEDED(hr)) hr = self->composition_->CreateVisual(&self->visual_);
  if (SUCCEEDED(hr)) hr = self->visual_->SetContent(self->swap_chain_.Get());
  // A picture drawn smaller than its box is scaled as Flutter scales the
  // texture.
  if (SUCCEEDED(hr)) {
    hr = self->visual_->SetBitmapInterpolationMode(
        DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR);
  }
  if (SUCCEEDED(hr)) hr = self->target_->SetRoot(self->visual_.Get());
  if (SUCCEEDED(hr)) hr = self->composition_->Commit();
  if (FAILED(hr)) {
    std::cout << "media_kit: DirectOutput: DirectComposition failed (0x"
              << std::hex << hr << std::dec << ")" << std::endl;
    return nullptr;
  }
  std::cout << "media_kit: DirectOutput: visual under the window, "
            << (hdr10 ? "HDR10" : hdr ? "standard colour (check only)"
                                       : "standard colour")
            << std::endl;
  return self;
}

DirectOutput::~DirectOutput() {
  ReleaseTarget();
  if (target_ != nullptr) {
    target_->SetRoot(nullptr);
    composition_->Commit();
  }
  if (device_context_ != nullptr) device_context_->Release();
}

void DirectOutput::ReleaseTarget() {
  if (framebuffer_ != 0) {
    glDeleteFramebuffers(1, &framebuffer_);
    framebuffer_ = 0;
  }
  if (texture_ != 0) {
    if (pbuffer_ != EGL_NO_SURFACE) {
      eglReleaseTexImage(display_, pbuffer_, EGL_BACK_BUFFER);
    }
    glDeleteTextures(1, &texture_);
    texture_ = 0;
  }
  if (pbuffer_ != EGL_NO_SURFACE) {
    eglDestroySurface(display_, pbuffer_);
    pbuffer_ = EGL_NO_SURFACE;
  }
  picture_.Reset();
  picture_handle_ = nullptr;
}

bool DirectOutput::Resize(int width, int height) {
  ReleaseTarget();
  width_ = 0;
  height_ = 0;
  if (FAILED(swap_chain_->ResizeBuffers(kBuffers, width, height, kFormat,
                                        0))) {
    return false;
  }
  D3D11_TEXTURE2D_DESC desc{};
  desc.Width = width;
  desc.Height = height;
  desc.MipLevels = 1;
  desc.ArraySize = 1;
  desc.Format = kFormat;
  desc.SampleDesc.Count = 1;
  desc.Usage = D3D11_USAGE_DEFAULT;
  desc.BindFlags = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
  desc.MiscFlags = D3D11_RESOURCE_MISC_SHARED;
  ComPtr<IDXGIResource> resource;
  if (FAILED(device_->CreateTexture2D(&desc, nullptr, &picture_)) ||
      FAILED(picture_.As(&resource)) ||
      FAILED(resource->GetSharedHandle(&picture_handle_))) {
    ReleaseTarget();
    return false;
  }
  const EGLint attributes[] = {EGL_WIDTH,          width,
                               EGL_HEIGHT,         height,
                               EGL_TEXTURE_TARGET, EGL_TEXTURE_2D,
                               EGL_TEXTURE_FORMAT, EGL_TEXTURE_RGBA,
                               EGL_NONE};
  pbuffer_ = eglCreatePbufferFromClientBuffer(
      display_, EGL_D3D_TEXTURE_2D_SHARE_HANDLE_ANGLE, picture_handle_,
      config_, attributes);
  if (pbuffer_ == EGL_NO_SURFACE) {
    std::cout << "media_kit: DirectOutput: no 10-bit pbuffer (0x" << std::hex
              << eglGetError() << std::dec << ")" << std::endl;
    ReleaseTarget();
    return false;
  }
  glGenTextures(1, &texture_);
  glBindTexture(GL_TEXTURE_2D, texture_);
  glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
  glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
  if (!eglBindTexImage(display_, pbuffer_, EGL_BACK_BUFFER)) {
    ReleaseTarget();
    return false;
  }
  glGenFramebuffers(1, &framebuffer_);
  glBindFramebuffer(GL_FRAMEBUFFER, framebuffer_);
  glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D,
                         texture_, 0);
  const bool complete =
      glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;
  glBindFramebuffer(GL_FRAMEBUFFER, 0);
  glBindTexture(GL_TEXTURE_2D, 0);
  if (!complete) {
    ReleaseTarget();
    return false;
  }
  width_ = width;
  height_ = height;
  return true;
}

void DirectOutput::SetRect(double x, double y, double width, double height) {
  std::lock_guard<std::mutex> lock(rect_mutex_);
  rect_[0] = x;
  rect_[1] = y;
  rect_[2] = width;
  rect_[3] = height;
  rect_changed_ = true;
}

// libmpv's video output waits for each frame to be taken, up to 0.2 s a
// frame: one left untaken while there is nothing to draw into holds the
// picture still and playback with it until something redraws.
static void SkipFrame(mpv_render_context* render_context) {
  mpv_opengl_fbo fbo{0, 1, 1, 0};
  int skip = 1;
  mpv_render_param params[] = {
      {MPV_RENDER_PARAM_OPENGL_FBO, &fbo},
      {MPV_RENDER_PARAM_SKIP_RENDERING, &skip},
      {MPV_RENDER_PARAM_INVALID, nullptr},
  };
  mpv_render_context_render(render_context, params);
}

bool DirectOutput::Draw(mpv_render_context* render_context,
                        int limit_width,
                        int limit_height,
                        const std::function<void()>& finish) {
  double rect[4];
  bool changed;
  {
    std::lock_guard<std::mutex> lock(rect_mutex_);
    for (int i = 0; i < 4; i++) rect[i] = rect_[i];
    changed = rect_changed_;
    rect_changed_ = false;
  }
  if (changed || box_width_ == 0) {
    const double scale = WindowDpi(view_) / 96.0;
    POINT origin{0, 0};
    ::MapWindowPoints(view_, root_, &origin, 1);
    const int width = static_cast<int>(std::ceil(rect[2] * scale));
    const int height = static_cast<int>(std::ceil(rect[3] * scale));
    if (width <= 0 || height <= 0) {
      SkipFrame(render_context);
      return false;
    }
    left_ = origin.x + static_cast<int>(std::floor(rect[0] * scale));
    top_ = origin.y + static_cast<int>(std::floor(rect[1] * scale));
    box_width_ = width;
    box_height_ = height;
    changed = true;
  }
  // The box's size, or less: as the texture would be, the same shape.
  double shrink = 1;
  if (limit_width > 0 && limit_height > 0) {
    shrink = (std::min)(
        1.0, (std::max)(static_cast<double>(limit_width) / box_width_,
                        static_cast<double>(limit_height) / box_height_));
  }
  const int width =
      (std::max)(1, static_cast<int>(std::ceil(box_width_ * shrink)));
  const int height =
      (std::max)(1, static_cast<int>(std::ceil(box_height_ * shrink)));
  if (width != width_ || height != height_) {
    if (!Resize(width, height)) {
      SkipFrame(render_context);
      return false;
    }
    changed = true;
  }
  if (changed) {
    D2D_MATRIX_3X2_F place{};
    place._11 = static_cast<float>(box_width_) / width_;
    place._22 = static_cast<float>(box_height_) / height_;
    place._31 = static_cast<float>(left_);
    place._32 = static_cast<float>(top_);
    visual_->SetTransform(place);
    composition_->Commit();
  }
  if (width_ == 0 || framebuffer_ == 0) {
    SkipFrame(render_context);
    return false;
  }
  mpv_opengl_fbo fbo{static_cast<int>(framebuffer_), width_, height_,
                     GL_RGB10_A2_EXT};
  mpv_render_param params[] = {
      {MPV_RENDER_PARAM_OPENGL_FBO, &fbo},
      {MPV_RENDER_PARAM_INVALID, nullptr},
  };
  mpv_render_context_render(render_context, params);
  // The shared texture is read on another device: ANGLE has to be done.
  finish();
  // A minimized or hidden window is not composed, so its swap chain's
  // buffers are not given back and Present waits, over a second a frame,
  // holding mpv's render thread and with it the sound. mpv still draws, so
  // its timing goes on; the next frame shown once the window is back is
  // presented.
  if (!::IsWindowVisible(root_) || ::IsIconic(root_)) return false;
  ComPtr<ID3D11Texture2D> back;
  if (FAILED(swap_chain_->GetBuffer(0, IID_PPV_ARGS(&back)))) return false;
  device_context_->CopyResource(back.Get(), picture_.Get());
  // Never waits either: a frame the queue has no room for is left out.
  const HRESULT presented = swap_chain_->Present(0, DXGI_PRESENT_DO_NOT_WAIT);
  if (presented == DXGI_ERROR_WAS_STILL_DRAWING) return false;
  if (!drawn_) {
    drawn_ = true;
    std::cout << "media_kit: DirectOutput: first frame under the window, "
              << width_ << "x" << height_ << " px at " << left_ << ","
              << top_ << " (" << (SUCCEEDED(presented) ? "shown" : "failed")
              << ")" << std::endl;
  }
  return SUCCEEDED(presented);
}
