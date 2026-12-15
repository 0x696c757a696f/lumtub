// Lights off (lib/ui/lights_off.dart): everything on the watch page but the
// video goes dark. Kept for the session, like theater mode; with "Lights off
// while playing" it follows playing and paused.
import { signal } from "nsh";

/** The lights are off. */
export const lightsOff = signal(false);
