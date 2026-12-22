import {
  createAnimatedValue,
  cleanup,
  PanResponder,
  platform,
  signal,
  Text,
  View,
} from 'nsh';
import {Phone} from 'lumtub-native';
import {tr} from '../app/l10n';
import {clock} from '../app/clock';
import {nudge, tick} from '../app/haptics';
import {BACK_EDGE} from '../shell/EdgeSwipe';
import {space, tint, type, duration} from '../ui';

/** How far, in points, a finger moves before it swipes rather than taps
 * (Flutter's `kTouchSlop`). */
const SLOP = 18;
/** How long a finger rests before it holds, and how soon a second tap
 * makes a double tap, in milliseconds (Flutter's `kLongPressTimeout`,
 * `kDoubleTapTimeout`). */
const HOLD_AFTER = 500;
const DOUBLE_TAP_WITHIN = 300;
/** How long what a gesture did stays over the picture, in milliseconds. */
const FEEDBACK_SHOWN = 700;

/** What the gestures read and change of the player. */
export interface TouchPlayer {
  /** Where it is and how long the video is, in seconds. */
  position: () => number;
  length: () => number;
  playing: () => boolean;
  volume: () => number;
  /** The picture's brightness, -50 to 50. */
  brightness: () => number;
  speed: () => number;
  fit: () => string;
  /** What an up or down swipe does: as Settings says outside fullscreen
   * on a phone, else `adjust`. */
  swipe: () => string;
  toggleBars: () => void;
  /** Plays or pauses; true when it plays now. */
  toggle: () => boolean;
  seek: (seconds: number) => void;
  setVolume: (value: number) => void;
  setBrightness: (value: number) => void;
  /** Plays at [rate] for as long as the finger holds, without keeping it. */
  holdSpeed: (rate: number) => void;
  setFit: (fit: string) => void;
  fullScreen: () => void;
  leave: () => void;
}

/** The picture under a finger, as the Flutter app's player controls
 * (lib/ui/player_controls.dart `_surface`): a tap shows or hides the
 * controls, a double tap plays or pauses, holding plays at 2x, a swipe
 * sideways seeks, up or down changes brightness on the left half and
 * volume on the right (or, as Settings says outside fullscreen on a
 * phone, goes full screen or leaves the video), and a pinch fills the
 * screen or shows the whole picture. */
export function TouchSurface(props: {player: TouchPlayer}) {
  const p = props.player;
  const feedback = signal('');
  // The bubble fades in and out; a new value while it shows changes it in
  // place (`_FeedbackBubble`).
  const bubble = createAnimatedValue(0);
  const box = {width: 0, height: 0};
  let feedbackTimer: ReturnType<typeof setTimeout> | undefined;
  let holdTimer: ReturnType<typeof setTimeout> | undefined;
  let tapTimer: ReturnType<typeof setTimeout> | undefined;
  let axis: 'sideways' | 'upDown' | '' = '';
  let left = false;
  let from = 0;
  let to: number | undefined;
  let carry = 0;
  let lastDy = 0;
  let held: number | undefined;
  let spread = 0;
  let pinched = 0;

  const fade = (to: number) =>
    bubble.timing(to, {duration: duration('normal'), easing: 'linear'});
  const show = (text: string) => {
    feedback.set(text);
    void fade(1);
    if (feedbackTimer) clearTimeout(feedbackTimer);
    feedbackTimer = setTimeout(
      () =>
        void fade(0).then(({finished}) => {
          if (finished) feedback.set('');
        }),
      FEEDBACK_SHOWN,
    );
  };
  const distance = (touches: {pageX: number; pageY: number}[]) =>
    touches.length < 2
      ? 0
      : Math.hypot(
          touches[0].pageX - touches[1].pageX,
          touches[0].pageY - touches[1].pageY,
        );
  const stopTimers = () => {
    if (holdTimer) clearTimeout(holdTimer);
    holdTimer = undefined;
  };
  cleanup(() => {
    stopTimers();
    if (tapTimer) clearTimeout(tapTimer);
    if (feedbackTimer) clearTimeout(feedbackTimer);
  });
  const release = () => {
    if (held === undefined) return;
    p.holdSpeed(held);
    held = undefined;
  };
  const tap = () => {
    if (tapTimer) {
      clearTimeout(tapTimer);
      tapTimer = undefined;
      tick();
      show(p.toggle() ? tr('Pause') : tr('Play'));
      return;
    }
    tapTimer = setTimeout(() => {
      tapTimer = undefined;
      p.toggleBars();
    }, DOUBLE_TAP_WITHIN);
  };
  const stepUpDown = (dy: number) => {
    if (p.swipe() !== 'adjust') return;
    const [whole, rest] = Phone.swipeSteps(carry, dy, box.height, left);
    carry = rest;
    if (whole === 0) return;
    if (left) {
      const value = Math.max(-50, Math.min(50, p.brightness() + whole));
      p.setBrightness(value);
      show(tr('Brightness {0}', value > 0 ? `+${value}` : `${value}`));
    } else {
      const value = Math.max(0, p.volume() + whole);
      p.setVolume(value);
      show(`${Math.round(p.volume())}%`);
    }
  };

  const responder = PanResponder.create({
    onStartShouldSetPanResponder: () => true,
    // A finger down at the screen's edge is left to the back swipe.
    onShouldBlockNativeResponder: e =>
      !(platform.os === 'ios' && e.pageX <= BACK_EDGE),
    onPanResponderGrant: e => {
      axis = '';
      to = undefined;
      carry = 0;
      lastDy = 0;
      left = e.locationX < box.width / 2;
      pinched = spread = distance(e.touches);
      stopTimers();
      holdTimer = setTimeout(() => {
        holdTimer = undefined;
        if (axis || spread > 0 || !p.playing()) return;
        held = p.speed();
        const rate = Phone.heldRate(held);
        nudge();
        p.holdSpeed(rate);
        show(tr('Playing at {0}x', `${rate}`));
      }, HOLD_AFTER);
    },
    onPanResponderMove: (e, g) => {
      if (e.touches.length >= 2) {
        stopTimers();
        if (spread === 0) spread = distance(e.touches);
        pinched = distance(e.touches);
        return;
      }
      if (spread > 0 || held !== undefined) return;
      if (!axis && Math.max(Math.abs(g.dx), Math.abs(g.dy)) > SLOP) {
        stopTimers();
        axis = Math.abs(g.dx) > Math.abs(g.dy) ? 'sideways' : 'upDown';
        from = p.position();
        lastDy = g.dy;
      }
      if (axis === 'sideways' && p.length() > 0) {
        to = Phone.seekTo(from, p.length(), g.dx, box.width);
        show(`${clock(to)} / ${clock(p.length())}`);
      } else if (axis === 'upDown') {
        stepUpDown(g.dy - lastDy);
        lastDy = g.dy;
      }
    },
    onPanResponderRelease: (_, g) => {
      stopTimers();
      if (held !== undefined) return release();
      if (spread > 0) {
        const fit = Phone.pinchFit(pinched / spread, p.fit());
        spread = 0;
        if (fit) {
          p.setFit(fit);
          show(fit === 'cover' ? tr('Crop') : tr('Auto'));
        }
        return;
      }
      if (axis === 'sideways' && to !== undefined) return p.seek(to);
      if (axis === 'upDown' && p.swipe() === 'screen') {
        const end = Phone.swipeEnd(g.dy, g.vy);
        if (end === 'fullscreen') p.fullScreen();
        else if (end === 'leave') p.leave();
        return;
      }
      if (!axis) tap();
    },
    onPanResponderTerminate: () => {
      stopTimers();
      release();
      spread = 0;
      axis = '';
    },
  });

  return (
    <View
      accessible={false}
      testID="touch-surface"
      style={{position: 'absolute', left: 0, top: 0, right: 0, bottom: 0}}
      onLayout={e => {
        box.width = e.bounds.size.width;
        box.height = e.bounds.size.height;
      }}
      {...responder.panHandlers}
    >
      <If when={feedback()}>
        <View
          style={{
            position: 'absolute',
            left: 0,
            right: 0,
            top: 0,
            bottom: 0,
            alignItems: 'center',
            justifyContent: 'center',
            pointerEvents: 'none',
            opacity: bubble,
          }}
        >
          <View
            role="status"
            style={{
              borderRadius: 8,
              paddingHorizontal: space.md,
              paddingVertical: space.sm,
              backgroundColor: tint('video', 0.6),
            }}
          >
            <Text style={{color: tint('on-video'), fontSize: type.body}}>
              {feedback()}
            </Text>
          </View>
        </View>
      </If>
    </View>
  );
}
