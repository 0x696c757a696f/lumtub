# Lumtub changes

A copy of media_kit_libs_macos_video 1.1.4. media-kit's own macOS libmpv is
still mpv 0.36 with FFmpeg 6.0 (no AV1 hardware decoding on M3 and later).
This copy instead builds `Mpv.framework` from [MPVKit](https://github.com/mpvkit/MPVKit)'s
static libraries (mpv 0.41, FFmpeg 9, libplacebo, LGPL variant):
`macos/build_mpv_framework.sh` downloads the macOS slices listed in
`macos/mpvkit.lock`, checks their SHA-256 and links them into one dynamic
framework that exports only `mpv_*`, for arm64 and x86_64, macOS 12 and
later. The weekly upstream check moves `mpvkit.lock` to MPVKit's newest
release.

When `.github/pins.env` pins `MACOS_MPV_RELEASE`, build.yml downloads
`libmpv-macos-universal-<release>.tar.gz` from lumtub-media-builds and
sets `LUMTUB_MPV_DIR`: its libmpv and libplacebo (mpv master, the same
commit as Linux; libplacebo 7.387 or newer, OpenGL only) are linked in place
of MPVKit's, against the other libraries of the same MPVKit release. That
libmpv's render API draws with gpu-next and falls back to gpu by itself;
`TextureHW.swift` passes no renderer, so nothing else changes. A release
built against another MPVKit release than `mpvkit.lock` names is not used.
A release that also carries FFmpeg (`lib/libavcodec.a` and the rest, with
dav1d: the slim LGPL build with the Linux and Windows decoders,
VideoToolbox and Secure Transport) replaces MPVKit's FFmpeg as well, and
the libraries only MPVKit's FFmpeg needed (OpenSSL, GnuTLS, MoltenVK,
shaderc, uavs3d) are no longer linked.
