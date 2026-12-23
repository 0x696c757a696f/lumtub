// A card raised over the page: at its end edge, as high as its content, or
// in the middle of a TV (lib/ui/learning/line_explanation.dart
// `showExplanationPanel`, `_PanelSurface`).
import {
  cleanup,
  createMotion,
  effect,
  type JSX,
  untracked,
  View,
  windowSize,
} from 'nsh';
import {Dialog} from 'nsh/base';
import {EASE_IN_CUBIC, EASE_OUT_CUBIC} from '../app/motion';
import {rtl} from '../app/l10n';
import {tv, TV, TvLayer} from '../app/tv';
import {escapeCloses} from './Modal';
import {motionReduced, space} from './tokens';

/** How long it slides, in milliseconds, and how far in, of the window. */
const SLIDE = {time: 240, from: 0.06};
/** The widest it gets at the window's edge, and on a TV; what a TV's takes
 * of its height. */
const WIDEST = {beside: 620, tv: 820};
const TV_HEIGHT = 0.88;

/** The surface of the card, also where it stands beside a video without a
 * dialog. */
export const CARD_CLASS =
  'bg-popover border border-border rounded-(--radius-lg)';

/** [children] in the card, over the page while mounted: a press beside it
 * and Escape draw it back, then [onClose] runs. [children] get the way out
 * for a close button of their own. */
export function SideCard(props: {
  label: string;
  onClose: () => void;
  children: (close: () => void) => JSX.Element;
}) {
  const slide = createMotion();
  const move = (opening: boolean) =>
    void slide.play({
      duration: SLIDE.time,
      easing: opening ? EASE_OUT_CUBIC : EASE_IN_CUBIC,
      keyframes: {
        opacity: opening ? [0, 1] : [1, 0],
        translateX: (away => (opening ? [away, 0] : [0, away]))(
          tv() ? 0 : windowSize().width * (rtl() ? -SLIDE.from : SLIDE.from),
        ),
      },
    });
  let closing: ReturnType<typeof setTimeout> | undefined;
  const close = () => {
    if (closing) return;
    if (motionReduced()) return props.onClose();
    move(false);
    closing = setTimeout(props.onClose, SLIDE.time);
  };
  cleanup(() => clearTimeout(closing));
  effect(() => {
    untracked(() => {
      if (!motionReduced()) move(true);
    });
  });
  escapeCloses(() => true, close);
  const around = () => (tv() ? TV.safeY : space.md);
  return (
    <Dialog
      open
      animation="none"
      accessibilityLabel={props.label}
      closeOnEscape={false}
      onCancel={close}
      backdropClass={tv() ? 'bg-scrim/50' : 'bg-scrim/18'}
      class={CARD_CLASS}
      style={{
        marginVertical: 'auto',
        marginStart: 'auto',
        marginEnd: tv() ? 'auto' : around(),
        width: Math.min(
          tv() ? WIDEST.tv : WIDEST.beside,
          windowSize().width - 2 * around(),
        ),
        maxHeight: tv()
          ? windowSize().height * TV_HEIGHT
          : windowSize().height - 2 * around(),
        opacity: slide.opacity,
        transform: slide.transform,
      }}
    >
      <TvLayer.Provider value="none">
        <View style={{flexShrink: 1}}>{props.children(close)}</View>
      </TvLayer.Provider>
    </Dialog>
  );
}
