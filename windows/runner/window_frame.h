#ifndef RUNNER_WINDOW_FRAME_H_
#define RUNNER_WINDOW_FRAME_H_

#include <windows.h>

#include <flutter/binary_messenger.h>
#include <flutter/encodable_value.h>
#include <flutter/method_channel.h>

#include <memory>
#include <optional>
#include <vector>

// The app's own title bar (lib/window_frame.dart, channel
// "lumtub/window_frame"): the system caption is removed, Flutter draws the
// bar, and this answers the hit tests that make it draggable, snappable and
// the maximize button a Windows 11 snap-layout target.
class WindowFrame {
 public:
  WindowFrame(HWND window, flutter::BinaryMessenger* messenger);
  ~WindowFrame();

  // Handles the frame's window messages (before Flutter sees them); returns
  // true, with the result in |result|, when it did.
  bool HandleMessage(UINT message, WPARAM wparam, LPARAM lparam,
                     LRESULT* result);

  // The video's width over height while filling the window (铺满窗口) keeps the
  // window in its shape (WindowFrame.keepVideoShape in lib/window_frame.dart),
  // else 0.
  double VideoAspect() const { return video_aspect_; }

  // Flutter's view is a child window covering the whole client area, so
  // the hit tests for the bar reach it, not the frame. Hooked here, it
  // lets the bar's parts through to the frame.
  void AttachView(HWND view);

 private:
  // A rectangle in logical pixels, from the client area's top left.
  struct Box {
    double left = 0, top = 0, right = 0, bottom = 0;
  };

  void HandleCall(
      const flutter::MethodCall<flutter::EncodableValue>& call,
      std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>> result);
  void Send(const char* method, flutter::EncodableValue argument);
  void SetCustom(bool on);
  // Lets the desktop show where Flutter leaves the window clear, blurred
  // when |blur| and the system can; answers what it managed.
  flutter::EncodableValue SetDesktopGlass(bool on, bool dark, bool blur,
                                          DWORD tint);
  // The system blur behind the window: acrylic, the older blur or none.
  void ApplyBlur(bool moving);
  // Sizes Flutter's view to the client area, which a frame change alters
  // without a WM_SIZE.
  void FitView();
  // Writes a click the caption took to the app's log, for the first few.
  void TraceCaptionClick(LPARAM lparam);
  void ApplyMargins();
  // Gives the window the video's shape, |aspect| > 0, and keeps it while
  // it is resized; 0 lets the shape go and puts back the size it had.
  void KeepVideoShape(double aspect);
  // Sets the client area's height from its width and the video's shape,
  // both smaller when it would not fit on the screen.
  void FitToVideo();
  // Moves and sizes the window, kept inside its monitor's work area.
  void PlaceInWorkArea(LONG left, LONG top, LONG width, LONG height);
  bool Active() const;
  LRESULT HitTest(LPARAM lparam);
  static LRESULT CALLBACK ViewProc(HWND view, UINT message, WPARAM wparam,
                                   LPARAM lparam, UINT_PTR id, DWORD_PTR data);
  void SetButton(int state);
  // Hides the pointer while it rests in |area| of Flutter's view, until it
  // moves (see WindowFrame.hidePointer in lib/window_frame.dart).
  void HidePointer(const flutter::EncodableValue* area);
  // The pointer moved since HidePointer: shows it again unless Flutter set
  // another one meanwhile.
  void PointerMoved();
  void ReportMaximized(bool maximized);
  void ReportActive(bool active);

  HWND window_;
  HWND view_ = nullptr;
  std::unique_ptr<flutter::MethodChannel<flutter::EncodableValue>> channel_;
  bool custom_ = false;
  bool glass_ = false;
  bool glass_blur_ = false;
  // An HDR video shows in a visual under the window (media_kit_video's
  // direct_output.h): the window lets the box Flutter leaves clear through.
  bool video_hole_ = false;
  // 0xAARRGGBB laid over the blur before Windows 11 (SetAccent).
  DWORD glass_frost_ = 0;
  double caption_height_ = 0;
  bool has_maximize_ = false;
  Box maximize_;
  std::vector<Box> interactive_;
  int button_state_ = 0;
  bool tracking_ = false;
  bool maximized_ = false;
  bool active_ = true;
  int traces_ = 0;
  double video_aspect_ = 0;
  // The window's size before it took the video's shape.
  std::optional<SIZE> size_before_;
  bool pointer_hidden_ = false;
  POINT hidden_at_ = {};
};

#endif  // RUNNER_WINDOW_FRAME_H_
