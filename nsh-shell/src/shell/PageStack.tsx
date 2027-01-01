// The pages of the app, each in its own layer, so that the page being left
// or gone back to is drawn under or over the other while one gives way
// (`app/page-motion.ts`), and under a finger swiping a pushed page away.
// The page under a pushed one is kept, hidden, as Flutter keeps the route
// below.
//
// A page over the whole window (`bare`) is drawn over the shell, whose bars
// move with the page they belong to and are there again as it comes back.
// It carries its own copy of what lies under the pages (`ground`: the
// skin's backdrop with the page colour over it), placed where the window's
// is, as a Flutter route paints its own background: it covers the page
// under it and looks the same moving and at rest. The copy stays at rest
// too: taken away as the page under it is hidden, it left a frame on iOS
// in which that page showed through.
//
// A section left for another (Home for History, say) rests the same way: it
// is not drawn or laid out, and coming back to it builds nothing and finds
// its list where it was (Flutter's PageStorage keeps the offset). At most
// `RESTING` sections rest, the longest unseen leaves first; one rested for
// `REST_MS` is built again, so that it loads what is new; none rest while
// the app is in the background or in Low resource mode.
import {
  createMotion,
  effect,
  type JSX,
  lifecycle,
  type MotionSpec,
  signal,
  type Signal,
  type Size,
  untracked,
  View,
  windowSize,
} from 'nsh';
import {rtl} from '../app/l10n';
import {lowResource} from '../app/looks';
import {isPop, page, type Page, previousPage, sectionOf} from '../app/nav';
import {bare, keyOf, pushed, transitionBetween} from '../app/page-motion';
import {
  newPageLists,
  OwnPage,
  type PageLists,
  showPage,
} from '../app/page-scroll';
import {pageSwipe} from '../app/page-swipe';
import {PageAway} from '../app/page-away';

/** How many sections rest besides the page shown and the one under it. */
const RESTING = 2;
/** The other pages that rest, to be found where they were left. */
const LISTS: Page['name'][] = [
  'search',
  'playlist',
  'youtubePlaylist',
  'channel',
];
/** How long a section rests before it is built again, in milliseconds. */
const REST_MS = 10 * 60 * 1000;

type Layer = {
  id: number;
  page: Signal<Page>;
  /** Not the page the app is on: it takes no touches and is not read out. */
  behind: Signal<boolean>;
  /** Covers the other page with the page colour while it lies on top;
   * a page over the whole window always covers, with its ground. */
  opaque: Signal<boolean>;
  /** Kept under a pushed page, not drawn until it shows again. */
  hidden: Signal<boolean>;
  /** Its lists, for the scroll keys and a second press of its tab. */
  lists: PageLists;
  /** A section at rest: out of sight with its layout kept, so that its
   * list holds its rows (a view that is not laid out drops them). */
  rested: Signal<boolean>;
  /** When it went to rest, in milliseconds. */
  restedAt: number;
  move: Signal<{spec: MotionSpec; done: () => void} | undefined>;
};

/** The pages: [shell] takes the app's bars with the page area, whose pages
 * [pages] draws, and lies under the pages over the whole window. */
export function PageStack(props: {
  hidden: boolean;
  /** Whether the app shows its bottom bar. */
  bottomTabs: () => boolean;
  /** The page colour. */
  fill: string;
  /** What lies under the pages, as large as the window. */
  ground: () => JSX.Element;
  /** What the system covers of the end of a page over the whole window. */
  foot: () => number;
  render: (page: () => Page) => JSX.Element;
  shell: (pages: JSX.Element) => JSX.Element;
}) {
  let ids = 0;
  const layer = (to: Page): Layer => ({
    id: ids++,
    page: signal(to),
    behind: signal(false),
    opaque: signal(false),
    hidden: signal(false),
    lists: newPageLists(),
    rested: signal(false),
    restedAt: 0,
    move: signal<Layer['move'] extends Signal<infer T> ? T : never>(undefined),
  });
  let current = layer(untracked(page));
  showPage(current.lists);
  let under: Layer | undefined;
  /** The sections left, the latest last. */
  let resting: Layer[] = [];
  let change = 0;
  const layers = signal<Layer[]>([current]);
  /** Whether the shell shows: not under a page over the whole window that
   * has come to rest, where it keeps its layout. */
  const shellShown = signal(!untracked(() => bare(current.page())));
  /** The shell's own move, as such a page comes or goes. */
  const shellMove: Layer['move'] =
    signal<Layer['move'] extends Signal<infer T> ? T : never>(undefined);
  /** Only the page the app is on, and under a pushed one the page it came
   * from, out of sight. */
  const settle = () => {
    showPage(current.lists);
    current.behind.set(false);
    current.opaque.set(false);
    current.hidden.set(false);
    current.rested.set(false);
    current.move.set(undefined);
    const over = bare(current.page());
    shellShown.set(!over);
    shellMove.set(undefined);
    resting = resting.filter(l => l !== current && l !== under);
    under?.rested.set(false);
    for (const l of resting) l.rested.set(true);
    for (const l of [...resting, ...(under ? [under] : [])]) {
      l.behind.set(true);
      // Out of sight with the shell, it keeps its layout.
      l.hidden.set(!(l === under && over && !bare(l.page())));
      l.move.set(undefined);
    }
    layers.set([...resting, ...(under ? [under] : []), current]);
  };
  /** Whether [p] is a page which may rest: a section's own, or one with a
   * list to come back to. */
  const rests = (p: Page) =>
    (sectionOf(p) === p.name || LISTS.includes(p.name)) &&
    !untracked(lowResource) &&
    untracked(lifecycle) !== 'background';
  /** Takes the rested layer of [key] out, if it is fresh enough to show;
   * the page a video was opened from is, however long the video. */
  const wake = (key: string, now: number, from: Page): Layer | undefined => {
    const at = resting.findIndex(l => keyOf(l.page()) === key);
    if (at < 0) return undefined;
    const [found] = resting.splice(at, 1);
    return from.name === 'watch' || now - found.restedAt < REST_MS
      ? found
      : undefined;
  };
  // Nothing rests behind an app nobody looks at.
  effect(() => {
    if (lifecycle() !== 'background' && !lowResource()) return;
    untracked(() => {
      if (resting.length === 0) return;
      resting = [];
      layers.set(layers().filter(l => l === current || l === under));
    });
  });
  /** Whether [under] is only there for the swipe under way. */
  let borrowed = false;
  const lend = () => {
    const before = previousPage();
    if (!pushed(current.page()) || !before) return;
    change++;
    borrowed = !under || keyOf(under.page()) !== keyOf(before);
    if (borrowed) under = layer(before);
    under!.behind.set(true);
    under!.hidden.set(false);
    current.opaque.set(true);
    if (!bare(under!.page())) shellShown.set(true);
    layers.set([...resting, under!, current]);
  };
  let lent = false;

  effect(() => {
    const to = page();
    const swiping = pageSwipe() !== undefined;
    untracked(() => {
      const from = current.page();
      const key = keyOf(to);
      if (key === keyOf(from)) {
        current.page.set(to);
        if (swiping && !lent) {
          lent = true;
          lend();
        } else if (!swiping && lent) {
          lent = false;
          if (borrowed) under = undefined;
          settle();
        }
        return;
      }
      lent = false;
      const generation = ++change;
      const back = isPop(to);
      const kept = back && under && keyOf(under.page()) === key;
      const moves = transitionBetween(from, to, back, props.bottomTabs());
      const route = back ? pushed(from) : pushed(to);
      // A swipe has already brought the page underneath into place.
      if (kept && swiping) {
        current = under!;
        under = undefined;
        current.page.set(to);
        return settle();
      }
      // Within one feature the view stays, with what it has open.
      if (
        to.name === from.name &&
        !kept &&
        !(route && !back) &&
        bare(to) === bare(from)
      ) {
        current.page.set(to);
        under = undefined;
        settle();
        const spec = moves?.incoming;
        current.move.set(spec && {spec, done: () => {}});
        return;
      }
      const leaving = current;
      const now = Date.now();
      const woken = kept ? undefined : wake(key, now, from);
      const beneath = kept ? undefined : under;
      current = kept ? under! : (woken ?? layer(to));
      under = route && !back && to.name !== 'watch' ? leaving : undefined;
      const putToRest = (l: Layer) => {
        l.restedAt = now;
        resting.push(l);
        if (resting.length > RESTING) resting.shift();
      };
      // The page under one a video is opened from is gone back to as well.
      if (to.name === 'watch' && beneath && beneath !== current) {
        if (rests(beneath.page())) putToRest(beneath);
      }
      // A page gone back from is over with, a section is not.
      if (under !== leaving && rests(from)) {
        if (!back || sectionOf(from) === from.name) putToRest(leaving);
      }
      showPage(current.lists);
      if (kept || woken) {
        current.page.set(to);
        current.behind.set(false);
        current.hidden.set(false);
        current.rested.set(false);
      }
      if (!moves) return settle();
      leaving.behind.set(true);
      let playing = 0;
      const done = () => {
        if (--playing === 0 && generation === change) settle();
      };
      const play = (target: Layer, spec: MotionSpec | undefined) => {
        if (spec) playing++;
        const move = spec && {spec, done};
        // The bars belong to the shell's page: they move as one.
        const whole = bare(from) !== bare(to) && !bare(target.page());
        target.move.set(whole ? undefined : move);
        if (whole) shellMove.set(move);
      };
      shellShown.set(!bare(from) || !bare(to));
      const incomingOver = moves.over === 'incoming';
      current.opaque.set(moves.opaque && incomingOver);
      leaving.opaque.set(moves.opaque && !incomingOver);
      play(current, moves.incoming);
      play(leaving, moves.leaving);
      const rest = resting.filter(l => l !== leaving);
      layers.set(
        incomingOver
          ? [...rest, leaving, current]
          : [...rest, current, leaving],
      );
    });
  });

  /** Plays each move [moves] is given. */
  const moving = (moves: Layer['move']) => {
    const m = createMotion();
    effect(() => {
      const move = moves();
      m.reset();
      // Reduced motion keeps its short fade, which NSH would skip.
      if (move)
        void m.play(move.spec, {ignoreReduceMotion: true}).then(move.done);
    });
    return m.style;
  };
  /** Whether a swipe back takes a page off the shell: it moves as one. */
  const shellUnder = () =>
    layers().some(l => l.behind() && !l.hidden() && !bare(l.page())) &&
    bare(page());
  /** Where a swipe has the page on top, the finger's way, and the one
   * [behind] it, a third of the width back. */
  const swiped = (behind: boolean) => {
    const x = pageSwipe();
    if (!x || layers().length < 2) return undefined;
    if (!behind) return x;
    const width = windowSize().width;
    return x.interpolate(
      rtl()
        ? {inputRange: [-width, 0], outputRange: [0, width / 3]}
        : {inputRange: [0, width], outputRange: [-width / 3, 0]},
    );
  };

  /** Where the pages lie in the window. */
  const origin = signal({x: 0, y: 0});

  function LayerView(own: {layer: Layer}) {
    const m = moving(own.layer.move);
    const over = () => bare(own.layer.page());
    const away = () => own.layer.behind() || props.hidden;
    const x = () =>
      own.layer.behind() && !over() && shellUnder()
        ? undefined
        : swiped(own.layer.behind());
    return (
      <View
        testID={
          own.layer.hidden()
            ? undefined
            : own.layer.behind()
              ? 'page-behind'
              : 'page-front'
        }
        accessibilityElementsHidden={own.layer.behind()}
        importantForAccessibility={
          own.layer.behind() ? 'no-hide-descendants' : 'auto'
        }
        style={{
          position: 'absolute',
          top: 0,
          right: 0,
          bottom: 0,
          left: 0,
          flexDirection: 'column',
          // Kept laid out: a page that lost its width would draw its narrow
          // layout, and be built again as it comes back.
          visibility:
            own.layer.hidden() || own.layer.rested() ? 'hidden' : 'visible',
          pointerEvents: own.layer.behind() ? 'none' : 'auto',
          backgroundColor:
            own.layer.opaque() && !over() ? props.fill : undefined,
          opacity: m.opacity,
          transform: x() ? [{translateX: x()!}] : m.transform,
          // No bar is under a page over the whole window.
          paddingBottom: over() ? props.foot() : 0,
        }}
      >
        <If when={over()}>
          <View
            testID="page-ground"
            accessible={false}
            style={{
              position: 'absolute',
              top: 0,
              right: 0,
              bottom: 0,
              left: 0,
              overflow: 'hidden',
              pointerEvents: 'none',
            }}
          >
            <View
              style={{
                position: 'absolute',
                left: -origin().x,
                top: -origin().y,
                ...windowSize(),
              }}
            >
              {props.ground()}
            </View>
          </View>
        </If>
        <OwnPage.Provider value={own.layer.lists}>
          <PageAway.Provider value={away}>
            {props.render(() => own.layer.page())}
          </PageAway.Provider>
        </OwnPage.Provider>
      </View>
    );
  }

  const drawn = (over: boolean) => (
    <Each of={layers().filter(l => bare(l.page()) === over)} key={l => l.id}>
      {l => <LayerView layer={l()} />}
    </Each>
  );
  let size: Size = {width: 0, height: 0};
  const m = moving(shellMove);
  const x = () => (shellUnder() ? swiped(true) : undefined);
  return (
    <View
      style={{flex: 1}}
      onLayout={e => {
        const {x, y} = e.bounds.origin;
        if (x !== origin().x || y !== origin().y) origin.set({x, y});
      }}
    >
      <View
        testID="shell"
        accessibilityElementsHidden={bare(page())}
        importantForAccessibility={
          bare(page()) ? 'no-hide-descendants' : 'auto'
        }
        style={{
          flex: 1,
          visibility: shellShown() ? 'visible' : 'hidden',
          pointerEvents: bare(page()) ? 'none' : 'auto',
          opacity: m.opacity,
          transform: x() ? [{translateX: x()!}] : m.transform,
        }}
      >
        {props.shell(
          <View
            onLayout={e => {
              if (!props.hidden) size = e.bounds.size;
            }}
            // Under a video the pages keep the size they had: the bars and
            // the rail beside them may go.
            style={
              props.hidden
                ? {position: 'absolute', visibility: 'hidden', ...size}
                : {flex: 1}
            }
          >
            {drawn(false)}
          </View>,
        )}
      </View>
      {drawn(true)}
    </View>
  );
}
