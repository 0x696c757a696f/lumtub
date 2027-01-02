import {cleanup, effect, PanResponder, platform, untracked, View} from 'nsh';
import {Phone} from 'lumtub-native';
import {tr} from '../app/l10n';
import {clock} from '../app/clock';
import {nudge, tick} from '../app/haptics';
import {BACK_EDGE} from '../shell/EdgeSwipe';
import type {ShowFeedback} from './player-feedback';

/** How far, in points, a finger moves before it swipes rather than taps
 * (Flutter's `kTouchSlop`). */
const SLOP = 18;
/** How long a finger rests before it holds, and how soon a second tap
 * makes a double tap, in milliseconds (Flutter's `kLongPressTimeout`,
 * `kDoubleTapTimeout`). */
const HOLD_AFTER = 500;
const DOUBLE_TAP_WITHIN = 300;
/** How soon another tap goes further after a double tap at a side. */
const STEPS_WITHIN = 600;

/** What the gestures read and change of the player. */
export interface TouchPlayer {
  /** Which video it is; changes when another takes its place. */
  video: () => string;
  /** Where it is and how long the video is, in seconds. */
  position: () => number;
  length: () => number;
  playing: () => boolean;
  volume: () => number;
  /** The picture's brightness, -50 to 50, where the screen's own cannot be
   * set. */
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
  /** How far a double tap at a side goes, in seconds, and going there. */
  step: () => number;
  seekBy: (seconds: number) => void;
  setVolume: (value: number) => void;
  setBrightness: (value: number) => void;
  /** Plays at [rate] for as long as the finger holds, without keeping it. */
  holdSpeed: (rate: number) => void;
  setFit: (fit: string) => void;
  fullScreen: () => void;
  leave: () => void;
  /** Says over the picture what a gesture did. */
  did: ShowFeedback;
}

/** The picture under a finger, as the Flutter app's player controls
 * (lib/ui/player_controls.dart `_surface`): a tap shows or hides the
 * controls, holding plays at 2x, a swipe sideways seeks, up or down changes
 * the volume on the right half and the screen's brightness on the left (or,
 * as Settings says outside fullscreen on a phone, goes full screen or
 * leaves the video), and a pinch fills the screen or shows the whole
 * picture. Unlike there, a double tap plays or pauses in the middle only:
 * at a side it goes back or on, and each tap right after goes further. */
export function TouchSurface(props: {player: TouchPlayer}) {
  const p = props.player;
  const box = {width: 0, height: 0};
  let holdTimer: ReturnType<typeof setTimeout> | undefined;
  let tapTimer: ReturnType<typeof setTimeout> | undefined;
  let axis: 'sideways' | 'upDown' | '' = '';
  let left = false;
  /** The third of the picture the finger came down on, and the one the tap
   * before did: -1 left, 0 middle, 1 right. */
  let side = 0;
  let tappedSide = 0;
  /** How far the double taps in a row went, until [stepsEnd]. */
  let stepped = 0;
  let stepsEnd: ReturnType<typeof setTimeout> | undefined;
  let from = 0;
  let to: number | undefined;
  let carry = 0;
  let lastDy = 0;
  let held: number | undefined;
  /** The hold ended under a finger still down: letting go is no tap. */
  let dropped = false;
  let spread = 0;
  let pinched = 0;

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
  const release = () => {
    if (held === undefined) return;
    p.holdSpeed(held);
    held = undefined;
  };
  // Another video, or this surface gone: the held speed is not theirs.
  let shown: string | undefined;
  effect(() => {
    const video = p.video();
    const changed = video !== shown;
    shown = video;
    if (!changed || held === undefined) return;
    untracked(release);
    dropped = true;
  });
  cleanup(() => {
    stopTimers();
    release();
    if (tapTimer) clearTimeout(tapTimer);
    clearTimeout(stepsEnd);
  });
  const stepSide = () => {
    clearTimeout(stepsEnd);
    stepsEnd = setTimeout(() => (stepped = 0), STEPS_WITHIN);
    tick();
    stepped += p.step();
    p.seekBy(side * p.step());
    if (side < 0) p.did('rewindFill', tr('Back {0} s', stepped));
    else p.did('fastForward', tr('Forward {0} s', stepped), true);
  };
  const tap = () => {
    if (side !== tappedSide) stepped = 0;
    if (stepped > 0) return stepSide();
    if (tapTimer && side === tappedSide) {
      clearTimeout(tapTimer);
      tapTimer = undefined;
      if (side !== 0 && p.length() > 0) return stepSide();
      tick();
      if (p.toggle()) p.did('pauseFill', tr('Pause'));
      else p.did('playFill', tr('Play'));
      return;
    }
    tappedSide = side;
    clearTimeout(tapTimer);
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
      const light = Phone.stepBrightness(whole);
      if (light != null) {
        Phone.showBrightness();
        return p.did(
          light < 50 ? 'sunDim' : 'sun',
          tr('Brightness {0}', `${Math.round(light)}%`),
        );
      }
      const value = Math.max(-50, Math.min(50, p.brightness() + whole));
      p.setBrightness(value);
      p.did(
        value < 0 ? 'sunDim' : 'sun',
        tr('Brightness {0}', value > 0 ? `+${value}` : `${value}`),
      );
    } else {
      const value = Math.max(0, p.volume() + whole);
      p.setVolume(value);
      const now = Math.round(p.volume());
      p.did(now === 0 ? 'speakerSlash' : 'speakerHigh', `${now}%`, now > 0);
    }
  };

  const responder = PanResponder.create({
    onStartShouldSetPanResponder: () => true,
    // A finger down at the screen's edge is left to the back swipe.
    onShouldBlockNativeResponder: e =>
      !(platform.os === 'ios' && e.pageX <= BACK_EDGE),
    onPanResponderGrant: e => {
      axis = '';
      dropped = false;
      to = undefined;
      carry = 0;
      lastDy = 0;
      left = e.locationX < box.width / 2;
      side = Math.sign(Math.round((e.locationX / box.width) * 3 - 1.5));
      if (left) Phone.readBrightness();
      pinched = spread = distance(e.touches);
      stopTimers();
      holdTimer = setTimeout(() => {
        holdTimer = undefined;
        if (axis || spread > 0 || !p.playing()) return;
        held = p.speed();
        const rate = Phone.heldRate(held);
        nudge();
        p.holdSpeed(rate);
        p.did('fastForward', tr('Playing at {0}x', `${rate}`), true);
      }, HOLD_AFTER);
    },
    onPanResponderMove: (e, g) => {
      if (e.touches.length >= 2) {
        stopTimers();
        if (spread === 0) spread = distance(e.touches);
        pinched = distance(e.touches);
        return;
      }
      if (spread > 0 || held !== undefined || dropped) return;
      if (!axis && Math.max(Math.abs(g.dx), Math.abs(g.dy)) > SLOP) {
        stopTimers();
        axis = Math.abs(g.dx) > Math.abs(g.dy) ? 'sideways' : 'upDown';
        from = p.position();
        lastDy = g.dy;
      }
      if (axis === 'sideways' && p.length() > 0) {
        to = Phone.seekTo(from, p.length(), g.dx, box.width);
        p.did(
          g.dx >= 0 ? 'fastForward' : 'rewindFill',
          `${clock(to)} / ${clock(p.length())}`,
          true,
        );
      } else if (axis === 'upDown') {
        stepUpDown(g.dy - lastDy);
        lastDy = g.dy;
      }
    },
    onPanResponderRelease: (_, g) => {
      stopTimers();
      if (dropped) return;
      if (held !== undefined) return release();
      if (spread > 0) {
        const fit = Phone.pinchFit(pinched / spread, p.fit());
        spread = 0;
        if (fit) {
          p.setFit(fit);
          if (fit === 'cover') p.did('cornersOut', tr('Crop'));
          else p.did('cornersIn', tr('Auto'));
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
    />
  );
}
