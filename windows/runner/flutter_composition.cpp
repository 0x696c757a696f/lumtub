#include "flutter_composition.h"

#include <d3d11.h>
#include <dcomp.h>
#include <dxgi1_2.h>
#include <wrl/client.h>

#include <atomic>
#include <cstdlib>
#include <cstring>
#include <map>
#include <mutex>

using Microsoft::WRL::ComPtr;

namespace flutter_composition {
namespace {

// IUnknown (3), IDXGIObject (4), IDXGIFactory (5), IDXGIFactory1 (2),
// IDXGIFactory2::IsWindowedStereoEnabled, then CreateSwapChainForHwnd.
constexpr size_t kCreateSwapChainForHwnd = 15;

using CreateForHwnd = HRESULT(STDMETHODCALLTYPE*)(
    IDXGIFactory2*, IUnknown*, HWND, const DXGI_SWAP_CHAIN_DESC1*,
    const DXGI_SWAP_CHAIN_FULLSCREEN_DESC*, IDXGIOutput*, IDXGISwapChain1**);

CreateForHwnd original = nullptr;

struct View {
  ComPtr<IDCompositionDesktopDevice> device;
  ComPtr<IDCompositionTarget> target;
  ComPtr<IDCompositionVisual2> visual;
  // The engine's newest swap chain, shown once the view has a visual.
  ComPtr<IDXGISwapChain1> swap_chain;
  // The runner adopted the view as a child of the app's window.
  bool attached = false;
  bool shown = false;
};

std::mutex lock;
std::map<HWND, View> views;
std::atomic<bool> composed{false};
// With |lock|: the newest swap chain made for a Flutter view, by either
// path, for FlutterDeviceRemoved.
ComPtr<IDXGISwapChain1> newest;

bool IsFlutterView(HWND window) {
  wchar_t name[32] = {};
  if (::GetClassNameW(window, name, 32) == 0) return false;
  if (std::wcscmp(name, L"FLUTTERVIEW") != 0) return false;
  DWORD process = 0;
  ::GetWindowThreadProcessId(window, &process);
  return process == ::GetCurrentProcessId();
}

// With |lock| held. Puts the newest swap chain in the view's visual once the
// view is a child window (a DirectComposition target needs one that is not
// message-only, which Flutter's view is until the runner adopts it).
void Show(HWND window, View& view) {
  if (!view.swap_chain) return;
  if (!view.visual) {
    if (!view.attached) return;
    HRESULT hr =
        ::DCompositionCreateDevice2(nullptr, IID_PPV_ARGS(&view.device));
    // Above the window's own surface and any visual under the window.
    if (SUCCEEDED(hr)) {
      hr = view.device->CreateTargetForHwnd(window, TRUE, &view.target);
    }
    if (SUCCEEDED(hr)) hr = view.device->CreateVisual(&view.visual);
    if (SUCCEEDED(hr)) hr = view.target->SetRoot(view.visual.Get());
    if (FAILED(hr)) {
      view.visual = nullptr;
      view.target = nullptr;
      view.device = nullptr;
      view.swap_chain = nullptr;
      return;
    }
  }
  if (SUCCEEDED(view.visual->SetContent(view.swap_chain.Get())) &&
      SUCCEEDED(view.device->Commit())) {
    view.shown = true;
    composed = true;
  }
}

HRESULT STDMETHODCALLTYPE
CreateSwapChainForHwnd(IDXGIFactory2* factory, IUnknown* device, HWND window,
                       const DXGI_SWAP_CHAIN_DESC1* desc,
                       const DXGI_SWAP_CHAIN_FULLSCREEN_DESC* fullscreen,
                       IDXGIOutput* output, IDXGISwapChain1** swap_chain) {
  if (!desc || !swap_chain || !IsFlutterView(window)) {
    return original(factory, device, window, desc, fullscreen, output,
                    swap_chain);
  }
  std::lock_guard<std::mutex> guard(lock);
  // The engine's own swap chain, when it gets the window's after all.
  auto made_by_original = [&]() {
    const HRESULT hr =
        original(factory, device, window, desc, fullscreen, output, swap_chain);
    if (SUCCEEDED(hr) && *swap_chain) newest = *swap_chain;
    return hr;
  };
  View& view = views[window];
  DXGI_SWAP_CHAIN_DESC1 flip = *desc;
  RECT client{};
  ::GetClientRect(window, &client);
  if (flip.Width == 0) flip.Width = client.right - client.left;
  if (flip.Height == 0) flip.Height = client.bottom - client.top;
  if (flip.Width == 0) flip.Width = 1;
  if (flip.Height == 0) flip.Height = 1;
  flip.SwapEffect = DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
  if (flip.BufferCount < 2) flip.BufferCount = 2;
  flip.Scaling = DXGI_SCALING_STRETCH;
  flip.AlphaMode = DXGI_ALPHA_MODE_PREMULTIPLIED;
  flip.Stereo = FALSE;
  flip.SampleDesc.Count = 1;
  flip.SampleDesc.Quality = 0;
  flip.Flags &= ~static_cast<UINT>(DXGI_SWAP_CHAIN_FLAG_GDI_COMPATIBLE);

  ComPtr<IDXGISwapChain1> made;
  if (FAILED(factory->CreateSwapChainForComposition(device, &flip, nullptr,
                                                    &made))) {
    views.erase(window);
    return made_by_original();
  }
  view.swap_chain = made;
  Show(window, view);
  // Adopted already but no visual could be made: nothing would show this
  // one, so the engine gets the window's own after all.
  if (view.attached && !view.shown) {
    views.erase(window);
    composed = false;
    return made_by_original();
  }
  newest = made;
  *swap_chain = made.Detach();
  return S_OK;
}

// Whether a DirectComposition visual can be made for a child window here,
// tried on a hidden one before the engine's swap chain depends on it.
bool CanCompose() {
  HINSTANCE instance = ::GetModuleHandleW(nullptr);
  HWND parent = ::CreateWindowExW(0, L"STATIC", L"", WS_POPUP, 0, 0, 8, 8,
                                  nullptr, nullptr, instance, nullptr);
  if (!parent) return false;
  HWND child = ::CreateWindowExW(0, L"STATIC", L"", WS_CHILD, 0, 0, 8, 8,
                                 parent, nullptr, instance, nullptr);
  bool ok = false;
  if (child) {
    ComPtr<IDCompositionDesktopDevice> device;
    ComPtr<IDCompositionTarget> target;
    ComPtr<IDCompositionVisual2> visual;
    ok = SUCCEEDED(
             ::DCompositionCreateDevice2(nullptr, IID_PPV_ARGS(&device))) &&
         SUCCEEDED(device->CreateTargetForHwnd(child, TRUE, &target)) &&
         SUCCEEDED(device->CreateVisual(&visual)) &&
         SUCCEEDED(target->SetRoot(visual.Get())) &&
         SUCCEEDED(device->Commit());
  }
  ::DestroyWindow(parent);
  return ok;
}

}  // namespace

void Install() {
  if (original) return;
  char setting[8] = {};
  if (::GetEnvironmentVariableA("LUMTUB_FLUTTER_COMPOSITION", setting,
                                sizeof(setting)) > 0 &&
      std::strcmp(setting, "0") == 0) {
    return;
  }
  if (!CanCompose()) return;
  ComPtr<IDXGIFactory2> factory;
  if (FAILED(::CreateDXGIFactory1(IID_PPV_ARGS(&factory)))) return;
  // Every factory of the process shares this table in dxgi.dll.
  void** table = *reinterpret_cast<void***>(factory.Get());
  void** slot = &table[kCreateSwapChainForHwnd];
  DWORD was = 0;
  if (!::VirtualProtect(slot, sizeof(void*), PAGE_READWRITE, &was)) return;
  original = reinterpret_cast<CreateForHwnd>(*slot);
  *slot = reinterpret_cast<void*>(&CreateSwapChainForHwnd);
  DWORD ignored = 0;
  ::VirtualProtect(slot, sizeof(void*), was, &ignored);
  ::FlushInstructionCache(::GetCurrentProcess(), slot, sizeof(void*));
}

bool Installed() { return original != nullptr; }

void Attach(HWND view) {
  std::lock_guard<std::mutex> guard(lock);
  if (!original) return;
  View& found = views[view];
  found.attached = true;
  Show(view, found);
}

void Detach(HWND view) {
  std::lock_guard<std::mutex> guard(lock);
  views.erase(view);
  if (views.empty()) composed = false;
}

bool Composed() { return composed; }

bool FlutterDeviceRemoved() {
  ComPtr<IDXGISwapChain1> swap_chain;
  {
    std::lock_guard<std::mutex> guard(lock);
    swap_chain = newest;
  }
  if (!swap_chain) return false;
  ComPtr<ID3D11Device> device;
  if (FAILED(swap_chain->GetDevice(IID_PPV_ARGS(&device))) || !device) {
    return false;
  }
  // S_OK while the device works; DXGI_ERROR_DEVICE_REMOVED, _RESET,
  // _HUNG and the like once it is gone, which it stays.
  return FAILED(device->GetDeviceRemovedReason());
}

}  // namespace flutter_composition
