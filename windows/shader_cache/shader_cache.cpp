// Stands in for the system's Direct3D shader compiler and keeps what it
// compiles on disk, so the next start reads a shader instead of compiling
// it. Skia draws through ANGLE on Windows, and ANGLE turns each of its GL
// programs into HLSL for D3DCompile; the Windows engine keeps no shader
// cache, so every start compiled them all again, which is what made the
// first seconds of each start stutter.
//
// Each kept shader is a file named after the SHA-256 of everything that
// went into compiling it (the source, macros, entry point, target, flags
// and the compiler's own version), holding the bytecode and its SHA-256.
// A file that does not match is compiled again and replaced. Only
// compilations without an include handler are kept: anything else is
// passed straight through, as are all the other functions.

#include <windows.h>
#include <bcrypt.h>
// The functions below are this module's own, of the same names.
#pragma warning(disable : 4273)
#include <d3dcompiler.h>

#include <atomic>
#include <cstring>
#include <string>
#include <vector>

namespace {

HMODULE real_compiler = nullptr;
std::wstring folder;
BCRYPT_ALG_HANDLE sha256 = nullptr;
// The compiler's size and time, so a Windows update that changes it
// starts the shaders afresh.
std::string compiler_version;
std::atomic<unsigned> temp_counter{0};

constexpr char kMagic[8] = {'L', 'T', 'S', 'H', 'D', 'R', '0', '1'};
constexpr size_t kDigest = 32;
constexpr size_t kHeader =
    sizeof(kMagic) + sizeof(unsigned long long) + kDigest;
// Larger answers are compiled every time rather than kept.
constexpr size_t kLargest = 8u << 20;
// More files than any run of Lumtub makes: past it the folder is emptied.
constexpr size_t kMostFiles = 6000;

template <typename F>
F Real(const char* name) {
  if (real_compiler == nullptr) return nullptr;
  return reinterpret_cast<F>(::GetProcAddress(real_compiler, name));
}

class Hasher {
 public:
  Hasher() {
    if (sha256 != nullptr && BCRYPT_SUCCESS(::BCryptCreateHash(
                                 sha256, &hash_, nullptr, 0, nullptr, 0, 0))) {
      ok_ = true;
    }
  }
  ~Hasher() {
    if (hash_ != nullptr) ::BCryptDestroyHash(hash_);
  }
  Hasher(const Hasher&) = delete;
  Hasher& operator=(const Hasher&) = delete;

  void Add(const void* data, size_t size) {
    // Each part is preceded by its length, so parts cannot run together.
    unsigned long long length = size;
    Feed(&length, sizeof(length));
    Feed(data, size);
  }
  void Add(const char* text) {
    Add(text == nullptr ? "" : text, text == nullptr ? 0 : std::strlen(text));
    const unsigned char present = text == nullptr ? 0 : 1;
    Feed(&present, 1);
  }
  bool Finish(unsigned char* digest) {
    return ok_ && BCRYPT_SUCCESS(::BCryptFinishHash(
                      hash_, digest, static_cast<ULONG>(kDigest), 0));
  }

 private:
  void Feed(const void* data, size_t size) {
    const auto* bytes = static_cast<const unsigned char*>(data);
    while (ok_ && size > 0) {
      const ULONG part =
          static_cast<ULONG>(size > 0x40000000 ? 0x40000000 : size);
      ok_ = BCRYPT_SUCCESS(
          ::BCryptHashData(hash_, const_cast<PUCHAR>(bytes), part, 0));
      bytes += part;
      size -= part;
    }
  }

  BCRYPT_HASH_HANDLE hash_ = nullptr;
  bool ok_ = false;
};

bool Digest(const void* data, size_t size, unsigned char* digest) {
  Hasher hasher;
  hasher.Add(data, size);
  return hasher.Finish(digest);
}

std::wstring FileFor(const unsigned char* key) {
  static const wchar_t kHex[] = L"0123456789abcdef";
  std::wstring name = folder + L"\\";
  for (size_t i = 0; i < kDigest; ++i) {
    name += kHex[key[i] >> 4];
    name += kHex[key[i] & 15];
  }
  return name + L".bin";
}

bool ReadKept(const std::wstring& path, ID3DBlob** code) {
  const HANDLE file =
      ::CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr,
                    OPEN_EXISTING, FILE_FLAG_SEQUENTIAL_SCAN, nullptr);
  if (file == INVALID_HANDLE_VALUE) return false;
  std::vector<unsigned char> bytes;
  LARGE_INTEGER size{};
  const bool sized = ::GetFileSizeEx(file, &size) != FALSE;
  const unsigned long long file_size =
      sized && size.QuadPart > 0
          ? static_cast<unsigned long long>(size.QuadPart)
          : 0;
  bool read = file_size > kHeader && file_size <= kHeader + kLargest;
  if (read) {
    bytes.resize(static_cast<size_t>(file_size));
    DWORD got = 0;
    read = ::ReadFile(file, bytes.data(), static_cast<DWORD>(bytes.size()),
                      &got, nullptr) &&
           got == bytes.size();
  }
  ::CloseHandle(file);
  if (!read || std::memcmp(bytes.data(), kMagic, sizeof(kMagic)) != 0) {
    return false;
  }
  unsigned long long length = 0;
  std::memcpy(&length, bytes.data() + sizeof(kMagic), sizeof(length));
  if (length != bytes.size() - kHeader) return false;
  const unsigned char* body = bytes.data() + kHeader;
  unsigned char digest[kDigest];
  if (!Digest(body, static_cast<size_t>(length), digest) ||
      std::memcmp(digest, bytes.data() + sizeof(kMagic) + sizeof(length),
                  kDigest) != 0) {
    return false;
  }
  const auto create = Real<decltype(&D3DCreateBlob)>("D3DCreateBlob");
  ID3DBlob* blob = nullptr;
  if (create == nullptr || FAILED(create(static_cast<SIZE_T>(length), &blob)) ||
      blob == nullptr) {
    return false;
  }
  std::memcpy(blob->GetBufferPointer(), body, static_cast<size_t>(length));
  *code = blob;
  return true;
}

void Keep(const std::wstring& path, ID3DBlob* code) {
  const size_t length = code->GetBufferSize();
  if (length == 0 || length > kLargest) return;
  std::vector<unsigned char> bytes(kHeader + length);
  std::memcpy(bytes.data(), kMagic, sizeof(kMagic));
  const unsigned long long size = length;
  std::memcpy(bytes.data() + sizeof(kMagic), &size, sizeof(size));
  std::memcpy(bytes.data() + kHeader, code->GetBufferPointer(), length);
  if (!Digest(bytes.data() + kHeader, length,
              bytes.data() + sizeof(kMagic) + sizeof(size))) {
    return;
  }
  // Written beside and then moved into place, so a reader never sees half
  // a file.
  const std::wstring temp = path + L"." +
                            std::to_wstring(::GetCurrentProcessId()) + L"-" +
                            std::to_wstring(temp_counter++) + L".tmp";
  const HANDLE file =
      ::CreateFileW(temp.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS,
                    FILE_ATTRIBUTE_NORMAL, nullptr);
  if (file == INVALID_HANDLE_VALUE) return;
  DWORD written = 0;
  const bool ok =
      ::WriteFile(file, bytes.data(), static_cast<DWORD>(bytes.size()),
                  &written, nullptr) &&
      written == bytes.size();
  ::CloseHandle(file);
  if (!ok ||
      !::MoveFileExW(temp.c_str(), path.c_str(), MOVEFILE_REPLACE_EXISTING)) {
    ::DeleteFileW(temp.c_str());
  }
}

// Empties the folder when it holds more than a run of Lumtub ever needs,
// and removes what an interrupted write left.
void Tidy() {
  std::vector<std::wstring> kept;
  std::vector<std::wstring> partial;
  WIN32_FIND_DATAW found{};
  const HANDLE search = ::FindFirstFileW((folder + L"\\*").c_str(), &found);
  if (search == INVALID_HANDLE_VALUE) return;
  do {
    if (found.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) continue;
    const std::wstring name = found.cFileName;
    if (name.size() > 4 && name.compare(name.size() - 4, 4, L".tmp") == 0) {
      partial.push_back(name);
    } else {
      kept.push_back(name);
    }
  } while (::FindNextFileW(search, &found));
  ::FindClose(search);
  for (const auto& name : partial)
    ::DeleteFileW((folder + L"\\" + name).c_str());
  if (kept.size() <= kMostFiles) return;
  for (const auto& name : kept) ::DeleteFileW((folder + L"\\" + name).c_str());
}

}  // namespace

// Called once by the runner before the engine starts: loads the system's
// compiler and keeps shaders in |cache_folder|. Returns FALSE, keeping
// nothing, when the compiler or the folder cannot be used; the runner then
// unloads this module so ANGLE loads the system's compiler itself.
extern "C" BOOL WINAPI LumtubShaderCacheOpen(const wchar_t* cache_folder) {
  if (real_compiler != nullptr) return TRUE;
  if (cache_folder == nullptr || cache_folder[0] == L'\0') return FALSE;
  wchar_t system[MAX_PATH]{};
  const UINT length = ::GetSystemDirectoryW(system, MAX_PATH);
  if (length == 0 || length >= MAX_PATH - 32) return FALSE;
  const std::wstring path = std::wstring(system) + L"\\d3dcompiler_47.dll";
  const HMODULE compiler = ::LoadLibraryExW(
      path.c_str(), nullptr,
      LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
  HMODULE self = nullptr;
  ::GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                           GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                       reinterpret_cast<LPCWSTR>(&LumtubShaderCacheOpen),
                       &self);
  if (compiler == nullptr || compiler == self ||
      ::GetProcAddress(compiler, "D3DCompile") == nullptr ||
      ::GetProcAddress(compiler, "D3DCreateBlob") == nullptr) {
    if (compiler != nullptr && compiler != self) ::FreeLibrary(compiler);
    return FALSE;
  }
  WIN32_FILE_ATTRIBUTE_DATA facts{};
  if (!::GetFileAttributesExW(path.c_str(), GetFileExInfoStandard, &facts)) {
    ::FreeLibrary(compiler);
    return FALSE;
  }
  compiler_version = std::to_string(facts.nFileSizeLow) + "-" +
                     std::to_string(facts.nFileSizeHigh) + "-" +
                     std::to_string(facts.ftLastWriteTime.dwLowDateTime) + "-" +
                     std::to_string(facts.ftLastWriteTime.dwHighDateTime);
  folder = cache_folder;
  while (!folder.empty() && (folder.back() == L'\\' || folder.back() == L'/')) {
    folder.pop_back();
  }
  // On the first start the data folder's cache folder may not exist yet.
  for (size_t at = folder.find(L'\\', 3); at != std::wstring::npos;
       at = folder.find(L'\\', at + 1)) {
    ::CreateDirectoryW(folder.substr(0, at).c_str(), nullptr);
  }
  ::CreateDirectoryW(folder.c_str(), nullptr);
  const DWORD attributes = ::GetFileAttributesW(folder.c_str());
  if (attributes == INVALID_FILE_ATTRIBUTES ||
      !(attributes & FILE_ATTRIBUTE_DIRECTORY) ||
      !BCRYPT_SUCCESS(::BCryptOpenAlgorithmProvider(
          &sha256, BCRYPT_SHA256_ALGORITHM, nullptr, 0))) {
    ::FreeLibrary(compiler);
    return FALSE;
  }
  Tidy();
  real_compiler = compiler;
  return TRUE;
}

extern "C" {

HRESULT WINAPI D3DCompile(LPCVOID src, SIZE_T src_size, LPCSTR source_name,
                          const D3D_SHADER_MACRO* defines, ID3DInclude* include,
                          LPCSTR entrypoint, LPCSTR target, UINT flags1,
                          UINT flags2, ID3DBlob** code, ID3DBlob** errors) {
  const auto compile = Real<decltype(&D3DCompile)>("D3DCompile");
  if (compile == nullptr) return E_FAIL;
  if (include != nullptr || code == nullptr || src == nullptr) {
    return compile(src, src_size, source_name, defines, include, entrypoint,
                   target, flags1, flags2, code, errors);
  }
  unsigned char key[kDigest];
  Hasher hasher;
  hasher.Add(compiler_version.data(), compiler_version.size());
  hasher.Add(src, src_size);
  hasher.Add(source_name);
  for (const D3D_SHADER_MACRO* macro = defines;
       macro != nullptr && macro->Name != nullptr; ++macro) {
    hasher.Add(macro->Name);
    hasher.Add(macro->Definition);
  }
  hasher.Add(entrypoint);
  hasher.Add(target);
  hasher.Add(&flags1, sizeof(flags1));
  hasher.Add(&flags2, sizeof(flags2));
  if (!hasher.Finish(key)) {
    return compile(src, src_size, source_name, defines, include, entrypoint,
                   target, flags1, flags2, code, errors);
  }
  const std::wstring path = FileFor(key);
  if (ReadKept(path, code)) {
    if (errors != nullptr) *errors = nullptr;
    return S_OK;
  }
  const HRESULT result =
      compile(src, src_size, source_name, defines, include, entrypoint, target,
              flags1, flags2, code, errors);
  if (SUCCEEDED(result) && *code != nullptr) Keep(path, *code);
  return result;
}

HRESULT WINAPI D3DCompile2(LPCVOID src, SIZE_T src_size, LPCSTR source_name,
                           const D3D_SHADER_MACRO* defines,
                           ID3DInclude* include, LPCSTR entrypoint,
                           LPCSTR target, UINT flags1, UINT flags2,
                           UINT secondary_flags, LPCVOID secondary,
                           SIZE_T secondary_size, ID3DBlob** code,
                           ID3DBlob** errors) {
  const auto real = Real<decltype(&D3DCompile2)>("D3DCompile2");
  return real == nullptr
             ? E_FAIL
             : real(src, src_size, source_name, defines, include, entrypoint,
                    target, flags1, flags2, secondary_flags, secondary,
                    secondary_size, code, errors);
}

HRESULT WINAPI D3DPreprocess(LPCVOID src, SIZE_T src_size, LPCSTR source_name,
                             const D3D_SHADER_MACRO* defines,
                             ID3DInclude* include, ID3DBlob** text,
                             ID3DBlob** errors) {
  const auto real = Real<decltype(&D3DPreprocess)>("D3DPreprocess");
  return real == nullptr
             ? E_FAIL
             : real(src, src_size, source_name, defines, include, text, errors);
}

HRESULT WINAPI D3DDisassemble(LPCVOID src, SIZE_T src_size, UINT flags,
                              LPCSTR comments, ID3DBlob** text) {
  const auto real = Real<decltype(&D3DDisassemble)>("D3DDisassemble");
  return real == nullptr ? E_FAIL : real(src, src_size, flags, comments, text);
}

HRESULT WINAPI D3DReflect(LPCVOID src, SIZE_T src_size, REFIID kind,
                          void** reflector) {
  const auto real = Real<decltype(&D3DReflect)>("D3DReflect");
  return real == nullptr ? E_FAIL : real(src, src_size, kind, reflector);
}

HRESULT WINAPI D3DCreateBlob(SIZE_T size, ID3DBlob** blob) {
  const auto real = Real<decltype(&D3DCreateBlob)>("D3DCreateBlob");
  return real == nullptr ? E_FAIL : real(size, blob);
}

HRESULT WINAPI D3DGetBlobPart(LPCVOID src, SIZE_T src_size, D3D_BLOB_PART part,
                              UINT flags, ID3DBlob** out) {
  const auto real = Real<decltype(&D3DGetBlobPart)>("D3DGetBlobPart");
  return real == nullptr ? E_FAIL : real(src, src_size, part, flags, out);
}

HRESULT WINAPI D3DSetBlobPart(LPCVOID src, SIZE_T src_size, D3D_BLOB_PART part,
                              UINT flags, LPCVOID data, SIZE_T data_size,
                              ID3DBlob** out) {
  const auto real = Real<decltype(&D3DSetBlobPart)>("D3DSetBlobPart");
  return real == nullptr
             ? E_FAIL
             : real(src, src_size, part, flags, data, data_size, out);
}

HRESULT WINAPI D3DStripShader(LPCVOID code, SIZE_T code_size, UINT flags,
                              ID3DBlob** out) {
  const auto real = Real<decltype(&D3DStripShader)>("D3DStripShader");
  return real == nullptr ? E_FAIL : real(code, code_size, flags, out);
}

HRESULT WINAPI D3DGetInputSignatureBlob(LPCVOID src, SIZE_T src_size,
                                        ID3DBlob** out) {
  const auto real =
      Real<decltype(&D3DGetInputSignatureBlob)>("D3DGetInputSignatureBlob");
  return real == nullptr ? E_FAIL : real(src, src_size, out);
}

HRESULT WINAPI D3DGetOutputSignatureBlob(LPCVOID src, SIZE_T src_size,
                                         ID3DBlob** out) {
  const auto real =
      Real<decltype(&D3DGetOutputSignatureBlob)>("D3DGetOutputSignatureBlob");
  return real == nullptr ? E_FAIL : real(src, src_size, out);
}

HRESULT WINAPI D3DGetInputAndOutputSignatureBlob(LPCVOID src, SIZE_T src_size,
                                                 ID3DBlob** out) {
  const auto real = Real<decltype(&D3DGetInputAndOutputSignatureBlob)>(
      "D3DGetInputAndOutputSignatureBlob");
  return real == nullptr ? E_FAIL : real(src, src_size, out);
}

HRESULT WINAPI D3DGetDebugInfo(LPCVOID src, SIZE_T src_size, ID3DBlob** out) {
  const auto real = Real<decltype(&D3DGetDebugInfo)>("D3DGetDebugInfo");
  return real == nullptr ? E_FAIL : real(src, src_size, out);
}

HRESULT WINAPI D3DReadFileToBlob(LPCWSTR name, ID3DBlob** contents) {
  const auto real = Real<decltype(&D3DReadFileToBlob)>("D3DReadFileToBlob");
  return real == nullptr ? E_FAIL : real(name, contents);
}

HRESULT WINAPI D3DWriteBlobToFile(ID3DBlob* blob, LPCWSTR name,
                                  BOOL overwrite) {
  const auto real = Real<decltype(&D3DWriteBlobToFile)>("D3DWriteBlobToFile");
  return real == nullptr ? E_FAIL : real(blob, name, overwrite);
}

HRESULT WINAPI D3DCompileFromFile(LPCWSTR name, const D3D_SHADER_MACRO* defines,
                                  ID3DInclude* include, LPCSTR entrypoint,
                                  LPCSTR target, UINT flags1, UINT flags2,
                                  ID3DBlob** code, ID3DBlob** errors) {
  const auto real = Real<decltype(&D3DCompileFromFile)>("D3DCompileFromFile");
  return real == nullptr ? E_FAIL
                         : real(name, defines, include, entrypoint, target,
                                flags1, flags2, code, errors);
}

}  // extern "C"
