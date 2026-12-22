import {
  createMotion,
  effect,
  type JSX,
  cleanup,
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

/** A dialog over the page (`showAppDialog`'s AlertDialog): a title in
 * Material's 24-point headline, the content and the actions at its end.
 * Escape and a press beside it close it through [onClose]. */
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
        scale: at(1, from),
        translateX: at(0, shift.x),
        translateY: at(0, shift.y),
      },
    });
  };
  let closing: ReturnType<typeof setTimeout> | undefined;
  effect(() => {
    const open = props.open;
    untracked(() => {
      clearTimeout(closing);
      if (open) {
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
  cleanup(() => clearTimeout(closing));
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
      onOpenChange={e => {
        if (!e.open) props.onClose();
      }}
      backdropClass="bg-scrim/40"
      class="bg-popover border border-border rounded-(--radius-lg)"
      style={{
        marginHorizontal: 'auto',
        marginTop: '10%',
        width: props.width ?? 420,
        maxWidth: '92%',
        maxHeight: '80%',
        padding: space.xl,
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
