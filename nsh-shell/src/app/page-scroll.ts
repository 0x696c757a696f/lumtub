// The page shown: its list, which the scroll keys move
// (lib/ui/key_scroll.dart), and how it is read again, for a second press of
// its navigation button (lib/ui/pull_to_refresh.dart `topOrRefresh`).
import {
  cleanup,
  type ListRef,
  type ScrollRef,
  untracked,
  windowSize,
} from 'nsh';
import {navigate, page, type Section} from './nav';
import {motionReduced} from '../ui/tokens';

/** The part of the view one page moves. */
const PAGE = 0.85;

let list: ListRef | ScrollRef | undefined;
let owner = '';
let top = 0;
let view = 0;
/** How each list on screen is read again, the latest last: at most the page
 * shown and the one kept under it. */
const refreshers: (() => void)[] = [];

/** What a list or scroll view gives to follow: its ref and its scroll
 * events. */
export function scrollKeys(): {
  ref: (ref: ListRef | ScrollRef) => void;
  onScroll: (e: {offset: {y: number}; size: {height: number}}) => void;
} {
  return {
    ref: ref => {
      list = ref;
      owner = untracked(page).name;
      top = 0;
      view = 0;
    },
    onScroll: e => {
      top = e.offset.y;
      view = e.size.height;
    },
  };
}

/** Says how the calling component's list is read again, while it shows. */
export function pageRefresh(run: () => void): void {
  refreshers.push(run);
  cleanup(() => {
    const at = refreshers.lastIndexOf(run);
    if (at >= 0) refreshers.splice(at, 1);
  });
}

/** Remembers the list the keys move now, for a page kept under another:
 * calling the result gives them back to it. */
export function keptScrollKeys(): () => void {
  const kept = {list, owner, top, view};
  return () => ({list, owner, top, view} = kept);
}

/** The pages with videos to load again (`canRefreshPage`). */
const REFRESHABLE = ['home', 'explore', 'search', 'subscriptions', 'channel'];

/** Scrolls the page shown to its top; false when it is there already. */
export function toTop(): boolean {
  if (list && owner === untracked(page).name && top > 1) {
    const reduced = untracked(motionReduced);
    // Far away, jump to a page short of the top, then ease in
    // (`KeyScroll.toEnd`).
    if (!reduced && view > 0 && top > view * 3) {
      list.scrollTo({y: view, animated: false});
    }
    list.scrollTo({y: 0, animated: !reduced});
    top = 0;
    return true;
  }
  return false;
}

/** Loads the page shown again, if it has videos to load (F5, `_refreshPage`). */
export function refreshPage(): void {
  if (REFRESHABLE.includes(untracked(page).name)) {
    refreshers[refreshers.length - 1]?.();
  }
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
  if (pages === Infinity) list?.scrollToEnd({animated: true});
  else if (pages === -Infinity) list?.scrollTo({y: 0, animated: true});
  else
    list?.scrollTo({
      // Until the first scroll says how tall the view is, the window is.
      y: Math.max(0, top + pages * PAGE * (view || windowSize().height)),
      animated: true,
    });
}
