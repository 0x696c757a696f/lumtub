// The page shown: its list, which the scroll keys move
// (lib/ui/key_scroll.dart), and how it is read again, for a second press of
// its navigation button (lib/ui/pull_to_refresh.dart `topOrRefresh`).
import {
  cleanup,
  context,
  type ListRef,
  type ScrollRef,
  untracked,
  windowSize,
} from 'nsh';
import {navigate, page, type Section} from './nav';
import {motionReduced} from '../ui/tokens';

/** The part of the view one page moves. */
const PAGE = 0.85;

/** A list the keys can move, and where it is. */
type Keys = {list: ListRef | ScrollRef; top: number; view: number};

/** What one page of the stack (`shell/PageStack.tsx`) gives: its list, the
 * one given last, and how its lists are read again, the latest last. Each
 * page has its own, so that one kept under another or at rest, whose lists
 * still load and scroll, takes nothing from the page shown. */
export type PageLists = {keys?: Keys; refreshers: (() => void)[]};

export const newPageLists = (): PageLists => ({refreshers: []});

/** The page the component is on. */
export const OwnPage = context<PageLists>(newPageLists());

let shown: PageLists = OwnPage();

/** The watch page's lists: it is laid over the page stack. */
export const watchLists: PageLists = newPageLists();

/** The lists the keys move now. */
const target = () => (untracked(page).name === 'watch' ? watchLists : shown);

/** Gives the keys to the page now shown. */
export function showPage(lists: PageLists): void {
  shown = lists;
}

/** What a list or scroll view gives to follow: its ref and its scroll
 * events. */
export function scrollKeys(own?: PageLists): {
  ref: (ref: ListRef | ScrollRef) => void;
  onScroll: (e: {offset: {y: number}; size: {height: number}}) => void;
} {
  const lists = own ?? OwnPage();
  return {
    ref: ref => {
      lists.keys = {list: ref, top: 0, view: 0};
    },
    onScroll: e => {
      const keys = lists.keys;
      if (!keys) return;
      keys.top = e.offset.y;
      keys.view = e.size.height;
    },
  };
}

/** Says how the calling component's list is read again, while it shows. */
export function pageRefresh(run: () => void): void {
  const {refreshers} = OwnPage();
  refreshers.push(run);
  cleanup(() => {
    const at = refreshers.lastIndexOf(run);
    if (at >= 0) refreshers.splice(at, 1);
  });
}

/** The pages with videos to load again (`canRefreshPage`). */
const REFRESHABLE = ['home', 'explore', 'search', 'subscriptions', 'channel'];

/** Scrolls the page shown to its top; false when it is there already. */
export function toTop(): boolean {
  const keys = target().keys;
  if (!keys || keys.top <= 1) return false;
  const reduced = untracked(motionReduced);
  // Far away, jump to a page short of the top, then ease in
  // (`KeyScroll.toEnd`).
  if (!reduced && keys.view > 0 && keys.top > keys.view * 3) {
    keys.list.scrollTo({y: keys.view, animated: false});
  }
  keys.list.scrollTo({y: 0, animated: !reduced});
  keys.top = 0;
  return true;
}

/** Loads the page shown again, if it has videos to load (F5, `_refreshPage`). */
export function refreshPage(): void {
  if (!REFRESHABLE.includes(untracked(page).name)) return;
  // The new videos come in at the top, under the ring.
  shown.keys?.list.scrollTo({y: 0, animated: false});
  shown.refreshers.at(-1)?.();
}

/** Scrolls the page shown to its top; already there, loads it again. */
export function topOrRefresh(): void {
  if (!toTop()) refreshPage();
}

/** A press of [section]'s navigation button: pressed again on its own
 * page, to the top, and from the top, new videos (`_select`). */
export function selectSection(section: Section): void {
  if (untracked(page).name === section) topOrRefresh();
  else navigate({name: section});
}

/** Moves the list by [pages] pages, to its start for -Infinity and its end
 * for Infinity. */
export function scrollPage(pages: number): void {
  const keys = target().keys;
  if (!keys) return;
  const animated = !untracked(motionReduced);
  if (pages === Infinity) keys.list.scrollToEnd({animated});
  else if (pages === -Infinity) keys.list.scrollTo({y: 0, animated});
  else
    keys.list.scrollTo({
      // Until the first scroll says how tall the view is, the window is.
      y: Math.max(
        0,
        keys.top + pages * PAGE * (keys.view || windowSize().height),
      ),
      animated,
    });
}
