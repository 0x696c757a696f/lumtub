import {
  createAnimatedValue,
  type JSX,
  platform,
  signal,
  View,
  windowSize,
} from 'nsh';
import {back, canGoBack, page} from '../app/nav';
import {pushed} from '../app/page-motion';
import {pageSwipe} from '../app/page-swipe';
import {rtl} from '../app/l10n';
import {EASE_OUT, TIMES} from '../app/motion';
import {tv} from '../app/tv';
import {Icon} from '../ui/Icon';
import {motionReduced} from '../ui/tokens';

/** How far in from the edge a swipe may start (NSH's edge pans'). */
export const BACK_EDGE = 20;
/** Letting go faster than this goes back, in points a second. */
const FLICK = 700;
/** Going back this fast as it is let go takes the swipe back. */
const FLICK_BACK = 200;
/** The quickest the page finishes its way, in milliseconds. */
const QUICKEST = 100;
/** `EASE_OUT`'s speed at its start, in ways per duration. */
const START_SPEED = 1 / 0.58;
/** How long the page takes over the [way] left, so it goes on as fast as the
 * finger did ([speed], points a second), and at [most]. */
export const lasting = (way: number, speed: number, most: number) =>
  speed > 0
    ? Math.min(most, Math.max(QUICKEST, (START_SPEED * way * 1000) / speed))
    : most;

/** Whether letting go [way] points in, at [speed] toward the end side, goes
 * back; [far] is as far as a slow one has to come. */
export const goesBack = (way: number, speed: number, far: number) =>
  speed > FLICK || (way > far && speed > -FLICK_BACK);
/** The back arrow's size, where the page stays put. */
const ARROW = 44;

/** The iPhone's swipe from the start edge back to the page before (Flutter
 * `EdgeSwipeBack`; Android has its own back gesture). The page follows the
 * finger. Where [follows] says no (a video shows, which is a native view)
 * the page stays put and a back arrow comes in from the edge instead.
 * Letting go a third of the way across, or flicking, goes back; flicking
 * the other way stays. */
export function EdgeSwipe(props: {
  follows: () => boolean;
  children?: JSX.Element;
}) {
  if (platform.os !== 'ios' || tv()) return props.children;
  const x = createAnimatedValue(0);
  const arrowY = signal(0);
  const follows = signal(true);
  const swiping = signal(false);
  /** A pushed page: it alone follows the finger, the page before it drawn
   * underneath (Flutter's own route swipe). */
  const route = signal(false);
  const stop = () => {
    pageSwipe.set(undefined);
    route.set(false);
  };
  const toward = (along: number) => (rtl() ? -along : along);
  const active = () => (page(), canGoBack());
  /** The finger's way toward the end side, never past where it began. */
  const along = () => (rtl() ? x.mul(-1) : x);
  const far = () => Math.max(1, windowSize().width / 3);
  const moved = () =>
    x.interpolate({
      inputRange: rtl() ? [-10000, 0] : [0, 10000],
      outputRange: rtl() ? [-10000, 0] : [0, 10000],
    });
  const settle = (way: number, speed: number) => {
    if (motionReduced()) {
      x.set(0);
      stop();
    } else
      void x
        .timing(0, {
          duration: lasting(way, -speed, TIMES.backSettle),
          easing: EASE_OUT,
        })
        .then(({finished}) => finished && stop());
  };
  /** Goes back; over a pushed page once it has gone the rest of the way. */
  const leave = (way: number, speed: number) => {
    const gone = () => {
      // The page before is in place first, then nothing moves any more.
      back();
      stop();
      x.set(0);
    };
    if (!route() || motionReduced()) {
      // Back in place first, in the same frame as the page before.
      x.set(0);
      back();
      stop();
    } else {
      const {width} = windowSize();
      void x
        .timing(rtl() ? -width : width, {
          duration: lasting(width - way, speed, TIMES.swipeAway),
          easing: EASE_OUT,
        })
        .then(gone);
    }
  };
  return (
    <View
      style={{flex: 1}}
      panActivation={active() ? {edge: rtl() ? 'right' : 'left'} : undefined}
      pan={active() ? {x} : undefined}
      onPanStart={
        active()
          ? e => {
              swiping.set(true);
              follows.set(props.follows());
              route.set(follows() && pushed(page()));
              if (route()) {
                x.set(0);
                pageSwipe.set(x);
              }
              arrowY.set(e.origin.y);
            }
          : undefined
      }
      onPanEnd={
        active()
          ? e => {
              swiping.set(false);
              const way = Math.max(0, toward(e.translation.x));
              const speed = toward(e.velocity.x);
              if (goesBack(way, speed, far())) leave(way, speed);
              else settle(way, speed);
            }
          : undefined
      }
    >
      <View
        style={{
          flex: 1,
          transform: [{translateX: follows() && !route() ? moved() : 0}],
        }}
      >
        {props.children}
      </View>
      {/* Where a swipe back starts, for the tests' finger. */}
      <View
        testID="back-edge"
        accessible={false}
        style={{position: 'absolute', start: 0, top: 0, bottom: 0, width: 2}}
      />
      <If when={swiping() && !follows()}>
        <View
          accessible={false}
          style={{
            position: 'absolute',
            pointerEvents: 'none',
            start: -ARROW / 2,
            top: arrowY() - ARROW / 2,
            width: ARROW,
            height: ARROW,
            opacity: along().interpolate({
              inputRange: [0, far()],
              outputRange: [0, 1],
            }),
            transform: [
              {
                translateX: x.interpolate({
                  inputRange: rtl() ? [-far(), 0] : [0, far()],
                  outputRange: rtl() ? [-24, 0] : [0, 24],
                }),
              },
            ],
          }}
        >
          <View class="bg-raised shadow-lg" style={circle}>
            <Icon name="arrowLeft" />
          </View>
          {/* Filled once letting go would go back. */}
          <View
            class="bg-primary"
            style={{
              ...circle,
              opacity: along().interpolate({
                inputRange: [far() - 1, far()],
                outputRange: [0, 1],
              }),
            }}
          >
            <Icon name="arrowLeft" tone="primary-foreground" />
          </View>
        </View>
      </If>
    </View>
  );
}

const circle = {
  position: 'absolute',
  width: ARROW,
  height: ARROW,
  borderRadius: ARROW / 2,
  alignItems: 'center',
  justifyContent: 'center',
} as const;
