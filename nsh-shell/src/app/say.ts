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

/** Says [message], with [action] beside it when given. */
export function say(
  message: string,
  action?: SaidAction,
  shownFor = action ? SHOWN_FOR_WITH_ACTION : SHOWN_FOR,
): void {
  dismissSaid();
  if (!message) return;
  said.set({text: message, action, closes: shownFor >= CLOSABLE_FROM});
  clear = setTimeout(() => said.set(null), shownFor);
}

/** Takes the message away before its time. */
export function dismissSaid(): void {
  clearTimeout(clear);
  said.set(null);
}
