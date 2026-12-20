#ifndef RUNNER_IMAGE_UPLOADS_H_
#define RUNNER_IMAGE_UPLOADS_H_

// Keeps the engine from uploading decoded pictures to the GPU on its IO
// thread, so they upload on the raster thread when first drawn. Must run
// before the engine starts. Sets LUMTUB_IMAGE_UPLOADS to what it did, for
// the log (lib/main.dart).
void KeepImageUploadsOnRaster();

#endif  // RUNNER_IMAGE_UPLOADS_H_
