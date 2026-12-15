// What the app last did, shown along the window's bottom for a while, as
// the Flutter app's snack bars say it.
import { signal } from "nsh";

/** How long a message stays, in milliseconds. */
const SHOWN_FOR = 6000;

export const said = signal("");
let clear: ReturnType<typeof setTimeout> | undefined;

/** Shows [message] in the status bar. */
export function say(message: string): void {
  said.set(message);
  if (clear) clearTimeout(clear);
  clear = setTimeout(() => said.set(""), SHOWN_FOR);
}
