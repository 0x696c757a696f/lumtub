#include <flutter/dart_project.h>
#include <flutter/flutter_view_controller.h>
#include <flutter_windows.h>
#include <windows.h>
#include <dbghelp.h>

#include <algorithm>
#include <string>
#include <vector>

#include "data_root.h"
#include "flutter_composition.h"
#include "flutter_window.h"
#include "image_uploads.h"
#include "libmpv_loader.h"
#include "utils.h"
#include "window_placement.h"

namespace {

// Where a crash dump goes and the file that turns logging off, worked out
// at start: the filter below runs in a crashing process, where allocating
// can deadlock or fault again, so it only formats into these buffers.
wchar_t crash_directory[MAX_PATH]{};
wchar_t logs_off_file[MAX_PATH]{};
constexpr size_t kCrashDumpsKept = 5;

// Keeps the newest few dumps; the names sort by the time they were written.
void PruneCrashDumps(const std::wstring& logs) {
  std::vector<std::wstring> dumps;
  WIN32_FIND_DATAW found{};
  const HANDLE search =
      ::FindFirstFileW((logs + L"\\lumtub-crash-*.dmp").c_str(), &found);
  if (search == INVALID_HANDLE_VALUE) return;
  do {
    if (!(found.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY))
      dumps.push_back(found.cFileName);
  } while (::FindNextFileW(search, &found));
  ::FindClose(search);
  std::sort(dumps.begin(), dumps.end());
  // One place is left for the next dump.
  for (size_t i = 0; i + kCrashDumpsKept - 1 < dumps.size(); ++i) {
    ::DeleteFileW((logs + L"\\" + dumps[i]).c_str());
  }
}

void PrepareCrashDumps() {
  if (DataRoot().empty()) return;
  const std::wstring logs = DataRoot() + L"\\logs";
  const std::wstring off = DataRoot() + L"\\config\\logs-off";
  // Room is left for the file name added at crash time.
  if (logs.size() + 40 >= MAX_PATH || off.size() >= MAX_PATH) return;
  ::CreateDirectoryW(logs.c_str(), nullptr);
  PruneCrashDumps(logs);
  wcscpy_s(crash_directory, logs.c_str());
  wcscpy_s(logs_off_file, off.c_str());
}

// Writes a small dump of |exception| as lumtub-crash-<time><suffix>.dmp in
// the logs folder, unless logging is turned off.
void WriteDump(EXCEPTION_POINTERS* exception, const wchar_t* suffix) {
  // Logging turned off in the settings (lib/app/settings_actions.dart
  // writes config\logs-off): no crash dump either.
  if (crash_directory[0] == L'\0' ||
      ::GetFileAttributesW(logs_off_file) != INVALID_FILE_ATTRIBUTES) {
    return;
  }

  SYSTEMTIME now{};
  ::GetLocalTime(&now);
  wchar_t path[MAX_PATH]{};
  swprintf_s(path, _countof(path),
             L"%ls\\lumtub-crash-%04u%02u%02u-%02u%02u%02u%ls.dmp",
             crash_directory, now.wYear, now.wMonth, now.wDay, now.wHour,
             now.wMinute, now.wSecond, suffix);
  const HANDLE file =
      ::CreateFileW(path, GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS,
                    FILE_ATTRIBUTE_NORMAL, nullptr);
  if (file == INVALID_HANDLE_VALUE) return;

  MINIDUMP_EXCEPTION_INFORMATION details{};
  details.ThreadId = ::GetCurrentThreadId();
  details.ExceptionPointers = exception;
  details.ClientPointers = FALSE;
  ::MiniDumpWriteDump(
      ::GetCurrentProcess(), ::GetCurrentProcessId(), file,
      static_cast<MINIDUMP_TYPE>(MiniDumpNormal | MiniDumpWithThreadInfo),
      &details, nullptr, nullptr);
  ::CloseHandle(file);
}

LONG WINAPI WriteCrashDump(EXCEPTION_POINTERS* exception) {
  WriteDump(exception, L"");
  return EXCEPTION_CONTINUE_SEARCH;
}

// A fault inside a window message (a mouse move, a hit test, an
// accessibility request) ends the process as 0xC000041D without reaching
// the filter above, and so does a fast fail; neither leaves a dump. So
// the first fault of each run is dumped when it happens, before anyone
// handles it, marked "-early". Most runs have none; a driver or a library
// that handles a fault of its own costs one dump per run at most. The next
// start reports it only when this run did not exit normally
// (crates/lumtub-platform/src/last_run.rs).
constexpr DWORD kHeapCorruption = 0xC0000374;  // STATUS_HEAP_CORRUPTION

LONG WINAPI WriteFirstFault(EXCEPTION_POINTERS* exception) {
  static LONG written = 0;
  const DWORD code = exception && exception->ExceptionRecord
                         ? exception->ExceptionRecord->ExceptionCode
                         : 0;
  // Stack overflow is left out: the thread has no stack left to write with.
  const bool serious = code == EXCEPTION_ACCESS_VIOLATION ||
                       code == EXCEPTION_ILLEGAL_INSTRUCTION ||
                       code == EXCEPTION_PRIV_INSTRUCTION ||
                       code == kHeapCorruption;
  if (serious && ::InterlockedCompareExchange(&written, 1, 0) == 0) {
    WriteDump(exception, L"-early");
  }
  return EXCEPTION_CONTINUE_SEARCH;
}

// The graphics card chosen in the settings (lib/app/settings_actions.dart
// writes config\gpu.txt); without the file Windows decides, as it does
// for an app listed in its own graphics settings.
std::string ReadGpuPreference() {
  if (DataRoot().empty()) return "";
  const std::wstring path = DataRoot() + L"\\config\\gpu.txt";
  const HANDLE file =
      ::CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr,
                    OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
  if (file == INVALID_HANDLE_VALUE) return "";
  char buffer[64]{};
  DWORD read = 0;
  ::ReadFile(file, buffer, sizeof(buffer) - 1, &read, nullptr);
  ::CloseHandle(file);
  std::string value(buffer, read);
  while (!value.empty() && (value.back() == '\n' || value.back() == '\r' ||
                            value.back() == ' ')) {
    value.pop_back();
  }
  return value;
}

// Skia draws through ANGLE, which compiles every shader with the system's
// Direct3D compiler, and the Windows engine keeps no shader cache: each
// start compiled them all again, so the first seconds stuttered. The
// stand-in compiler in shader-cache\ keeps what it compiles under the data
// folder; ANGLE takes it because a compiler of that name is loaded already.
// Without it, or when it cannot be used, ANGLE loads the system's own.
void UseShaderCache() {
  if (DataRoot().empty()) return;
  wchar_t exe[MAX_PATH]{};
  const DWORD length = ::GetModuleFileNameW(nullptr, exe, MAX_PATH);
  if (length == 0 || length >= MAX_PATH) return;
  std::wstring folder(exe, length);
  folder.resize(folder.find_last_of(L'\\') + 1);
  const std::wstring library = folder + L"shader-cache\\d3dcompiler_47.dll";
  if (::GetFileAttributesW(library.c_str()) == INVALID_FILE_ATTRIBUTES) return;
  const HMODULE cache = ::LoadLibraryExW(
      library.c_str(), nullptr,
      LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
  if (cache == nullptr) return;
  using Open = BOOL(WINAPI*)(const wchar_t*);
  const auto open =
      reinterpret_cast<Open>(::GetProcAddress(cache, "LumtubShaderCacheOpen"));
  const std::wstring kept = DataRoot() + L"\\cache\\shaders";
  if (open == nullptr || !open(kept.c_str())) {
    ::FreeLibrary(cache);
    return;
  }
  // lib/main.dart says in the log whether it is in use.
  ::SetEnvironmentVariableW(L"LUMTUB_SHADER_CACHE", kept.c_str());
}

}  // namespace

// DLLs load only from Lumtub's own folder, System32 and folders added
// with AddDllDirectory, never from the current folder or PATH, where a
// planted DLL of the same name would run inside Lumtub. Images from
// network shares or with a low integrity label are refused.
void HardenProcess() {
  ::SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_APPLICATION_DIR |
                             LOAD_LIBRARY_SEARCH_SYSTEM32 |
                             LOAD_LIBRARY_SEARCH_USER_DIRS);
  ::SetDllDirectoryW(L"");
  PROCESS_MITIGATION_IMAGE_LOAD_POLICY images{};
  images.NoRemoteImages = 1;
  images.NoLowMandatoryLabelImages = 1;
  ::SetProcessMitigationPolicy(ProcessImageLoadPolicy, &images, sizeof(images));
}

int APIENTRY wWinMain(_In_ HINSTANCE instance, _In_opt_ HINSTANCE prev,
                      _In_ wchar_t* command_line, _In_ int show_command) {
  HardenProcess();

  // Attach to console when present (e.g., 'flutter run') or create a
  // new console when running with a debugger.
  if (!::AttachConsole(ATTACH_PARENT_PROCESS) && ::IsDebuggerPresent()) {
    CreateAndAttachConsole();
  }

  // Before anything reads or writes its files: the portable package keeps
  // them next to the executable.
  DataRoot();

  // Dart errors are logged in main.dart. This catches process-level failures
  // from the Windows runner, libmpv, ANGLE, or a graphics driver and keeps a
  // small stack dump beside the normal app logs for the next diagnosis.
  PrepareCrashDumps();
  ::SetUnhandledExceptionFilter(WriteCrashDump);
  ::AddVectoredExceptionHandler(0, WriteFirstFault);

  // Restarting: the old process started this one and is ending; wait for it
  // so its single-instance lock is gone.
  if (const wchar_t* after = command_line
                                 ? ::wcsstr(command_line, L"--restart-after=")
                                 : nullptr) {
    const DWORD pid = static_cast<DWORD>(::wcstoul(after + 16, nullptr, 10));
    if (HANDLE old = ::OpenProcess(SYNCHRONIZE, FALSE, pid)) {
      ::WaitForSingleObject(old, 15000);
      ::CloseHandle(old);
    }
  }

  // One Lumtub per data folder: two would overwrite each other's settings
  // and library. A second start brings the running one to the front. The
  // handle stays open for the life of the process.
  const std::wstring lock_name =
      L"Local\\Lumtub-" + std::to_wstring(DataRootTag());
  HANDLE single_instance = ::CreateMutexW(nullptr, FALSE, lock_name.c_str());
  if (single_instance != nullptr && ::GetLastError() == ERROR_ALREADY_EXISTS) {
    ::AllowSetForegroundWindow(ASFW_ANY);
    ::PostMessageW(HWND_BROADCAST, ::RegisterWindowMessageW(kShowWindowMessage),
                   static_cast<WPARAM>(DataRootTag()), 0);
    ::CloseHandle(single_instance);
    return EXIT_SUCCESS;
  }

  // Initialize COM, so that it is available for use in the library and/or
  // plugins.
  ::CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);

  // Before anything loads the system's shader compiler.
  UseShaderCache();

  // Before the engine starts and plugins load.
  LoadPreferredLibmpv();

  // Before the engine makes its IO thread's GL context.
  KeepImageUploadsOnRaster();

  flutter::DartProject project(L"data");

  // With Impeller, media_kit's video texture flashes black
  // on some GPUs (flutter/flutter#188635, #191050, #191069).
  project.set_impeller_switch(flutter::ImpellerSwitch::Disabled);

  // The video plugin draws on the adapter the engine uses, so this one
  // choice moves both; the core's decoder probe reads LUMTUB_GPU to ask
  // the same adapter.
  const std::string gpu = ReadGpuPreference();
  if (gpu == "low-power") {
    project.set_gpu_preference(flutter::GpuPreference::LowPowerPreference);
    ::SetEnvironmentVariableW(L"LUMTUB_GPU", L"low-power");
  } else if (gpu == "high-performance") {
    project.set_gpu_preference(
        flutter::GpuPreference::HighPerformancePreference);
    ::SetEnvironmentVariableW(L"LUMTUB_GPU", L"high-performance");
  }

  std::vector<std::string> command_line_arguments = GetCommandLineArguments();

  project.set_dart_entrypoint_arguments(std::move(command_line_arguments));

  // Before the window and the engine's first swap chain.
  flutter_composition::Install();

  FlutterWindow window(project);
  // Open centred on the primary monitor's work area, in logical pixels.
  RECT work_area{};
  ::SystemParametersInfo(SPI_GETWORKAREA, 0, &work_area, 0);
  const double scale_factor = FlutterDesktopGetDpiForMonitor(::MonitorFromPoint(
                                  POINT{0, 0}, MONITOR_DEFAULTTOPRIMARY)) /
                              96.0;
  const int work_width =
      static_cast<int>((work_area.right - work_area.left) / scale_factor);
  const int work_height =
      static_cast<int>((work_area.bottom - work_area.top) / scale_factor);
  const int width = std::min(1280, std::max(work_width - 40, 640));
  const int height = std::min(800, std::max(work_height - 40, 480));
  const int left = static_cast<int>(work_area.left / scale_factor) +
                   std::max((work_width - width) / 2, 0);
  const int top = static_cast<int>(work_area.top / scale_factor) +
                  std::max((work_height - height) / 2, 0);
  Win32Window::Point origin(static_cast<unsigned int>(left),
                            static_cast<unsigned int>(top));
  Win32Window::Size size(static_cast<unsigned int>(width),
                         static_cast<unsigned int>(height));
  if (!window.Create(L"Lumtub", origin, size)) {
    return EXIT_FAILURE;
  }
  window.SetStartMaximized(RestoreWindowPlacement(window.GetHandle()));
  window.SetQuitOnClose(true);

  ::MSG msg;
  while (::GetMessage(&msg, nullptr, 0, 0)) {
    ::TranslateMessage(&msg);
    ::DispatchMessage(&msg);
  }

  ::CoUninitialize();
  return EXIT_SUCCESS;
}
