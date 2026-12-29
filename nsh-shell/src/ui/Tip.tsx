// The bubble that names what the pointer rests on (Flutter's `Tooltip`,
// `tooltipTheme` in lib/ui/theme.dart).
import {cleanup, inputModality, type JSX, signal, Text} from 'nsh';
import {Tooltip} from 'nsh/base';
import {tv} from '../app/tv';
import {tint} from './colors';
import {fingers, moving, space, type} from './tokens';

/** The widest a long text gets before it wraps, in points. */
const WIDEST = 480;

/** A view's `onMouseEnter` where it has nothing else to do there: a
 * plain view lets the pointer through, and so never shows its tooltip. */
export const rests = (): void => undefined;

/** [text] as an element's `tooltip`. Fingers and a TV's remote have no
 * pointer to rest, so nothing is made for them, nor for an empty text. */
export function tip(text: string | undefined): JSX.Element | undefined {
  if (!text || fingers() || tv()) return undefined;
  return <Bubble text={text} />;
}

/** How long the pointer rests before a bubble shows, and how soon after one
 * went the next shows at once, in milliseconds (`nsh/base`'s `Tooltip`). */
const REST = 500;
const GRACE = 300;
let wentAt = 0;

/** The bubble of a control, made when it is first asked for: a page has a
 * hundred controls, and the pointer rests on one. The control calls
 * [enter], [leave] and [focus], and has [bubble] as its `tooltip`. */
export function lazyTip(text: () => string | undefined) {
  const made = signal(false);
  const open = signal(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const show = () => {
    made.set(true);
    open.set(true);
  };
  const leave = () => {
    clearTimeout(timer);
    if (!open()) return;
    open.set(false);
    wentAt = Date.now();
  };
  cleanup(leave);
  return {
    enter: () => {
      if (!text() || fingers() || tv()) return;
      clearTimeout(timer);
      timer = setTimeout(show, Date.now() - wentAt < GRACE ? 0 : REST);
    },
    leave,
    /** The keyboard came to it: it shows at once. */
    focus: () => {
      if (text() && inputModality() === 'keyboard' && !fingers() && !tv())
        show();
    },
    bubble: () => {
      const words = made() ? text() : undefined;
      return words ? <Bubble text={words} open={open()} /> : undefined;
    },
  };
}

function Bubble(props: {text: string; open?: boolean}) {
  return (
    <Tooltip
      open={props.open}
      placement="bottom"
      class={`bg-popover border border-border rounded-(--radius) duration-150 ${moving('transition-opacity')}`}
      startingClass="opacity-0"
      endingClass="opacity-0"
      style={{
        maxWidth: WIDEST,
        paddingHorizontal: space.sm,
        paddingVertical: space.xs,
        boxShadow: `0 2px 8px ${tint('shadow', 0.16)}`,
      }}
    >
      <Text
        class="text-popover-foreground"
        style={{fontSize: type.caption, lineHeight: 16}}
      >
        {props.text}
      </Text>
    </Tooltip>
  );
}
