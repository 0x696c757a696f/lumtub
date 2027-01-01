// Where a video was last shown, so that the next place it shows in can grow
// out of that one, as the Flutter app's (lib/ui/video_morph.dart
// `VideoStage`): a card's picture into the watch page's player, the player
// into the mini player in the corner, and the mini player back.

import {type MotionSpec, safeArea, signal, type ViewRef} from 'nsh';
import {motionReduced} from '../ui/tokens';
import {touchFirst, watchesLikePhone} from './form';
import {rtl} from './l10n';
import {lowResource, navigationStyle, RAIL_MIN_WIDTH} from './looks';
import {EASE} from './motion';

export type Rect = {x: number; y: number; width: number; height: number};

/** A place pressed longer ago is no longer where the video comes from. */
const FRESH = 600;

/** The watch page's player and the mini player, as last laid out. */
export const places: {watch?: Rect; mini?: Rect} = {};

/** Less room than this share of the picture is too small to watch in. */
const LEAST_BESIDE = 0.3;

/** What the picture at [rect] gives up of the side a panel [covers] points
 * wide lies over, so that it shows beside the panel in a window [width]
 * wide; 0 where too little would be left
 * (`VideoObstructionAvoider.insetsFor`). */
export function roomBeside(rect: Rect, covers: number, width: number): number {
  const outside = rtl() ? rect.x : width - rect.x - rect.width;
  const under = covers - outside;
  return under > 0 && rect.width - under >= rect.width * LEAST_BESIDE
    ? under
    : 0;
}

/** The room the pages have in the window, which the mini player's card
 * keeps to; none before it is laid out. */
export const pageArea = signal({width: 0, height: 0});

/** Notes the pages' room, once for each size. */
export function layPageArea(width: number, height: number): void {
  const now = pageArea();
  if (now.width !== width || now.height !== height)
    pageArea.set({width, height});
}

/** The window's width, as last laid out. */
export const windowWidth = signal(RAIL_MIN_WIDTH);

/** The rail at the left, or the bottom bar under the pages. */
export function railed(): boolean {
  return (
    navigationStyle() === 'rail' ||
    (navigationStyle() === 'auto' && windowWidth() >= RAIL_MIN_WIDTH)
  );
}

/** What the home indicator or gesture bar covers of the end of a phone's
 * watch page, which has no bar under it; none where the window keeps clear
 * of it (beside the rail). */
export function watchFoot(): number {
  return watchesLikePhone() && !railed() ? safeArea().bottom : 0;
}

let launch: {at: number; rect: Rect} | undefined;

/** Where [view] is in the window, none while it does not show. */
export async function rectOf(
  view: ViewRef | undefined,
): Promise<Rect | undefined> {
  const m = await view?.measure();
  const size = m?.bounds.size;
  if (!size || size.width <= 0 || size.height <= 0) return undefined;
  return {...m.pagePosition, ...size};
}

/** How often [placeIn] measures at most, and how long it waits between, in
 * ms: longer in all than a page or a strip takes to come to rest. */
const PLACE_TRIES = 12;
const PLACE_WAIT = 60;

/** Where [view] is in its [container]; none while either does not show or
 * the container does not keep still. A page pushed over theirs shifts both
 * at once, and one measured before that and one after are a third of the
 * window apart, so the container is measured again after the view. */
export async function placeIn(
  container: ViewRef | undefined,
  view: ViewRef | undefined,
): Promise<Rect | undefined> {
  for (let tries = 0; tries < PLACE_TRIES; tries++) {
    const before = await rectOf(container);
    const inner = await rectOf(view);
    const after = await rectOf(container);
    if (!before || !inner || !after) return undefined;
    if (
      Math.abs(before.x - after.x) < 0.5 &&
      Math.abs(before.y - after.y) < 0.5
    )
      return {...inner, x: inner.x - after.x, y: inner.y - after.y};
    await new Promise<void>(resolve => {
      setTimeout(resolve, PLACE_WAIT);
    });
  }
  return undefined;
}

/** Opens a video from the [picture] pressed, noting where it was
 * (`launchFromCard`) before the page holding it goes. */
export function openFrom(picture: ViewRef | undefined, open: () => void) {
  if (!picture || !stageDuration()) return open();
  // A picture that cannot be measured still opens its video.
  void rectOf(picture)
    .catch(() => undefined)
    .then(rect => {
      if (rect) launch = {at: Date.now(), rect};
      open();
    });
}

/** The place [openFrom] noted just now, once. */
export function takeLaunch(): Rect | undefined {
  const noted = launch;
  launch = undefined;
  return noted && Date.now() - noted.at <= FRESH ? noted.rect : undefined;
}

/** How long the video takes from one place to the next
 * (`VideoStage.duration`), 0 where it is simply there. */
export function stageDuration(): number {
  if (motionReduced() || lowResource()) return 0;
  return touchFirst ? 450 : 320;
}

/** A view at [to] starting over [from], at its size, and moving into its
 * own (`GrowFrom`); about the view's middle, so the same way as Flutter's
 * transform about its corner. */
export function grow(from: Rect, to: Rect, duration: number): MotionSpec {
  const dx = from.x + from.width / 2 - (to.x + to.width / 2);
  const dy = from.y + from.height / 2 - (to.y + to.height / 2);
  return {
    duration,
    easing: EASE,
    keyframes: {
      translateX: [dx, 0],
      translateY: [dy, 0],
      scaleX: [from.width / to.width, 1],
      scaleY: [from.height / to.height, 1],
    },
  };
}
