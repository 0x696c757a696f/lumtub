// The ui layer's scales. Colours and radii are theme tokens made from the
// skin (`themes/*.json`, `ext/lumtub-native/src/skin_theme.rs`) and are
// named through classes (`bg-card`, `rounded-(--radius)`), so a skin change
// (`setTheme`) recolours every view in place. Where each value comes from:
// DESIGN.md.

import {reduceMotion, signal, token} from 'nsh';
import {touchFirst} from '../app/form';
import {tv, TV} from '../app/tv';

/** Spacing steps, in points (the Flutter app's 4-point grid). */
export const space = {xs: 4, sm: 8, md: 12, lg: 16, xl: 24, xxl: 32} as const;

/** Text sizes, in points (the Flutter app's `TextTheme` on desktop):
 * `small` for badges and key hints, `menu` for the menu bar's items (as
 * Windows draws its menus), `large` for a stat's figure, `titleLarge` for a
 * page's bar, `heading` for a page's title (`headlineSmall`; a TV's is
 * `titleLarge`), `logo` for the top bar's name. */
export const type = {
  small: 11,
  caption: 12,
  menu: 13,
  body: 14,
  title: 16,
  large: 18,
  titleLarge: 20,
  get heading(): number {
    return tv() ? 20 : 24;
  },
  logo: 22,
} as const;

/** Display sizes for big numbers and scores (a level, a price, a count),
 * in points. */
export const display = {sm: 24, md: 28, lg: 32, xl: 48} as const;

/** 紧凑模式 (`compact`): tighter controls and rows, so more fits. */
export const compact = signal(false);

/** Control heights, in points; smaller in compact mode: a button is
 * Material's 40 (32 compact), a chip or a drop-down 32 (28), a field 48. */
export const control = {
  /** A text field: Material's, 12 points over and under a 24-point line
   * (8 compact). */
  get field(): number {
    return compact() ? 40 : 48;
  },
  get sm(): number {
    return compact() ? 28 : 32;
  },
  /** A chip: Material's, 2 points lower where it is compact. */
  get chip(): number {
    return compact() ? 32 : 34;
  },
  get md(): number {
    return compact() ? 32 : 40;
  },
};

/** The weight of words in `font-display`: [usual], but a pixel face's own
 * one, as its pixels run together when it is made bolder. */
export function displayWeight<Weight extends string>(
  usual: Weight,
): Weight | '400' {
  return token('skin-pixel') === 1 ? '400' : usual;
}

/** A chip with `VisualDensity.compact`, in points. */
export const DENSE_CHIP = 32;

/** The room before a chip's icon and between the icon and the words, in
 * points. */
export const chipIcon = {start: 14, gap: 11} as const;

/** A list row's least height (a settings row's), in points: Material's
 * `ListTile`, 56 with a line, 72 with a second one (48 and 64 dense). */
export function rowHeight(twoLines = false): number {
  return (twoLines ? 72 : 56) - (compact() ? 8 : 0);
}

/** The smallest press target, in points; a smaller control widens its
 * target and keeps its drawn size. A finger's is 48, as Material's
 * `kMinInteractiveDimension` the Flutter app has on phones. */
export const pressTarget = touchFirst ? 48 : 40;

/** A skin whose corners are under this is square, and its controls stay so
 * on a TV too. */
const SQUARE_UNDER = 4;

/** The corner of a control as tall as a remote's stop, of which the skin's
 * small corner would make a box: round at its ends, unless the skin is
 * square. */
export function tvCorner(): number {
  const skins = parseFloat(String(token('radius')));
  return skins >= SQUARE_UNDER ? TV.focusMin / 2 : skins;
}

/** Whether controls are pressed with a finger: a phone or a tablet, not a
 * TV's remote. */
export function fingers(): boolean {
  return touchFirst && !tv();
}

/** The margin over and under a control drawn [height] points tall that
 * makes its place as tall as a finger needs (Flutter's
 * `MaterialTapTargetSize.padded`). */
export function fingerMargin(height: number): number {
  return fingers() ? Math.max(0, (pressTarget - height) / 2) : 0;
}

/** The least size of a pressable block under a finger, as classes. */
export function fingerSize(): string {
  return fingers() ? 'min-w-12 min-h-12' : '';
}

/** The washes of content that can be pressed (rows, tiles, cards): the
 * theme's `hoverColor`, `focusColor` and `splashColor` of lib/ui/theme.dart,
 * which come with the skin and its `controls.press`. */
export const STATE_LAYER =
  'hover:bg-ink-hover focus-visible:bg-ink-focus active:bg-ink-pressed';

/** The overlay of a Material button, segment, tab or menu item: the text
 * colour at 8% on hover and focus; a press draws the highlight and the flat
 * splash, 18% each, one over the other. */
export const BUTTON_LAYER =
  'hover:bg-foreground/8 focus-visible:bg-foreground/8 active:bg-foreground/33';

/** Durations, in milliseconds (the Flutter app's `Motion` tokens). */
export const motion = {fast: 120, normal: 200, slow: 320} as const;

/** The app's own 减少动画 (`Motion.update`): true reduces, false keeps
 * animations, null follows the system. */
export const motionChoice = signal<boolean | null>(null);

/** Whether animations are reduced, by the app or the system. */
export function motionReduced(): boolean {
  return motionChoice() ?? reduceMotion();
}

/** Off only while 减少动画 is chosen in Lumtub itself: the glide is how
 * scrolling feels, not an ornament, so Low resource mode and the system's
 * reduced motion keep it. */
export const wheelGlide = signal(true);

/** Whether a mouse wheel's notches glide on a list (`smoothWheel`;
 * lib/ui/smooth_wheel.dart). */
export function smoothWheel(): boolean {
  return wheelGlide();
}

/** [classes] (transitions), none while animations are reduced. */
export function moving(classes: string): string {
  return motionReduced() ? '' : classes;
}

/** The transition of a press: the wash comes in at once and fades out
 * after it is let go (lib/ui/flat_press.dart). */
export function pressMotion(): string {
  return moving(
    'transition-colors duration-250 hover:duration-50 active:duration-50',
  );
}

/** A duration of [motion], 0 while animations are reduced. */
export function duration(name: keyof typeof motion): number {
  return motionReduced() ? 0 : motion[name];
}

/** The `hitSlop` that grows a control of [size] points to [pressTarget]. */
export function slopFor(size: number): number {
  return Math.max(0, Math.ceil((pressTarget - size) / 2));
}
