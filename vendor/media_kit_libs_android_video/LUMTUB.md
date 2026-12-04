# Lumtub changes

A copy of media_kit_libs_android_video 1.3.8 that downloads libmpv from
[lumtub-media-builds](https://github.com/0x696c757a696f/lumtub-media-builds)
instead of media-kit's v1.1.7. Those jars are built daily from mpv master
(the same commit as Linux) with the build scripts of
[Predidit/libmpv-android-video-build](https://github.com/Predidit/libmpv-android-video-build)
(libplacebo, FFmpeg from git, NDK r30, 16 KB pages) and have the same
layout (`lib/<abi>/libmpv.so` and `libmediakitandroidhelper.so`).

The release and the SHA-256 of each jar are at the top of
`downloadDependencies` in `android/build.gradle`; the weekly upstream check
moves them to a newer release.
