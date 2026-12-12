#ifndef RUNNER_FLUTTER_COMPOSITION_H_
#define RUNNER_FLUTTER_COMPOSITION_H_

#include <windows.h>

// Flutter's engine draws through ANGLE into a swap chain for its view's
// window (DXGI's bit-block transfer model). Windows puts that drawing in the
// top-level window's own surface, which a DirectComposition visual under the
// window (the video plugin's DirectOutput) covers: the player's controls
// would be hidden behind the picture.
//
// This makes the swap chain ANGLE asks for a composition swap chain in a
// DirectComposition visual of the view's window instead (flip model,
// premultiplied alpha), which Windows composites above the window's own
// surface and every visual under it. Flutter's drawing then covers the
// video where it draws, and the video shows where it leaves the window
// clear.
namespace flutter_composition {

// Before the app's window is made and the engine starts: takes over
// IDXGIFactory2::CreateSwapChainForHwnd for windows of the class Flutter's view
// uses. It always turns on multithread protection for the engine's Direct3D
// device (its raster and IO threads share it); LUMTUB_FLUTTER_COMPOSITION=0,
// or a system without DirectComposition for child windows, leaves the swap
// chains as the engine makes them.
void Install();

// Whether Install took over the swap chains: the app's window is then made
// without a surface of its own (WS_EX_NOREDIRECTIONBITMAP).
bool Installed();

// Once Flutter's view is a child of the app's window: shows its swap chain
// in a visual of the view, and again whenever the engine makes a new one.
void Attach(HWND view);

// Before the view's window goes away.
void Detach(HWND view);

// Whether Flutter's drawing is in a visual above the window's own surface,
// so that a visual under the window shows below it.
bool Composed();

// Whether the Direct3D device Flutter's newest swap chain was made on has
// been removed (a driver update or reset, the GPU taken away): the engine
// can't draw again, and its window shows nothing. False before the engine
// made one, or when Install left the swap chains alone.
bool FlutterDeviceRemoved();

}  // namespace flutter_composition

#endif  // RUNNER_FLUTTER_COMPOSITION_H_
