// What the app last did, said for a while in a bar over the page's foot, as
// the Flutter app's snack bars (`shell/SaidSnack.tsx`).
import {signal} from 'nsh';

/** How long a message stays, in milliseconds (a `SnackBar`'s own); one with
 * a button stays longer, so there is time to reach it. */
const SHOWN_FOR = 4000;
const SHOWN_FOR_WITH_ACTION = 15_000;
/** One that stays this long can be closed with a button of its own. */
const CLOSABLE_FROM = 12_000;

/** A button beside a message, as a snack bar's action. */
export interface SaidAction {
  label: string;
  run: () => void;
}

/** A message, its button if it has one, and whether it can be closed. */
export interface Said {
  text: string;
  action?: SaidAction;
  closes: boolean;
}

export const said = signal<Said | null>(null);
let clear: ReturnType<typeof setTimeout> | undefined;

/** Messages waiting their turn, the oldest first, as a `ScaffoldMessenger`
 * queues its snack bars; past so many the oldest is dropped. */
const waiting: Entry[] = [];
const WAITING_MOST = 8;
type Entry = {message: string; action?: SaidAction; shownFor: number};
/** Whether a message shows; and it, if it came by `queueSay`. */
let up = false;
let kept: Entry | undefined;

function show(entry: Entry): void {
  const {message, action, shownFor} = entry;
  clearTimeout(clear);
  up = true;
  said.set({text: message, action, closes: shownFor >= CLOSABLE_FROM});
  clear = setTimeout(dismissSaid, shownFor);
}

/** Says [message] now, with [action] beside it when given. One that has to
 * be read, showing now, comes back after it. */
export function say(
  message: string,
  action?: SaidAction,
  shownFor = action ? SHOWN_FOR_WITH_ACTION : SHOWN_FOR,
): void {
  if (!message) return dismissSaid();
  if (kept) waiting.unshift(kept);
  kept = undefined;
  show({message, action, shownFor});
}

/** Says [message] after what is showing, for one that nothing may wipe:
 * several downloads ending together, a note said only once. */
export function queueSay(
  message: string,
  action?: SaidAction,
  shownFor = action ? SHOWN_FOR_WITH_ACTION : SHOWN_FOR,
): void {
  const entry = {message, action, shownFor};
  if (up) {
    waiting.push(entry);
    if (waiting.length > WAITING_MOST) waiting.shift();
    return;
  }
  kept = entry;
  show(entry);
}

/** Takes the message away before its time, for the next one waiting. */
export function dismissSaid(): void {
  clearTimeout(clear);
  up = false;
  said.set(null);
  kept = waiting.shift();
  if (kept) show(kept);
}
