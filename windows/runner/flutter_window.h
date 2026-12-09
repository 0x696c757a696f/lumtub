#ifndef RUNNER_FLUTTER_WINDOW_H_
#define RUNNER_FLUTTER_WINDOW_H_

#include <flutter/dart_project.h>
#include <flutter/flutter_view_controller.h>

#include <memory>

#include "win32_window.h"
#include "window_frame.h"
#include "windows_shell.h"

// A window that does nothing but host a Flutter view.
class FlutterWindow : public Win32Window {
 public:
  // Creates a new FlutterWindow hosting a Flutter view running |project|.
  explicit FlutterWindow(const flutter::DartProject& project);
  virtual ~FlutterWindow();

 protected:
  // Win32Window:
  bool OnCreate() override;
  void OnDestroy() override;
  LRESULT MessageHandler(HWND window, UINT const message, WPARAM const wparam,
                         LPARAM const lparam) noexcept override;

 private:
  // The project to run.
  flutter::DartProject project_;

  // The Flutter instance hosted by this window.
  std::unique_ptr<flutter::FlutterViewController> flutter_controller_;

  // Flutter's view, a child window of this one.
  HWND view_ = nullptr;
  // Between WM_ENTERSIZEMOVE and WM_EXITSIZEMOVE.
  bool in_size_move_ = false;

  // The media overlay and tray icon (windows_shell.h).
  std::unique_ptr<WindowsShell> shell_;

  // The app's own title bar (window_frame.h).
  std::unique_ptr<WindowFrame> frame_;
};

#endif  // RUNNER_FLUTTER_WINDOW_H_
