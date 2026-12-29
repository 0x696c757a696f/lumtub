import {context, lifecycle} from 'nsh';

/** Whether the page the component is on is out of sight: under another, at
 * rest or under a video. Set by the page stack. */
export const PageAway = context<() => boolean>(() => false);

/** Whether nobody can see the component, on a page out of sight or in a
 * hidden window. Such a page keeps its layout, so what moves or reads again
 * by itself asks this first. Called in the component's body. */
export function unseen(): () => boolean {
  const away = PageAway();
  return () => away() || lifecycle() === 'background';
}
