// 语音识别 of the video playing (lib/app/subtitle_actions.dart
// `recognizeSpeech`): subtitles made from its audio by the service set up
// under Translation & AI, kept by Rust and listed after the video's own.

import {signal} from 'nsh';
import {type Playable, Speech, type Subtitle} from 'lumtub-native';

/** How often the progress through the audio is read, in milliseconds. */
const PROGRESS_EVERY = 500;

/** The 语音识别 subtitle of a video, kept by Rust for the video playing. */
const found = signal<{id: string; subtitle: Subtitle} | null>(null);

/** What is being recognized: the stage (1 fetching the audio, 2
 * recognizing its parts) and the parts done of all. */
export const speechJob = signal<{
  id: string;
  stage: number;
  done: number;
  total: number;
} | null>(null);

/** [playable] of video [id] with its 语音识别 subtitle listed last
 * (`withSpeechSubtitle`). */
export function withSpeech(id: string, playable: Playable): Playable {
  const speech = found();
  return speech && speech.id === id
    ? {...playable, subtitles: [...playable.subtitles, speech.subtitle]}
    : playable;
}

/** Lists the subtitles kept for video [id] with [playable] when it has none
 * of its own (`_speechOptionFor`). */
export function useSavedSpeech(id: string, playable: Playable): void {
  const subtitle = Speech.saved(id, playable.source);
  found.set(subtitle ? {id, subtitle} : null);
}

/** Makes subtitles for video [id] from its audio and lists them; answers
 * their place in the video's subtitles. Rejects with a message to show
 * through `trMessage`. */
export async function recognizeSpeech(
  id: string,
  playable: Playable,
): Promise<number> {
  speechJob.set({id, stage: 1, done: 0, total: 0});
  const timer = setInterval(() => {
    const [stage, done, total] = Speech.progress();
    if (stage > 0) speechJob.set({id, stage, done, total});
  }, PROGRESS_EVERY);
  try {
    found.set({id, subtitle: await Speech.recognize(id, playable.source, playable.language)});
    return withSpeech(id, playable).subtitles.length - 1;
  } finally {
    clearInterval(timer);
    speechJob.set(null);
  }
}
