// 学习包 (lib/learning/learning.dart): what the pack holds, read from the
// Rust side. It starts the first time a page needs it, and its state is read
// again after each change and while a background job (a dictionary
// downloading) runs.
import {signal} from 'nsh';
import {Learning, type LearningState} from 'lumtub-native';
import {language, trMessage} from './l10n';
import {say} from './say';

/** How often the pack is read again while a dictionary loads or downloads, in ms. */
const WATCHING = 500;

/** Reads without a busy dictionary after which the reading stops. */
const QUIET = 3;

let started = false;
let watching: ReturnType<typeof setInterval> | undefined;
const current = signal<LearningState | undefined>(undefined);

/** The pack's state; starts the pack the first time it is read. */
export function learningState(): LearningState {
  if (!started) {
    started = true;
    current.set(Learning.start(language().startsWith('zh')));
    followPacks();
  }
  return current() ?? Learning.state();
}

/** Reads the state again, after something changed it. */
export function refreshLearning(): void {
  if (started) current.set(Learning.state());
}

/** Lets go of the dictionaries, for when learning is turned off. */
export function sleepLearning(): void {
  if (started) Learning.sleep();
}

/** Reads the state again until no dictionary has been loading or
 * downloading for a few reads. */
export function followPacks(): void {
  if (watching) return;
  let quiet = 0;
  watching = setInterval(() => {
    refreshLearning();
    const busy = current()?.packs.some(
      p =>
        p.state === 'downloading' ||
        p.state === 'loading' ||
        p.state === 'downloaded',
    );
    quiet = busy ? 0 : quiet + 1;
    if (quiet < QUIET) return;
    clearInterval(watching);
    watching = undefined;
  }, WATCHING);
}

/** Downloads the dictionary of [language], saying why when it fails. */
export async function downloadPack(language: string): Promise<void> {
  const download = Learning.download(language);
  refreshLearning();
  followPacks();
  const problem = await download;
  refreshLearning();
  if (problem) say(trMessage(problem));
}
