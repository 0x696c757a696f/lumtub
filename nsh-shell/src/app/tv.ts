// The TV layout (docs/TV.md): whether this is a TV, its sizes (the Flutter
// app's `TvLayout`), and the remote's focus. The arrows move the focus
// between the stops the TV's parts mark (`tvStop`), to the nearest one that
// way (`Tv.step`), as Flutter's directional traversal does; a row gives the
// focus back to the card it was left on, and the side menu takes it on the
// page shown. Elsewhere the focus is the platform's own, whose arrows move
// it as Android does.

import {
  cleanup,
  computed,
  context,
  effect,
  keymap,
  platform,
  signal,
  Storage,
  untracked,
  type ViewRef,
  windowSize,
} from 'nsh';
import {type SliderRef} from 'nsh/base';
import {Skins, Tv, type TvBox, type TvStop} from 'lumtub-native';

/** The TV's sizes, in points of its 960 × 540 page (`TvLayout`). */
export const TV = {
  /** The side menu with icons only, and opened, with names. */
  navClosed: 72,
  navOpen: 240,
  /** The least side of anything the remote can focus (REQUIREMENTS.md
   * section 12). */
  focusMin: 56,
  /** A worded button: the room at each side of its words (a chip's is
   * less) and its type (`tvControls`). */
  buttonPadding: 24,
  chipPadding: 16,
  buttonType: 16,
  /** How far a control of the TV's own sinks and dims while OK is held
   * (`TvPress`). */
  pressScale: 0.95,
  pressOpacity: 0.85,
  /** How long the pressed look stays when the key's release is not
   * heard. */
  pressShown: 2000,
  /** The narrowest card: Android TV's four-card width less the menu. */
  cardWidth: 180,
  gap: 16,
  /** How much a focused card grows, and its ring. */
  focusScale: 1.06,
  focusBorder: 3,
  /** The focused video's details above the home page's rows. */
  heroHeight: 172,
  /** The 5 % of each edge some TVs cut off (overscan). */
  safeX: 48,
  safeY: 27,
  /** How long OK is held before it opens a card's menu. */
  holdForMenu: 600,
  /** The text's size over the theme's (`_tvText`). */
  text: 1.15,
} as const;

/** Where a test or a developer sets the layout: `on` or `off`. */
const OVERRIDE = 'tv';

/** Whether the app is laid out for a TV and its remote (`Device.tv`):
 * Android TV, or an Android box without a touch screen. */
export const tv = signal(
  platform.os === 'android' && (platform.idiom === 'tv' || Tv.detect()),
);

/** Reads the layout set in storage, and draws skins for this device (its
 * `overrides`): a TV, or with `touch` a phone or a tablet, else a desktop;
 * before the first theme is set. */
export async function startTv(touch: boolean): Promise<void> {
  const kept = await Storage.getItem(OVERRIDE);
  if (kept === 'on' || kept === 'off') tv.set(kept === 'on');
  const size = windowSize();
  Skins.setDevice(touch, tv(), Math.min(size.width, size.height));
}

/** Which arrows move the remote on from a stop: a slider and a line of text
 * keep left and right, a text of several lines keeps all. */
export type TvArrows = 'all' | 'upDown' | 'none';

const ARROWS = {
  all: ['up', 'down', 'left', 'right'],
  upDown: ['up', 'down'],
  none: [],
} as const;

/** What a stop asks of its view. */
type StopView = Pick<ViewRef, 'focus' | 'measure' | 'reveal'>;

/** A place the remote's focus can be. */
interface Stop {
  ref?: StopView;
  arrows: TvArrows;
  /** A row or the menu: coming into it from outside lands on the stop
   * left last in it (on the menu, the page shown). */
  group?: string;
  /** The page shown, in the menu. */
  home?: () => boolean;
  /** What the page shows, not a control above it. */
  content?: boolean;
  /** Over the pages (the search page) or the pages themselves. */
  layer: string;
  /** Its page is kept out of sight, or it is disabled. */
  away: () => boolean;
  /** What it stands for (a row's video), the same when it is made again. */
  key?: string;
}

const stops = new Set<Stop>();
/** The key of the stop left last in each group. */
const lastIn = new Map<string, string>();
/** The key of the stop that had the focus as it went away: made again (a
 * row drawn anew), it takes the focus back. */
const lost = signal('');

/** The stop the remote's focus is on; none while the platform's own
 * focus is elsewhere (a dialog, a settings row) or nowhere. */
const at = signal<Stop | null>(null);

/** The group the focus is in: `nav` while it is in the side menu. */
export const tvGroup = computed(() => at()?.group ?? null);

/** The layer the stops made under it belong to: `page`, `search`, or
 * `none` inside dialogs, whose focus stays the platform's. */
export const TvLayer = context('page');

/** Whether the page the component is on is kept out of sight, under another
 * or at rest: the remote does not go there. */
export const TvAway = context<() => boolean>(() => false);

/** Marks a view as a stop of the remote: spread [props] on a view that
 * takes presses; [focused] says whether the remote is on it. [onFocused]
 * hears it take the focus. */
export function tvStop(options: {
  arrows?: TvArrows;
  /** Disabled, and passed over. */
  off?: () => boolean | undefined;
  group?: string;
  /** What the page shows (a video): a page opens with the remote on its
   * first one, not on the buttons above it. */
  content?: boolean;
  home?: () => boolean;
  layer?: string;
  key?: string;
  onFocused?: () => void;
}) {
  const away = TvAway();
  const stop: Stop = {
    arrows: options.arrows ?? 'all',
    group: options.group,
    content: options.content,
    home: options.home,
    layer: options.layer ?? TvLayer(),
    away: () => away() || !!options.off?.(),
    key: options.key,
  };
  // In a dialog the arrows are the platform's: the control only says
  // whether the focus is on it, for its look.
  if (stop.layer === 'none') {
    const here = signal(false);
    return {
      focused: here,
      focus: () => stop.ref?.focus(),
      props: {
        ref: (view: StopView) => (stop.ref = view),
        onFocus: () => {
          here.set(true);
          options.onFocused?.();
        },
        onBlur: () => here.set(false),
      },
    };
  }
  stops.add(stop);
  if (stop.key && stop.key === untracked(lost)) {
    lost.set('');
    setTimeout(() => stop.ref?.focus(), 0);
  }
  cleanup(() => {
    stops.delete(stop);
    if (untracked(at) === stop) {
      lost.set(stop.key ?? '');
      at.set(null);
    }
  });
  return {
    focused: () => at() === stop,
    /** Gives it the remote's focus. */
    focus: () => void give(stop),
    props: {
      ref: (view: StopView) => (stop.ref = view),
      onFocus: () => {
        released.set(false);
        lost.set('');
        at.set(stop);
        if (stop.group && stop.key) lastIn.set(stop.group, stop.key);
        if (given !== stop)
          stop.ref?.reveal({vertical: 'nearest', horizontal: 'nearest'});
        options.onFocused?.();
      },
      onBlur: () => {
        if (untracked(at) === stop) at.set(null);
      },
    },
  };
}

/** The same for a component of `nsh/base` (an input, a slider), which says
 * only that the focus came into it: spread the result on it. Nothing off a
 * TV. */
export function tvControl(
  options: Pick<Parameters<typeof tvStop>[0], 'arrows' | 'off'>,
) {
  if (!tv()) return undefined;
  const {ref, onFocus, onBlur} = tvStop(options).props;
  return {
    ref: (view: ViewRef | SliderRef) =>
      ref(
        'node' in view
          ? {
              focus: () => view.focus(),
              measure: () => view.node.measure(),
              reveal: options => view.node.reveal(options),
            }
          : view,
      ),
    onFocusIn: onFocus,
    onFocusOut: onBlur,
  };
}

/** The pressed look of one of the TV's own controls (`TvPress`): while OK
 * is held on it, it sinks to [to] of its size and dims; let go, it comes
 * back. Spread [props] on the view and [style] into its style. */
export function tvPress(to: number = TV.pressScale) {
  const held = signal(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const letGo = () => {
    clearTimeout(timer);
    held.set(false);
  };
  const hold = () => {
    clearTimeout(timer);
    held.set(true);
    timer = setTimeout(letGo, TV.pressShown);
  };
  cleanup(letGo);
  return {
    held,
    props: {
      onKeyDown: (e: {key: string; repeat?: boolean}) => {
        if (e.key === 'Enter' && !e.repeat) hold();
      },
      onKeyUp: (e: {key: string}) => {
        if (e.key === 'Enter') letGo();
      },
      onPressDown: hold,
      onPressUp: letGo,
    },
    style: () =>
      held()
        ? {transform: [{scale: to}], opacity: TV.pressOpacity}
        : {transform: [{scale: 1}], opacity: 1},
  };
}

/** The layer the remote works in: `search` while the TV's search page is
 * over the pages. */
export const tvLayer = signal('page');

/** The arrows were left to the platform until the remote is on a stop
 * again. */
const released = signal(false);

const NOWHERE: TvBox = {x: 0, y: 0, width: 0, height: 0};

async function boxOf(stop: Stop): Promise<TvBox> {
  const m = await stop.ref?.measure();
  if (!m) return NOWHERE;
  return {
    x: m.pagePosition.x,
    y: m.pagePosition.y,
    width: m.bounds.size.width,
    height: m.bounds.size.height,
  };
}

/** The stops of the layer shown, and each as the Rust side sees it. */
async function shown(): Promise<{pool: Stop[]; seen: TvStop[]}> {
  const layer = untracked(tvLayer);
  const pool = [...stops].filter(
    s => s.layer === layer && s.ref && !untracked(s.away),
  );
  const boxes = await Promise.all(pool.map(boxOf));
  const seen = pool.map((s, i) => ({
    at: boxes[i],
    group: s.group ?? '',
    home: s.group === 'nav' && !!s.home?.(),
    left: !!s.key && lastIn.get(s.group ?? '') === s.key,
    content: !!s.content,
  }));
  return {pool, seen};
}

/** Moves the focus one stop [direction] from the stop it is on. */
async function move(direction: 'up' | 'down' | 'left' | 'right') {
  // A stop drawn anew (its row came again) stands for the one it
  // replaced until it takes the focus.
  const from =
    untracked(at) ?? [...stops].find(s => s.key && s.key === untracked(lost));
  if (!from) return;
  const {pool, seen} = await shown();
  const index = pool.indexOf(from);
  if (index < 0) return;
  // The menu's panel runs from the screen's edge: its closed width ends
  // past the safe area.
  const next = Tv.step(index, seen, direction, TV.safeX + TV.navClosed);
  // The menu's ends keep the focus where it is.
  if (next === index) return;
  // Nothing of the TV's that way: the next arrow is the platform's, which
  // finds the page's other controls.
  if (next < 0) released.set(true);
  else pool[next].ref?.focus();
}

/** How long a stop has to take the focus it was given, and how often
 * another is asked. */
const TAKES_MS = 100;
const TRIES = 10;
/** Counts the askings: a later one ends those before it. */
let asked = 0;

/** Puts the focus on the stop [find] names. A page still coming in, or one
 * its videos draw anew meanwhile, has views that take no focus: the remote
 * would be nowhere, so it is asked again until the focus is there or the
 * user has moved it. */
async function land(find: () => Stop | Promise<Stop | undefined>) {
  const before = untracked(at);
  const turn = ++asked;
  for (let i = 0; i < TRIES; i++) {
    const stop = await find();
    if (turn !== asked) return;
    stop?.ref?.focus();
    await new Promise(done => setTimeout(done, TAKES_MS));
    const now = untracked(at);
    if (turn !== asked || (now && (now === stop || now !== before))) return;
  }
}

/** The stop a page gives the focus to itself, not the user's arrows: what
 * the page shows stays where it is (Flutter's `requestFocus`). */
let given: Stop | null = null;

async function give(stop: Stop) {
  given = stop;
  await land(() => stop);
  if (given === stop) given = null;
}

/** Puts the focus on the first stop of the page (`focusFirstOnTv`). */
export function focusPage(): Promise<void> {
  return land(async () => {
    const {pool, seen} = await shown();
    return pool[Tv.first(seen)];
  });
}

/** Puts the focus on the side menu, on the page shown (Back on a page). */
export function focusMenu(): boolean {
  const home = [...stops].find(s => s.group === 'nav' && s.home?.());
  if (!home?.ref || untracked(tvGroup) === 'nav') return false;
  home.ref.focus();
  return true;
}

/** Whether the remote is on a stop of the TV. */
export function tvFocused(): boolean {
  return untracked(at) !== null;
}

/** Whether the remote is on the side menu. */
export function inMenu(): boolean {
  return untracked(tvGroup) === 'nav';
}

/** Takes the arrows before they move the focus: the player's, which seek
 * and show its bars while they are hidden. True when it took the key. */
export const tvArrows = signal<
  ((direction: 'up' | 'down' | 'left' | 'right') => boolean) | null
>(null);

/** Binds the arrows while the remote is on a stop of the TV; with the
 * focus elsewhere they are the platform's. */
export function startTvKeys(): void {
  const held = computed((): TvArrows => {
    if (!tv() || released()) return 'none';
    return at()?.arrows ?? (lost() ? 'all' : 'none');
  });
  effect(() => {
    const unbind = ARROWS[held()].map(direction =>
      keymap.bind(
        direction,
        () => {
          if (!untracked(tvArrows)?.(direction)) void move(direction);
        },
        {repeat: true},
      ),
    );
    cleanup(() => unbind.forEach(u => u()));
  });
}
