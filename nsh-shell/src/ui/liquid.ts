// Liquid Glass under a glass skin's small floating parts: the menus and a
// phone's bottom bar. Never under a page or a pane, which would cost frames
// while they scroll.
import {platform, token, type ViewStyle} from 'nsh';
import {pageAt} from '../app/glass';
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

/** The glass in the skin's colour; it brings its own rim and shadow. */
export function liquidStyle(): ViewStyle {
  return {
    glassEffect: 'regular',
    glassTintColor: pageAt(TINT * skinGlass()),
    backgroundColor: 'transparent',
    borderWidth: 0,
    boxShadow: 'none',
  };
}
