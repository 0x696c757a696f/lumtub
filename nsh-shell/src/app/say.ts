// What the app last did, shown along the window's bottom for a while, as
// the Flutter app's snack bars say it.
import {signal} from 'nsh';

/** How long a message stays, in milliseconds; one with a button stays longer,
 * so there is time to reach it. */
const SHOWN_FOR = 6000;
const SHOWN_FOR_WITH_ACTION = 15_000;

/** A button beside a message, as a snack bar's action. */
export interface SaidAction {
  label: string;
  run: () => void;
}

export const said = signal('');
export const saidAction = signal<SaidAction | null>(null);
let clear: ReturnType<typeof setTimeout> | undefined;

/** Shows [message] in the status bar, with [action] beside it when given. */
export function say(
  message: string,
  action?: SaidAction,
  shownFor = action ? SHOWN_FOR_WITH_ACTION : SHOWN_FOR,
): void {
  said.set(message);
  saidAction.set(action ?? null);
  if (clear) clearTimeout(clear);
  clear = setTimeout(() => {
    said.set('');
    saidAction.set(null);
  }, shownFor);
}

/** Takes the message away before its time (a swipe on it). */
export function dismissSaid(): void {
  if (clear) clearTimeout(clear);
  said.set('');
  saidAction.set(null);
}
