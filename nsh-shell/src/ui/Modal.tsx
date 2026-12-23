import {
  createMotion,
  effect,
  type JSX,
  cleanup,
  keymap,
  Scroll,
  signal,
  Text,
  untracked,
  View,
  windowSize,
} from 'nsh';
import {Dialog} from 'nsh/base';
import {display, motionReduced, space} from './tokens';
import {
  DIALOG_FROM,
  DIALOG_FROM_PRESS,
  EASE,
  EASE_IN,
  TIMES,
} from '../app/motion';
import {touchFirst} from '../app/form';
import {recentPress} from '../app/tap-origin';
import {TvLayer} from '../app/tv';

/** The open dialogs' ways out, the last opened last. */
const leavers: ((done: () => void) => void)[] = [];

/** Closes the dialog on top with its way out, then runs [done], which may
 * take the dialog away: for a button that removes its own dialog. */
export function dismiss(done: () => void) {
  const leave = leavers[leavers.length - 1];
  if (leave) leave(done);
  else done();
}

/** Gives Escape to what is [open] over the page, the last opened first:
 * else the app's own Escape, which leaves the page, would take it. */
export function escapeCloses(open: () => boolean, close: () => void) {
  effect(() => {
    if (open()) cleanup(keymap.bind({escape: close}));
  });
}

/** A dialog over the page (`showAppDialog`'s AlertDialog): a title in
 * Material's 24-point headline, the content and the actions at its end.
 * Escape, a press beside it and buttons using [dismiss] draw it back before
 * [onClose] or their own work runs. */
export function Modal(props: {
  open: boolean;
  title: string;
  onClose: () => void;
  width?: number;
  children?: JSX.Element;
  actions?: JSX.Element;
}) {
  // It grows out of the place just pressed, or a little in place, and draws
  // back there as it goes (`DialogGrowth`).
  const grow = createMotion();
  const shown = signal(false);
  let from = DIALOG_FROM;
  let press: {x: number; y: number} | undefined;
  /** How far the dialog's middle is moved at [from], so that it grows about
   * the press: none until its own place is known. */
  let shift = {x: 0, y: 0};
  const move = (opening: boolean) => {
    const at = (rest: number, away: number) =>
      opening ? [away, rest] : [rest, away];
    void grow.play({
      duration: opening
        ? touchFirst
          ? TIMES.dialogTouch
          : TIMES.dialog
        : TIMES.dialogClose,
      easing: opening ? EASE : EASE_IN,
      keyframes: {
        // Coming in the platform's fade does this; going it is over before
        // the dialog is taken away.
        opacity: opening ? [1, 1] : [1, 0],
        scale: at(1, from),
        translateX: at(0, shift.x),
        translateY: at(0, shift.y),
      },
    });
  };
  let closing: ReturnType<typeof setTimeout> | undefined;
  let leaving = false;
  const leave = (done: () => void) => {
    if (leaving) return;
    if (motionReduced() || !shown()) return done();
    leaving = true;
    move(false);
    closing = setTimeout(() => {
      leaving = false;
      shown.set(false);
      done();
      // Still wanted (its caller kept it): back again.
      if (!gone && props.open) {
        grow.reset();
        shown.set(true);
      }
    }, TIMES.dialogClose);
  };
  escapeCloses(
    () => props.open,
    () => leave(props.onClose),
  );
  let gone = false;
  /** In [leavers] while open: the one opened last is on top. */
  const listed = (open: boolean) => {
    const at = leavers.indexOf(leave);
    if (at >= 0) leavers.splice(at, 1);
    if (open) leavers.push(leave);
  };
  effect(() => {
    const open = props.open;
    untracked(() => {
      clearTimeout(closing);
      leaving = false;
      listed(!!open);
      if (open) {
        grow.reset();
        press = recentPress();
        from = press ? DIALOG_FROM_PRESS : DIALOG_FROM;
        shift = {x: 0, y: 0};
        shown.set(true);
        if (!motionReduced()) move(true);
      } else if (shown()) {
        if (motionReduced()) return shown.set(false);
        move(false);
        closing = setTimeout(() => shown.set(false), TIMES.dialogClose);
      }
    });
  });
  cleanup(() => {
    gone = true;
    clearTimeout(closing);
    listed(false);
  });
  /** The content's height is known: grow about the press from here on. The
   * dialog's middle is the window's, a tenth of its width down. */
  const placed = (e: {bounds: {size: {height: number}}}) => {
    if (!press || shift.x || shift.y || motionReduced()) return;
    const window = windowSize();
    const clamp = (v: number, max: number) => Math.min(Math.max(v, 0), max);
    const middle = window.width / 10 + space.xl + e.bounds.size.height / 2;
    shift = {
      x: (1 - from) * (clamp(press.x, window.width) - window.width / 2),
      y: (1 - from) * (clamp(press.y, window.height) - middle),
    };
    move(true);
  };
  return (
    <Dialog
      open={shown()}
      animation="fade"
      accessibilityLabel={props.title}
      closeOnEscape={false}
      closeOnBackdropPress={false}
      onCancel={() => leave(props.onClose)}
      backdropClass="bg-scrim/40"
      class="bg-popover border border-border rounded-(--radius-lg)"
      style={{
        marginHorizontal: 'auto',
        marginTop: '10%',
        width: props.width ?? 420,
        maxWidth: '92%',
        maxHeight: '80%',
        padding: space.xl,
        opacity: grow.opacity,
        transform: grow.transform,
      }}
    >
      <View style={{gap: space.md, flexShrink: 1}} onLayout={placed}>
        <Text
          role="header"
          class="text-popover-foreground"
          style={{fontSize: display.sm}}
        >
          {props.title}
        </Text>
        <TvLayer.Provider value="none">
          <Scroll style={{flexShrink: 1}}>{props.children}</Scroll>
          <View
            style={{
              flexDirection: 'row',
              justifyContent: 'flex-end',
              gap: space.sm,
            }}
          >
            {props.actions}
          </View>
        </TvLayer.Provider>
      </View>
    </Dialog>
  );
}
