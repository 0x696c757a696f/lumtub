// Liquid Glass under a glass skin's small floating parts: the menus and a
// phone's bottom bar. Never under a page or a pane, which would cost frames
// while they scroll.
import {colorScheme, platform, token, type ViewStyle} from 'nsh';
import {pageAt} from '../app/glass';
import {tint} from './colors';
import {plainSkin, skinGlass, solidBackdrop} from './Surface';

/** How much of the page's colour the glass takes at the most, for words to
 * read well on it. */
const TINT = 0.6;

/** The systems that draw it: Apple's from version 26, and Android from 13
 * (API 33), where NSH does. */
const version = parseInt(platform.version, 10);
const drawn =
  platform.os === 'ios' || platform.os === 'macos'
    ? version >= 26
    : platform.os === 'android' && version >= 33;

/** The skin is one of glass and the system draws it; not in Low resource
 * mode nor with Reduce Transparency. */
export function liquidGlass(): boolean {
  return drawn && token('skin-glass') === 1 && !plainSkin() && !solidBackdrop();
}

/** The glass in the skin's colour, for a [popup] or for a part of the
 * window. Apple's brings its own rim and shadow, but macOS drops the tint
 * and the rim in a popup's window, which has no keyboard: there the colour
 * is painted over the glass. That and Android's glass, which NSH draws,
 * have an edge of their own: a hairline and one soft shadow, and in the
 * dark a light line inside it (one outside smears in the glass). */
export function liquidStyle(popup = false): ViewStyle {
  const color = pageAt(TINT * skinGlass());
  const painted = popup && platform.os === 'macos';
  const edged = painted || platform.os === 'android';
  const dark = colorScheme() === 'dark';
  const shadows = edged
    ? [
        `0 0 0 0.5px ${tint('shadow', dark ? 0.48 : 0.16)}`,
        `0 6px 20px ${tint('shadow', dark ? 0.42 : 0.1)}`,
        ...(dark ? [`inset 0 0 0 0.5px ${tint('foreground', 0.14)}`] : []),
      ]
    : popup
      ? [`0 6px 27px ${tint('shadow', dark ? 0.18 : 0.12)}`]
      : [];
  return {
    glassEffect: 'regular',
    glassTintColor: painted ? undefined : color,
    backgroundColor: painted ? color : 'transparent',
    borderWidth: 0,
    boxShadow: shadows.join(', ') || 'none',
  };
}
