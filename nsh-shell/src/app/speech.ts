// 语音识别 of the video playing (lib/app/subtitle_actions.dart
// `recognizeSpeech`): subtitles made from its audio by the service set up
// under Translation & AI, kept by Rust and listed after the video's own.

import {signal} from 'nsh';
import {type Playable, Speech, type Subtitle, Subtitles} from 'lumtub-native';
import {language} from './l10n';
import {subtitleLanguage, subtitleOriginal} from './preferences';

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

/** A subtitle recognized away from the player's panels, for it to show. */
export const speechShown = signal<{id: string; index: number} | null>(null);

/** Counts the times the translation the player shows grew: what was read
 * from it is read again. */
export const subtitlesGrown = signal(0);

/** [playable] of video [id] with its 语音识别 subtitle listed last
 * (`withSpeechSubtitle`). */
export function withSpeech(id: string, playable: Playable): Playable {
  const speech = found();
  return speech && speech.id === id
    ? {
        ...playable,
        subtitles: [
          ...playable.subtitles,
          speech.subtitle,
          ...Speech.translations(speech.subtitle.language),
        ],
      }
    : playable;
}

/** Lists the subtitles kept for video [id] with [playable] when it has none
 * of its own (`_speechOptionFor`). */
export function useSavedSpeech(id: string, playable: Playable): void {
  const subtitle = Speech.saved(id, playable.source);
  found.set(subtitle ? {id, subtitle} : null);
}

/** Makes subtitles for video [id] from its audio and lists them; answers
 * the place of the one to show: its translation into the first subtitle's
 * language, or the track itself (`_showSpeech`). Rejects with a message to show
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
    found.set({
      id,
      subtitle: await Speech.recognize(id, playable.source, playable.language),
    });
    const list = withSpeech(id, playable).subtitles;
    const at = playable.subtitles.length;
    if (subtitleOriginal()) return at;
    const want =
      subtitleLanguage() === 'interface' ? language() : subtitleLanguage();
    const pick = Subtitles.pick(
      list.slice(at).map(s => s.language),
      list.slice(at).map(s => s.kind),
      want,
    );
    return pick >= 0 ? at + pick : at;
  } finally {
    clearInterval(timer);
    speechJob.set(null);
  }
}
