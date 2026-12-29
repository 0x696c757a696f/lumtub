// Colours a style computes (a wash at a strength, a shadow) from the
// theme's roles, so no page writes a colour literal: the fixed ones (over
// the video, on the learning pack's glass) are roles of every skin's theme
// too (`ext/lumtub-native/src/skin_theme.rs` `FIXED_ROLES`).

import {token, type Tokens} from 'nsh';

/** A theme role that is a colour. */
export type ColorRole = {
  [K in keyof Tokens]: Tokens[K] extends string
    ? K extends `font-${string}`
      ? never
      : K
    : never;
}[keyof Tokens];

/** The colour of [role] at [alpha] (0 to 1) of its own opacity, as
 * `#rrggbbaa`; it follows the theme and the appearance where it is read. */
export function tint(role: ColorRole, alpha = 1): string {
  const value = String(token(role));
  if (alpha >= 1) return value;
  const own = value.length === 9 ? parseInt(value.slice(7), 16) / 255 : 1;
  const a = Math.round(own * Math.max(0, alpha) * 255);
  return `${value.slice(0, 7)}${a.toString(16).padStart(2, '0')}`;
}
