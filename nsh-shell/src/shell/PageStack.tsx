// The pages of the app, each in its own layer, so that the page being left
// or gone back to is drawn under or over the other while one gives way
// (`app/page-motion.ts`), and under a finger swiping a pushed page away.
// The page under a pushed one is kept, hidden, as Flutter keeps the route
// below. There is never more than the one other page.
import {
  createMotion,
  effect,
  type JSX,
  type MotionSpec,
  signal,
  type Signal,
  untracked,
  View,
  windowSize,
} from 'nsh';
import {rtl} from '../app/l10n';
import {isPop, page, type Page, previousPage} from '../app/nav';
import {keyOf, pushed, transitionBetween} from '../app/page-motion';
import {keptScrollKeys} from '../app/page-scroll';
import {pageSwipe} from '../app/page-swipe';

type Layer = {
  id: number;
  page: Signal<Page>;
  /** Not the page the app is on: it takes no touches and is not read out. */
  behind: Signal<boolean>;
  /** Covers the other page with the page colour while it lies on top. */
  opaque: Signal<boolean>;
  /** Kept under a pushed page, not drawn until it shows again. */
  hidden: Signal<boolean>;
  /** Gives the scroll keys back to its list. */
  keys?: () => void;
  move: Signal<{spec: MotionSpec; done: () => void} | undefined>;
};

export function PageStack(props: {
  hidden: boolean;
  /** Whether the app shows its bottom bar. */
  bottomTabs: () => boolean;
  /** The page colour. */
  fill: string;
  render: (page: () => Page) => JSX.Element;
}) {
  let ids = 0;
  const layer = (to: Page): Layer => ({
    id: ids++,
    page: signal(to),
    behind: signal(false),
    opaque: signal(false),
    hidden: signal(false),
    move: signal<Layer['move'] extends Signal<infer T> ? T : never>(undefined),
  });
  let current = layer(untracked(page));
  let under: Layer | undefined;
  let change = 0;
  const layers = signal<Layer[]>([current]);
  /** Only the page the app is on, and under a pushed one the page it came
   * from, out of sight. */
  const settle = () => {
    current.behind.set(false);
    current.opaque.set(false);
    current.hidden.set(false);
    current.move.set(undefined);
    if (under) {
      under.behind.set(true);
      under.hidden.set(true);
      under.move.set(undefined);
      layers.set([under, current]);
    } else layers.set([current]);
  };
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
    layers.set([under!, current]);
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
        current.keys?.();
        current.page.set(to);
        return settle();
      }
      // Within one feature the view stays, with what it has open.
      if (to.name === from.name && !kept && !(route && !back)) {
        current.page.set(to);
        under = undefined;
        settle();
        const spec = moves?.incoming;
        current.move.set(spec && {spec, done: () => {}});
        return;
      }
      const leaving = current;
      leaving.keys = keptScrollKeys();
      current = kept ? under! : layer(to);
      under = route && !back && to.name !== 'watch' ? leaving : undefined;
      if (kept) {
        current.page.set(to);
        current.keys?.();
        current.behind.set(false);
        current.hidden.set(false);
      }
      if (!moves) return settle();
      leaving.behind.set(true);
      let playing = 0;
      const done = () => {
        if (--playing === 0 && generation === change) settle();
      };
      const play = (target: Layer, spec: MotionSpec | undefined) => {
        if (spec) playing++;
        target.move.set(spec && {spec, done});
      };
      const incomingOver = moves.over === 'incoming';
      current.opaque.set(moves.opaque && incomingOver);
      leaving.opaque.set(moves.opaque && !incomingOver);
      play(current, moves.incoming);
      play(leaving, moves.leaving);
      layers.set(incomingOver ? [leaving, current] : [current, leaving]);
    });
  });

  function LayerView(own: {layer: Layer}) {
    const m = createMotion();
    effect(() => {
      const move = own.layer.move();
      m.reset();
      // Reduced motion keeps its short fade, which NSH would skip.
      if (move)
        void m.play(move.spec, {ignoreReduceMotion: true}).then(move.done);
    });
    /** Where a swipe has this page: the finger's way for the one on top, a
     * third of the width behind for the one under it. */
    const swiped = () => {
      const x = pageSwipe();
      if (!x || layers().length < 2) return undefined;
      if (!own.layer.behind()) return x;
      const width = windowSize().width;
      return x.interpolate(
        rtl()
          ? {inputRange: [-width, 0], outputRange: [0, width / 3]}
          : {inputRange: [0, width], outputRange: [-width / 3, 0]},
      );
    };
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
          display: own.layer.hidden() ? 'none' : 'flex',
          pointerEvents: own.layer.behind() ? 'none' : 'auto',
          backgroundColor: own.layer.opaque() ? props.fill : undefined,
          opacity: m.style.opacity,
          transform: swiped() ? [{translateX: swiped()!}] : m.style.transform,
        }}
      >
        {props.render(() => own.layer.page())}
      </View>
    );
  }

  return (
    <View style={{flex: 1, display: props.hidden ? 'none' : 'flex'}}>
      <Each of={layers()} key={l => l.id}>
        {l => <LayerView layer={l()} />}
      </Each>
    </View>
  );
}
