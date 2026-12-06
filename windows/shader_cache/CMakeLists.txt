cmake_minimum_required(VERSION 3.14)
project(shader_cache LANGUAGES CXX)

# Keeps what the Direct3D shader compiler made, across starts: Skia on
# ANGLE compiles every shader again on each start otherwise, as the
# Windows engine keeps no shader cache. ANGLE takes the compiler that is
# already loaded under its name, so the DLL is named after it; the runner
# loads it by its full path (main.cpp, UseShaderCache).
add_library(shader_cache SHARED "shader_cache.cpp" "shader_cache.def")
set_target_properties(shader_cache PROPERTIES OUTPUT_NAME "d3dcompiler_47")
apply_standard_settings(shader_cache)
target_compile_definitions(shader_cache PRIVATE "NOMINMAX" "WIN32_LEAN_AND_MEAN")
target_link_libraries(shader_cache PRIVATE "bcrypt.lib")
target_compile_options(shader_cache PRIVATE /guard:cf)
target_link_options(shader_cache PRIVATE /guard:cf /DYNAMICBASE /HIGHENTROPYVA /NXCOMPAT)
