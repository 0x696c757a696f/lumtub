import {
  type AnimatedNode,
  createAnimatedValue,
  effect,
  type JSX,
  platform,
  signal,
  untracked,
  View,
} from 'nsh';
import {PAGE_SPRING, TAB_EASE, TIMES} from '../app/motion';
import {rtl} from '../app/l10n';
import {motionReduced} from './tokens';

/** How far a finger moves sideways before a page is dragged
 * (Flutter's `kTouchSlop`). */
const SLOP = 18;
/** The speed, in points a second, past which letting go turns the page
 * (`kMinFlingVelocity`). */
const FLING = 50;
/** How much of a pull past the first or last page shows, where the system
 * bounces (iOS); Android stops there. */
const RESISTANCE = platform.os === 'ios' ? 0.3 : 0;

export interface Pager {
  /** Which tab the pages are at, between two while on the way (the tab
   * bar's underline follows it); none before the pages are laid out. */
  position: () => AnimatedNode | undefined;
  view: (page: (id: string) => JSX.Element) => JSX.Element;
}

/** Pages side by side under a row of tabs, turned by a finger's sideways
 * drag as Flutter's `TabBarView` is: the page follows the finger and
 * settles on the nearest, or the next one the way it was flicked. A page
 * once shown is kept. */
export function createPager(props: {
  ids: () => string[];
  value: () => string | undefined;
  onChange: (id: string) => void;
  /** Whether a finger drags the pages. */
  swipes: () => boolean;
}): Pager {
  /** The strip's offset, in points, and what the underline is off it by
   * while a tap jumps over pages. */
  const x = createAnimatedValue(0);
  const shift = createAnimatedValue(0);
  const width = signal(0);
  /** The page rested on, or being left for. */
  const settled = signal(0);
  const moving = signal(false);
  /** The page left by a tap, shown beside the one it goes to. */
  const jump = signal<{id: string; slot: number} | undefined>(undefined);
  const visited = signal<string[]>([]);
  /** Which way the strip moves for a later page. */
  const sign = () => (rtl() ? 1 : -1);
  const at = (index: number) => sign() * index * width();
  let turn = 0;
  let known = '';

  const rest = (run: number) => {
    if (run !== turn) return;
    moving.set(false);
    jump.set(undefined);
  };

  /** Puts the pages at [to] at once. */
  const snap = (to: number) => {
    turn++;
    settled.set(to);
    jump.set(undefined);
    moving.set(false);
    shift.set(0);
    x.set(at(to));
  };

  effect(() => {
    const ids = props.ids();
    const value = props.value();
    const w = width();
    const to = Math.max(0, ids.indexOf(value ?? ''));
    untracked(() => {
      if (value !== undefined && !visited().includes(value))
        visited.set([...visited(), value]);
      const next = `${ids.join()} ${w}`;
      const from = settled();
      // New tabs or a new width move nothing.
      if (next !== known) {
        known = next;
        snap(to);
      } else if (to !== from) {
        if (motionReduced() || !w) {
          snap(to);
          return;
        }
        const run = ++turn;
        const way = Math.sign(to - from);
        settled.set(to);
        moving.set(true);
        // Over more than one page, the page left is brought next to the
        // one asked for, so the way is one page long.
        if (Math.abs(to - from) > 1) {
          jump.set({id: ids[from], slot: to - way});
          x.set(at(to - way));
          shift.set(from - (to - way));
          void shift.timing(0, {duration: TIMES.tab, easing: TAB_EASE});
        }
        void x
          .timing(at(to), {duration: TIMES.tab, easing: TAB_EASE})
          .then(() => rest(run));
      }
    });
  });

  const release = (offset: number, velocity: number) => {
    const ids = props.ids();
    const w = width();
    if (!w) return;
    const run = ++turn;
    // In pages, growing toward the later ones.
    const here = (offset * sign()) / w;
    const speed = velocity * sign();
    const half = speed > FLING ? 0.5 : speed < -FLING ? -0.5 : 0;
    const to = Math.max(0, Math.min(ids.length - 1, Math.round(here + half)));
    settled.set(to);
    if (!visited().includes(ids[to])) visited.set([...visited(), ids[to]]);
    if (motionReduced()) {
      x.set(at(to));
      rest(run);
    } else {
      void x.spring(at(to), {...PAGE_SPRING, velocity}).then(() => rest(run));
    }
    if (ids[to] !== props.value()) props.onChange(ids[to]);
  };

  /** The strip's offset held inside the pages, giving a little past them
   * where the system bounces. */
  const held = () => {
    const w = width();
    const last = at(Math.max(0, props.ids().length - 1));
    const [low, high] = [Math.min(last, 0), Math.max(last, 0)];
    return x.interpolate({
      inputRange: [low - w, low, ...(high > low ? [high] : []), high + w],
      outputRange: [
        low - w * RESISTANCE,
        low,
        ...(high > low ? [high] : []),
        high + w * RESISTANCE,
      ],
    });
  };

  const shown = (id: string) => {
    if (id === props.value()) return true;
    if (!moving()) return false;
    if (jump()) return id === jump()!.id;
    return Math.abs(props.ids().indexOf(id) - settled()) <= 1;
  };

  return {
    position: () => (width() ? x.mul(sign() / width()).add(shift) : undefined),
    view: page => {
      const drags = () =>
        props.swipes() && props.ids().length > 1 && width() > 0;
      return (
        <View
          style={{flex: 1, overflow: 'hidden'}}
          onLayout={e => width.set(e.bounds.size.width)}
        >
          <View
            testID="swipe-pager"
            style={{
              flex: 1,
              transform: [{translateX: width() ? held() : 0}],
            }}
            panActivation={
              drags() ? {activeOffsetX: SLOP, failOffsetY: SLOP} : undefined
            }
            pan={drags() ? {x} : undefined}
            onPanStart={
              drags()
                ? () => {
                    turn++;
                    jump.set(undefined);
                    shift.set(0);
                    moving.set(true);
                  }
                : undefined
            }
            onPanEnd={
              drags()
                ? e => release(e.value?.x ?? at(settled()), e.velocity.x)
                : undefined
            }
          >
            <Each of={props.ids()} key={(id: string) => id}>
              {id => {
                const slot = () =>
                  jump()?.id === id()
                    ? jump()!.slot
                    : props.ids().indexOf(id());
                return (
                  <View
                    style={{
                      position: 'absolute',
                      top: 0,
                      bottom: 0,
                      // Before the pages are laid out only the one shown
                      // is in place.
                      left: `${(width() ? slot() : slot() - settled()) * 100}%`,
                      width: '100%',
                      flexDirection: 'column',
                      display: shown(id()) ? 'flex' : 'none',
                    }}
                  >
                    <If when={shown(id()) || visited().includes(id())}>
                      {page(id())}
                    </If>
                  </View>
                );
              }}
            </Each>
          </View>
        </View>
      );
    },
  };
}
