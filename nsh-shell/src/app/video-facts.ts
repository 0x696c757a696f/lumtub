// What a listing left out of a video, filled in once known
// (lib/ui/video_card.dart `WithVideoFacts`); the lookup is the Rust side's.

import {cleanup, effect, signal, untracked} from 'nsh';
import {VideoFacts, type VideoSummary} from 'lumtub-native';

import {language} from './l10n';

/** `video()` with the length, views and day its listing left out, once
 * they are known; `video()` itself until then. */
export function withFacts(video: () => VideoSummary): () => VideoSummary {
  const found = signal<{of: VideoSummary; filled: VideoSummary} | undefined>(
    undefined,
  );
  effect(() => {
    const asked = video();
    let shown = true;
    cleanup(() => {
      shown = false;
    });
    // A video kept by an older version may not be one the lookup reads:
    // it stays as listed.
    VideoFacts.fill(asked, untracked(language)).then(
      filled => {
        if (shown && filled) found.set({of: asked, filled});
      },
      () => undefined,
    );
  });
  return () => {
    const now = video();
    const kept = found();
    return kept?.of === now ? kept.filled : now;
  };
}
