import {split} from 'nsh';
import {type PressTargetProps, RippleButton} from './Ripple';
import {fingerSize, moving, STATE_LAYER} from './tokens';
import {tv, tvStop} from '../app/tv';

/** How a block of content that can be pressed looks; each has the
 * keyboard's focus ring. `row` a row of a list or menu-like panel (a wash
 * on hover, the selected colour when chosen), `band` a row from edge to
 * edge (a settings section), `tile` a larger rounded block (the logo, a
 * statistic), `card` and `thumbnail` a card whose picture answers the
 * hover itself (`group-hover:`), `pill` a rounded chip on a muted fill,
 * `round` a circle (an avatar) drawn at its own size (the caller gives the
 * `hitSlop`), `edge` a handle on the edge of a picture (rounded on the side away from the edge), `tab` a tab of a row of tabs (a wash on
 * hover; the tab draws its own underline), `bar` an item of the window's menu bar,
 * `video` a control over a playing video, `blurred` content kept blurred
 * until hovered, focused or pressed (a hidden translation), `inline` a
 * small faint pill under the text it opens more of, drawn at its own size
 * (the caller gives the `hitSlop`), `plain` no fill of its own. */
export type PressableLook =
  | 'row'
  | 'band'
  | 'tile'
  | 'card'
  | 'thumbnail'
  | 'pill'
  | 'tonal'
  | 'round'
  | 'bar'
  | 'tab'
  | 'edge'
  | 'video'
  | 'blurred'
  | 'inline'
  | 'plain';

const RING = 'focus-visible:ring-2 focus-visible:ring-ring';
const TV_FOCUS = 'focus:bg-foreground/20';

const LOOK: Record<PressableLook, string> = {
  row: `rounded-(--radius) ${STATE_LAYER} selected:bg-selected`,
  band: `${STATE_LAYER} selected:bg-accent`,
  tile: `rounded-(--radius-lg) ${STATE_LAYER}`,
  card: 'group rounded-(--radius-lg)',
  thumbnail: 'group rounded-(--radius-thumbnail)',
  pill: `bg-muted ${STATE_LAYER} rounded-full`,
  tonal: `bg-raised ${STATE_LAYER} rounded-(--radius)`,
  round: 'rounded-full',
  tab: STATE_LAYER,
  edge: 'rounded-l-(--radius-lg) hover:bg-on-video/15',
  bar: 'rounded-(--radius) hover:bg-menubar-highlight',
  video: 'rounded-(--radius) hover:bg-on-video/15',
  blurred: 'rounded-(--radius) blur-xs hover:blur-none focus-visible:blur-none',
  inline:
    'rounded-(--radius-lg) bg-foreground/5 hover:bg-foreground/8 active:bg-foreground/18',
  plain: 'rounded-(--radius)',
};

/** The looks drawn at their own size: room round them would part them from
 * what they stand beside. */
const OWN_SIZE: Array<PressableLook | undefined> = ['inline', 'round'];

/** A block of content that can be pressed: the platform's button (focus,
 * keys, screen readers) in one of the app's looks. The caller's `style`
 * places it and lays out its children; its colours, radius and states
 * come from [look]. */
export function Pressable(
  props: Omit<PressTargetProps, 'class' | 'classList'> & {
    look?: PressableLook;
    /** Gives the caller whether a TV's remote is on it. */
    remote?: (on: () => boolean) => void;
    /** Gives the caller its focus on a TV. */
    focus?: (focus: () => void) => void;
  },
) {
  const [own, rest] = split(props, ['look', 'remote', 'focus']);
  // On a TV a stop of the remote, with the rows' focus wash (docs/TV.md,
  // focus: 20 % of the text colour).
  const stop = tv() ? tvStop({off: () => props.disabled}) : null;
  if (stop) own.remote?.(stop.focused);
  if (stop) own.focus?.(stop.focus);
  return (
    <RippleButton
      {...rest}
      {...stop?.props}
      class={`${LOOK[own.look ?? 'row']} ${RING} ${stop ? TV_FOCUS : ''} ${OWN_SIZE.includes(own.look) ? '' : fingerSize()} ${moving('transition-colors')}`}
    />
  );
}
