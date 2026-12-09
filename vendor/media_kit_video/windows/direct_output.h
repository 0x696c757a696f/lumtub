// Lumtub: HDR video in a DirectComposition visual under the window.
//
// On Windows 10 22H2 or later with HDR on for the window's display, mpv
// draws an HDR video into a 10-bit texture, which is copied into a
// composition swap chain described as PQ BT.2020 (HDR10). The swap chain's
// visual lies under the window's own content; the window lets the box
// Flutter leaves clear through, so the picture shows there while the
// controls and subtitles Flutter draws stay on top.

#ifndef DIRECT_OUTPUT_H_
#define DIRECT_OUTPUT_H_

#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES2/gl2.h>
#include <Windows.h>
#include <d3d11.h>
#include <dcomp.h>
#include <dxgi1_6.h>
#include <wrl.h>

#include <functional>
#include <memory>
#include <mutex>

#include <render.h>
#include <render_gl.h>

class DirectOutput {
 public:
  // How much brighter than SDR white the display under |window| shows, 1
  // when HDR is off there or Windows is older than 10 22H2. |peak| gets its
  // brightest, in cd/m², 0 when unknown. Any thread.
  static double Headroom(HWND window, double* peak);

  // Makes the swap chain and its visual under |root|, on |device|, drawn
  // to through |display| and |context| (ANGLE's, current on this thread
  // when Draw is called). Null when it cannot. With |hdr| the swap chain
  // is HDR10, and |force_colour| keeps going without HDR10 output (the
  // build machine's check, whose display has none); without, it is
  // standard range (sRGB). Render thread.
  static std::unique_ptr<DirectOutput> Create(ID3D11Device* device,
                                              EGLDisplay display,
                                              EGLContext context,
                                              HWND root,
                                              HWND view,
                                              bool force_colour,
                                              bool hdr);

  ~DirectOutput();

  // The picture's box in the view, in logical pixels. Any thread.
  void SetRect(double x, double y, double width, double height);

  // Draws mpv's picture into the swap chain and presents it. Render
  // thread, with ANGLE's context current. The picture is drawn at most
  // |limit_width| x |limit_height| (the size the texture would have; 0
  // for none) and DirectComposition scales it to the box. |finish| waits
  // until the GPU has drawn it. True when a frame was presented.
  bool Draw(mpv_render_context* render_context,
            int limit_width,
            int limit_height,
            const std::function<void()>& finish);

 private:
  DirectOutput() = default;
  bool Resize(int width, int height);
  void ReleaseTarget();

  ID3D11Device* device_ = nullptr;
  ID3D11DeviceContext* device_context_ = nullptr;
  EGLDisplay display_ = EGL_NO_DISPLAY;
  EGLContext context_ = EGL_NO_CONTEXT;
  EGLConfig config_ = nullptr;
  HWND root_ = nullptr;
  HWND view_ = nullptr;

  Microsoft::WRL::ComPtr<IDXGISwapChain3> swap_chain_;
  Microsoft::WRL::ComPtr<IDCompositionDevice> composition_;
  Microsoft::WRL::ComPtr<IDCompositionTarget> target_;
  Microsoft::WRL::ComPtr<IDCompositionVisual> visual_;

  // What mpv draws into: a shared 10-bit texture, opened by ANGLE as a
  // pbuffer and bound to |texture_| behind |framebuffer_|.
  Microsoft::WRL::ComPtr<ID3D11Texture2D> picture_;
  HANDLE picture_handle_ = nullptr;
  EGLSurface pbuffer_ = EGL_NO_SURFACE;
  GLuint texture_ = 0;
  GLuint framebuffer_ = 0;

  int width_ = 0;
  int height_ = 0;
  // Where the box is in |root_| and how big, in physical pixels.
  int left_ = 0;
  int top_ = 0;
  int box_width_ = 0;
  int box_height_ = 0;
  bool drawn_ = false;

  std::mutex rect_mutex_;
  double rect_[4] = {0, 0, 0, 0};
  bool rect_changed_ = false;
};

#endif  // DIRECT_OUTPUT_H_
