// The page's list the scroll keys move (lib/ui/key_scroll.dart).
import {type ListRef} from 'nsh';

/** The part of the view one page moves. */
const PAGE = 0.85;

let list: ListRef | undefined;
let top = 0;
let view = 0;

/** What a list gives to follow: its ref and its scroll events. */
export function scrollKeys(): {
  ref: (ref: ListRef) => void;
  onScroll: (e: {offset: {y: number}; size: {height: number}}) => void;
} {
  return {
    ref: ref => (list = ref),
    onScroll: e => {
      top = e.offset.y;
      view = e.size.height;
    },
  };
}

/** Moves the list by [pages] pages, to its start for -Infinity and its end
 * for Infinity. */
export function scrollPage(pages: number): void {
  if (pages === Infinity) list?.scrollToEnd({animated: true});
  else if (pages === -Infinity)
    list?.scrollToOffset({offset: 0, animated: true});
  else
    list?.scrollToOffset({
      offset: Math.max(0, top + pages * PAGE * view),
      animated: true,
    });
}
