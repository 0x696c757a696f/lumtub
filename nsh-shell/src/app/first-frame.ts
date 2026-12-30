// What a page builds after it is on screen.
import {cleanup, signal} from 'nsh';

/** Whether the page made now has been drawn once: what is out of sight as
 * it opens waits for that, so the page is there sooner. Call while a view
 * is made. */
export function firstFrameDrawn(): () => boolean {
  const drawn = signal(false);
  const frame = requestAnimationFrame(() => drawn.set(true));
  cleanup(() => cancelAnimationFrame(frame));
  return drawn;
}
