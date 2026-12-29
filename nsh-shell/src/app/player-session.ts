// What the player keeps for the run, whichever player shows: it is made anew
// after being closed (lib/app_controller.dart's `pinned`, `audioOnly` and the
// sleep timer of lib/app/playback_controls.dart).
import {signal} from 'nsh';
import {tr} from './l10n';
import {say} from './say';

/** The panel's choices that outlast a player. */
export const playerSession = {
  pinned: false,
  audioOnly: false,
  stats: false,
  fit: 'contain',
};

/** The sleep timer: -1 off, 0 after this video, else the minutes left. */
export const sleepLeft = signal(-1);
let timer: ReturnType<typeof setInterval> | undefined;
let pauser: (() => void) | undefined;

/** The player the timer pauses when it runs out; returns its removal. */
export function sleepPauses(pause: () => void): () => void {
  pauser = pause;
  return () => {
    if (pauser === pause) pauser = undefined;
  };
}

export function setSleepTimer(choice: number): void {
  if (timer) clearInterval(timer);
  timer = undefined;
  sleepLeft.set(choice);
  if (choice <= 0) return;
  const at = Date.now() + choice * 60_000;
  timer = setInterval(() => {
    const left = Math.ceil((at - Date.now()) / 60_000);
    if (left > 0) return sleepLeft.set(left);
    clearInterval(timer);
    timer = undefined;
    sleepLeft.set(-1);
    pauser?.();
    say(tr('Sleep timer: playback paused'));
  }, 30_000);
}
