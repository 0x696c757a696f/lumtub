import {cleanup, type KeyEvent, signal} from 'nsh';
import {TV} from '../app/tv';

/** OK of a TV's remote on a video (docs/TV.md section 2): let go, it runs
 * [open]; held, or the Menu key, it opens the video's menu. [keys] go on
 * the view round what has the focus, [menu] is whether the menu is open. */
export function heldOk(open: () => void) {
  /** OK is down. */
  const held = signal(false);
  const menu = signal(false);
  let hold: ReturnType<typeof setTimeout> | undefined;
  const letGo = () => {
    clearTimeout(hold);
    hold = undefined;
    held.set(false);
  };
  cleanup(() => clearTimeout(hold));
  return {
    held,
    menu,
    keys: {
      captureKeys: ['enter'],
      onKeyDown: (e: KeyEvent) => {
        if (e.key === 'ContextMenu' || e.key === 'Info') menu.set(true);
        if (e.key !== 'Enter' || e.repeat) return;
        letGo();
        held.set(true);
        hold = setTimeout(() => {
          letGo();
          menu.set(true);
        }, TV.holdForMenu);
      },
      onKeyUp: (e: KeyEvent) => {
        if (e.key !== 'Enter' || hold === undefined) return;
        letGo();
        if (!e.cancelled) open();
      },
    },
  };
}
