// Where the pointer last went down, so a dialog it opened can grow out of
// that place (lib/ui/dialog_growth.dart `TapOrigin`).

/** A dialog opening this long after the press was opened by something else,
 * such as a key or a timer, and grows from the middle. */
const FRESH = 800;

let at: {x: number; y: number} | undefined;
let when = 0;

export function notePress(e: {pageX: number; pageY: number}) {
  at = {x: e.pageX, y: e.pageY};
  when = Date.now();
}

/** The place of a press just now, if there was one. */
export function recentPress(): {x: number; y: number} | undefined {
  return Date.now() - when < FRESH ? at : undefined;
}
