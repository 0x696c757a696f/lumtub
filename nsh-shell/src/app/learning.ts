// 学习包 (lib/learning/learning.dart): what the pack holds, read from the
// Rust side. It starts the first time a page needs it, and its state is read
// again after each change and while a background job (a dictionary
// downloading) runs.
import {signal, untracked} from 'nsh';
import {Learning, type LearningState} from 'lumtub-native';
import {language, trMessage} from './l10n';
import {say} from './say';

/** How often the pack is read again while a dictionary loads or downloads, in ms. */
const WATCHING = 500;

/** Reads without a busy dictionary after which the reading stops. */
const QUIET = 3;

let started = false;
/** Whether the pack was last told the interface is Chinese. */
let chinese = false;
let watching: ReturnType<typeof setInterval> | undefined;
let noticing: ReturnType<typeof setTimeout> | undefined;

const busy = () => untracked(current)?.busy ?? false;
const current = signal<LearningState | undefined>(undefined);

/** The pack's state; starts the pack the first time it is read. */
export function learningState(): LearningState {
  const zh = language().startsWith('zh');
  if (!started || zh !== chinese) {
    const first = !started;
    started = true;
    chinese = zh;
    current.set(Learning.start(zh));
    if (first) followPacks();
  }
  return current() ?? Learning.state();
}

/** Reads the state again, after something changed it. */
export function refreshLearning(): void {
  if (started) current.set(Learning.state());
}

/** Reads the state again on a timer: what reads it is told only when it
 * differs, not to work every card and subtitle line out again for nothing. */
function follow(): void {
  const next = Learning.state();
  if (JSON.stringify(next) !== JSON.stringify(untracked(current))) {
    current.set(next);
  }
}

/** Lets go of the dictionaries, for when learning is turned off. */
export function sleepLearning(): void {
  if (started) Learning.sleep();
}

/** Reads the state again until no dictionary has been loading or
 * downloading for a few reads. One on disk and not read yet is not waited
 * for: it stays so until a line in its language comes. */
export function followPacks(): void {
  if (watching) return;
  let quiet = 0;
  watching = setInterval(() => {
    follow();
    quiet = busy() ? 0 : quiet + 1;
    if (quiet < QUIET) return;
    clearInterval(watching);
    watching = undefined;
  }, WATCHING);
}

/** A subtitle line found no words: the line itself may have set its
 * language's dictionary to be read from disk, which nothing here started.
 * One read a moment later tells, and follows the dictionary while it is read. */
export function noticePacks(): void {
  if (!started || watching || noticing) return;
  noticing = setTimeout(() => {
    noticing = undefined;
    follow();
    if (busy()) followPacks();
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
