// The Material 3 colour scheme of the Legacy look and of a chosen accent,
// made by nsh-m3 (`M3.theme`) from a seed colour and one of the Flutter
// app's palette styles (lib/appearance_settings.dart `schemeVariantNames`).
import {M3, type SchemeVariant} from 'nsh-m3';

/** The scheme: the `m3-*` roles of each appearance, as `#rrggbb`. */
export interface M3Scheme {
  light: Record<string, string>;
  dark: Record<string, string>;
}

/** nsh-m3's styles for the Flutter app's: it has five (tonal spot,
 * neutral, vibrant, expressive, fidelity). Content is Fidelity's palette
 * with another tertiary, rainbow and fruit salad are Expressive's hues
 * turned further; monochrome is Neutral with the colour taken out
 * (`desaturated`). */
const STYLES: Record<string, SchemeVariant> = {
  tonalSpot: 'tonalSpot',
  fidelity: 'fidelity',
  content: 'fidelity',
  vibrant: 'vibrant',
  expressive: 'expressive',
  neutral: 'neutral',
  monochrome: 'neutral',
  rainbow: 'expressive',
  fruitSalad: 'expressive',
};

const hex = (n: number) => `#${n.toString(16).padStart(6, '0')}`;

/** [color] (`#rrggbb`) as the grey of the same lightness. */
function grey(color: string): string {
  const rgb = parseInt(color.slice(1, 7), 16);
  const lin = (shift: number) => {
    const c = ((rgb >> shift) & 0xff) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  const y = 0.2126 * lin(16) + 0.7152 * lin(8) + 0.0722 * lin(0);
  const s = y <= 0.0031308 ? y * 12.92 : 1.055 * y ** (1 / 2.4) - 0.055;
  const v = Math.round(Math.min(1, Math.max(0, s)) * 255);
  return hex((v << 16) | (v << 8) | v);
}

/** One appearance's roles in [style], [black] for pure black dark pages. */
function side(
  roles: Record<string, string>,
  style: string,
  black: boolean,
  dark: boolean,
): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [role, color] of Object.entries(roles)) {
    out[role] =
      style === 'monochrome' && !role.includes('error')
        ? grey(color)
        : color.slice(0, 7);
  }
  if (black && dark) {
    for (const role of ['m3-surface', 'm3-background', 'm3-surface-dim'])
      out[role] = '#000000';
  }
  return out;
}

/** The scheme of [seed] (0xRRGGBB) in palette style [style]. */
export function m3Scheme(seed: number, style: string, black = false): M3Scheme {
  const {cssVars} = M3.theme({seed: hex(seed), scheme: STYLES[style]});
  return {
    light: side(cssVars.light, style, black, false),
    dark: side(cssVars.dark, style, black, true),
  };
}

/** The accent of [seed] in [style] on a light or [dark] page, 0xRRGGBB. */
export function m3Primary(seed: number, style: string, dark: boolean): number {
  const scheme = m3Scheme(seed, style);
  const primary =
    (dark ? scheme.dark : scheme.light)['m3-primary'] ?? '#000000';
  return parseInt(primary.slice(1), 16);
}
