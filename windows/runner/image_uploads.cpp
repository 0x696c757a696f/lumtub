#include "image_uploads.h"

#include <windows.h>

#include <algorithm>
#include <array>
#include <cstdint>
#include <cstring>
#include <functional>

// Skia's engine uploads each decoded picture to the GPU on the IO thread,
// through a second EGL context that shares ANGLE's Direct3D 11 device with
// the raster thread, and the raster thread then wraps that texture for
// drawing (SkImages::CrossContextTextureFromPixmap). On Flutter 3.50.2 this
// still races: the raster thread's Skia resource cache was found holding a
// texture already released, and the app ended while the home page loaded
// its pictures (lumtub#443, again after 0.2.90 protected the device):
// access violation reading 0x20 in GrGpuResource::release, or Skia's abort
// in GrResourceCache::insertResource, both under
// GrGLGpu::onWrapBackendTexture. Device multithread protection cannot help,
// because the shared state is Skia's, not Direct3D's.
//
// The engine handles a missing resource context: pictures stay in memory
// as decoded and the raster thread uploads them when it first draws them,
// with one context and one thread. The engine makes that context through
// the Windows embedder's make_resource_current callback
// (flutter_windows_engine.cc), which this makes return false before the
// engine starts. The callback is found by its code, which names the
// engine's EGL manager and its resource_context() slot; when the code is
// not found exactly once (another engine version), nothing is changed and
// the log says so. LUMTUB_IO_UPLOADS=1 keeps the engine's own way.

namespace {

#if defined(_M_ARM64)

// make_resource_current's body in flutter_windows.dll of Flutter 3.50
// (MSVC, ARM64), one instruction a word: save x19 and the frame; load
// host->egl_manager() and return false when null; call
// Manager::resource_context() (the slot at 0x20) and then
// Context::MakeCurrent() through the Control Flow Guard check. A mask keeps
// the bits that are the same in every build (offsets and pages differ).
struct Word {
  uint32_t value;
  uint32_t mask;
};
constexpr uint32_t kAll = 0xFFFFFFFF;
constexpr uint32_t kOffset = 0xFFC003FF;  // ldr with any 12-bit offset
constexpr std::array<Word, 21> kCallback = {{
    {0xF81E0FF3, kAll},        // str x19, [sp, #-0x20]!
    {0xA900FBFD, kAll},        // stp x29, x30, [sp, #0x8]
    {0x910023FD, kAll},        // add x29, sp, #0x8
    {0xF9400000, kOffset},     // ldr x0, [x0, #egl_manager_]
    {0xB4000000, 0xFF00001F},  // cbz x0, return_false
    {0xF9400008, kAll},        // ldr x8, [x0]
    {0x90000013, 0x9F00001F},  // adrp x19, guard page
    {0xF940110F, kAll},        // ldr x15, [x8, #0x20]: resource_context()
    {0xF9400268, kOffset},     // ldr x8, [x19, #guard check]
    {0xD63F0100, kAll},        // blr x8
    {0xD63F01E0, kAll},        // blr x15
    {0xF9400009, kAll},        // ldr x9, [x0]
    {0xF9400268, kOffset},     // ldr x8, [x19, #guard check]
    {0xF940052F, kAll},        // ldr x15, [x9, #0x8]: MakeCurrent()
    {0xD63F0100, kAll},        // blr x8
    {0xA940FBFD, kAll},        // ldp x29, x30, [sp, #0x8]
    {0xF84207F3, kAll},        // ldr x19, [sp], #0x20
    {0xD61F01E0, kAll},        // br x15
    {0xA940FBFD, kAll},        // return_false: ldp x29, x30, [sp, #0x8]
    {0xF84207F3, kAll},        // ldr x19, [sp], #0x20
    {0xD65F03C0, kAll},        // ret
}};

// mov w0, #0 / ret: the callback says no resource context can be made.
constexpr std::array<uint8_t, 8> kReturnFalse = {0x00, 0x00, 0x80, 0x52,
                                                 0xC0, 0x03, 0x5F, 0xD6};

uint32_t WordAt(const uint8_t* code, size_t index) {
  uint32_t word = 0;
  std::memcpy(&word, code + 4 * index, sizeof(word));
  return word;
}

// The callback's code, when it is in [code, code + size) exactly once.
// Linear in the size of the code (about 15 MiB): one compare a word,
// whole matches only where the resource_context() load is.
uint8_t* FindCallback(const uint8_t* code, size_t size) {
  const size_t words = size / 4;
  if (words < kCallback.size()) return nullptr;
  const uint8_t* found = nullptr;
  for (size_t i = 0; i + kCallback.size() <= words; ++i) {
    if (WordAt(code, i + 7) != kCallback[7].value) continue;
    bool same = true;
    for (size_t k = 0; k < kCallback.size() && same; ++k) {
      same = (WordAt(code, i + k) & kCallback[k].mask) == kCallback[k].value;
    }
    if (!same) continue;
    if (found != nullptr) return nullptr;
    found = code + 4 * i;
  }
  return const_cast<uint8_t*>(found);
}

#else

// make_resource_current's body in flutter_windows.dll of Flutter 3.50
// (MSVC, x64):
//   sub rsp, 28h
//   mov rcx, [rcx + egl_manager_]          ; host->egl_manager()
//   test rcx, rcx / je return_false
//   mov rax, [rcx] / mov rax, [rax + 20h]  ; Manager::resource_context()
//   call [__guard_dispatch_icall_fptr]
//   mov rcx, [rax] / mov rdx, [rcx + 8]    ; Context::MakeCurrent()
//   mov rcx, rax / mov rax, rdx / add rsp, 28h
//   jmp [__guard_dispatch_icall_fptr]
//   return_false: xor eax, eax / add rsp, 28h / ret
// -1 marks a byte that differs between builds (offsets and addresses).
constexpr std::array<int, 60> kCallback = {
    0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x89, -1,   -1,   -1,   -1,   0x48,
    0x85, 0xC9, 0x74, 0x25, 0x48, 0x8B, 0x01, 0x48, 0x8B, 0x40, 0x20, 0xFF,
    0x15, -1,   -1,   -1,   -1,   0x48, 0x8B, 0x08, 0x48, 0x8B, 0x51, 0x08,
    0x48, 0x89, 0xC1, 0x48, 0x89, 0xD0, 0x48, 0x83, 0xC4, 0x28, 0x48, 0xFF,
    0x25, -1,   -1,   -1,   -1,   0x31, 0xC0, 0x48, 0x83, 0xC4, 0x28, 0xC3};

// The longest run without a changing byte, looked for first.
constexpr size_t kAnchorAt = 29;
constexpr size_t kAnchorLength = 20;

// xor eax, eax / ret: the callback says no resource context can be made.
constexpr std::array<uint8_t, 3> kReturnFalse = {0x31, 0xC0, 0xC3};

bool Matches(const uint8_t* code) {
  for (size_t i = 0; i < kCallback.size(); ++i) {
    if (kCallback[i] >= 0 && code[i] != static_cast<uint8_t>(kCallback[i])) {
      return false;
    }
  }
  return true;
}

// The callback's code, when it is in [code, code + size) exactly once.
uint8_t* FindCallback(const uint8_t* code, size_t size) {
  if (size < kCallback.size()) return nullptr;
  std::array<uint8_t, kAnchorLength> anchor{};
  for (size_t i = 0; i < kAnchorLength; ++i) {
    anchor[i] = static_cast<uint8_t>(kCallback[kAnchorAt + i]);
  }
  const std::boyer_moore_horspool_searcher search(anchor.begin(), anchor.end());
  const uint8_t* const end = code + size;
  const uint8_t* found = nullptr;
  // Linear in the size of the code (about 16 MiB): each anchor found is
  // checked against the whole pattern once.
  for (const uint8_t* from = code + kAnchorAt; from < end;) {
    const uint8_t* at = std::search(from, end, search);
    if (at == end) break;
    const uint8_t* candidate = at - kAnchorAt;
    if (candidate + kCallback.size() <= end && Matches(candidate)) {
      if (found != nullptr) return nullptr;
      found = candidate;
    }
    from = at + 1;
  }
  return const_cast<uint8_t*>(found);
}

#endif

// The engine's executable code: the .text section of the loaded module.
bool CodeOf(HMODULE module, const uint8_t** start, size_t* size) {
  const auto* base = reinterpret_cast<const uint8_t*>(module);
  const auto* dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(base);
  if (dos->e_magic != IMAGE_DOS_SIGNATURE) return false;
  const auto* nt =
      reinterpret_cast<const IMAGE_NT_HEADERS*>(base + dos->e_lfanew);
  if (nt->Signature != IMAGE_NT_SIGNATURE) return false;
  const IMAGE_SECTION_HEADER* section = IMAGE_FIRST_SECTION(nt);
  for (WORD i = 0; i < nt->FileHeader.NumberOfSections; ++i, ++section) {
    if (std::memcmp(section->Name, ".text", 6) != 0) continue;
    if (section->VirtualAddress >= nt->OptionalHeader.SizeOfImage) {
      return false;
    }
    *start = base + section->VirtualAddress;
    // The mapped size, never past the image.
    *size = std::min<size_t>(
        section->Misc.VirtualSize,
        nt->OptionalHeader.SizeOfImage - section->VirtualAddress);
    return true;
  }
  return false;
}

bool Patch(uint8_t* target) {
  DWORD was = 0;
  if (!::VirtualProtect(target, kReturnFalse.size(), PAGE_EXECUTE_READWRITE,
                        &was)) {
    return false;
  }
  std::memcpy(target, kReturnFalse.data(), kReturnFalse.size());
  DWORD ignored = 0;
  ::VirtualProtect(target, kReturnFalse.size(), was, &ignored);
  ::FlushInstructionCache(::GetCurrentProcess(), target, kReturnFalse.size());
  return true;
}

}  // namespace

void KeepImageUploadsOnRaster() {
  char setting[8] = {};
  if (::GetEnvironmentVariableA("LUMTUB_IO_UPLOADS", setting, sizeof(setting)) >
          0 &&
      std::strcmp(setting, "1") == 0) {
    ::SetEnvironmentVariableW(L"LUMTUB_IMAGE_UPLOADS", L"io (asked)");
    return;
  }
  const HMODULE engine = ::GetModuleHandleW(L"flutter_windows.dll");
  const uint8_t* code = nullptr;
  size_t size = 0;
  if (engine == nullptr || !CodeOf(engine, &code, &size)) {
    ::SetEnvironmentVariableW(L"LUMTUB_IMAGE_UPLOADS",
                              L"io (engine not readable)");
    return;
  }
  uint8_t* callback = FindCallback(code, size);
  if (callback == nullptr) {
    ::SetEnvironmentVariableW(L"LUMTUB_IMAGE_UPLOADS",
                              L"io (engine not recognised)");
    return;
  }
  ::SetEnvironmentVariableW(L"LUMTUB_IMAGE_UPLOADS",
                            Patch(callback) ? L"raster" : L"io (not writable)");
}
