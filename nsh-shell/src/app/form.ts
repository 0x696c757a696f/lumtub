// The device's form, as the Flutter app's layout rules read it
// (lib/ui/common.dart `touchFirst`, `isPhone`, `watchesLikePhone`).

import {fontScale, platform, windowSize} from 'nsh';
import {tv} from './tv';

/** Phones and tablets: no window bars, keyboard shortcuts to mention or
 * hover; a finger's gestures on the video. */
export const touchFirst = platform.os === 'android' || platform.os === 'ios';

/** An input's `autoCorrect`: Windows corrects what is typed since NSH 0.11,
 * which the Flutter app's fields never did there (a search, a name, an
 * address). Elsewhere the system's own way stays. */
export const corrects = platform.os === 'windows' ? false : undefined;

/** Windows, Linux and macOS: a window with a frame, a title bar and a tray
 * (Flutter's `WindowFrame.supported`). */
export const windowFrame = !touchFirst;

/** At least this wide, the settings groups and the chosen group's rows sit
 * side by side (`SettingsPage.wideWidth`). */
export const SETTINGS_WIDE = 720;

/** The short side under which a touch screen is a phone's, in points. */
export const PHONE_BELOW = 600;

/** A phone held either way: a touch screen whose short side is under a
 * tablet's; never a TV, whose page is as small (`Device.phone`). */
export function isPhone(): boolean {
  const size = windowSize();
  return touchFirst && !tv() && Math.min(size.width, size.height) < PHONE_BELOW;
}

/** A watch page laid out as a phone's: the player across the top, the
 * details under it, panels from the bottom; on a phone, and on a tablet
 * held upright. */
export function watchesLikePhone(): boolean {
  const size = windowSize();
  return isPhone() || (touchFirst && !tv() && size.height > size.width);
}

/** How much larger than usual the text is, 1 to 2 (`textGrowth`). */
export function textGrowth(): number {
  return Math.min(2, Math.max(1, fontScale()));
}

/** [width] in points, more for larger text, at most [most] times. */
export function grown(width: number, most = 1.35): number {
  return width * Math.min(textGrowth(), most);
}

/** A wrapping row item's least width: [points], or the whole row in a
 * window under a tablet's, where the items stack (Flutter's `Wrap` children
 * sized by `LayoutBuilder`). */
export function atLeast(points: number): number | '100%' {
  return windowSize().width < PHONE_BELOW ? '100%' : points;
}

/** A screen whose short side is a tablet's or more (`Device.tablet`). */
export function isTablet(): boolean {
  const size = windowSize();
  return Math.min(size.width, size.height) >= PHONE_BELOW;
}
