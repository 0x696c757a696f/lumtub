// The skin and the text font, kept across runs, applied as the theme with
// the font stacks for the language shown (Skins.theme, from the Rust side).
import {
  cleanup,
  colorScheme,
  effect,
  lifecycle,
  platform,
  setColorScheme,
  setTheme,
  signal,
  Storage,
  untracked,
} from 'nsh';
import {
  Accent,
  Appearance,
  FontPacks,
  Skins,
  Sun,
  type SunToday,
  SystemSettings,
  SubtitleStyle,
  WarmLight,
} from 'lumtub-native';
import {glassOn, glassState} from './glass';
import {language, tr} from './l10n';
import {forgetSkinDrawings, m3Look, skinRevision} from '../ui';
import {m3Scheme} from './m3';
import {pureBlack, useLookSwitch} from './looks';
import {keep} from './keep';

/** The skin the app starts in; its theme is also the build's (`nsh.json`). */
export const START_SKIN = 'mint';
const SKIN_KEY = 'skin';
const FONT_KEY = 'font';
const WARM_KEY = 'warmLight';
const DARK_KEY = 'themeMode';
const ACCENT_KEY = 'accent';
/** How often a schedule is looked at again, in milliseconds. */
const WARM_CHECK_EVERY = 60_000;
/** How often the user's skins folder is looked at for saved changes. */
const SKIN_CHECK_EVERY = 2_000;

/** The Legacy look's id: no skin (`AppearanceSettings.skin` of ''), the
 * Material 3 look Lumtub had before skins. */
export const LEGACY_SKIN = '';

export const skin = signal(START_SKIN);
/** The font chosen in Settings, as the Flutter app stores it. */
export const font = signal('auto');

/** Eye comfort (`EyeCare`): off, always on, or on the hours set. */
export const EYE_CARE = ['off', 'always', 'sun', 'hours'] as const;
export type EyeCare = (typeof EYE_CARE)[number];
/** The warm light as the Flutter app keeps it: when, how warm (0.1 to 1)
 * and, for set hours, from which hour until which. */
export interface WarmChoice {
  eyeCare: EyeCare;
  warmth: number;
  eyeCareStart: number;
  eyeCareEnd: number;
}
export const warmChoice = signal(readWarm(''));
/** The ids of the user's own skins (`SkinLibrary.user`). */
export const ownSkins = signal<string[]>([]);
/** The Skins page is open: the user's skins are watched while it is, and
 * while one of them is in use. */
export const skinsPageOpen = signal(false);

/** Reads the user's skins again when their folder changed, drawing the
 * skin in use anew. */
export function reloadSkins(): void {
  if (!Skins.reload()) return;
  ownSkins.set(Skins.own());
  forgetSkinDrawings();
}

/** How warm the window is now, 0 when the light is off. */
export const warmNow = signal(0);

/** Theme mode (`themeMode` and `darkSchedule`): the system's, light, dark,
 * dark from sunset to sunrise, or dark on the hours set. */
export const THEME_MODES = ['system', 'light', 'dark', 'sun', 'hours'] as const;
export type ThemeMode = (typeof THEME_MODES)[number];
export interface DarkChoice {
  mode: ThemeMode;
  /** With `hours`: dark from this hour until [darkEnd]. */
  darkStart: number;
  darkEnd: number;
}
export const darkChoice = signal(readDark(''));

function readDark(raw: string): DarkChoice {
  return JSON.parse(Appearance.dark(raw)) as DarkChoice;
}

function readWarm(raw: string): WarmChoice {
  return JSON.parse(Appearance.warm(raw)) as WarmChoice;
}

function readAccent(raw: string): AccentChoice {
  return JSON.parse(Appearance.accent(raw)) as AccentChoice;
}

/** Today's sunrise and sunset here (`SunTimes.here`). */
export function sunToday(): SunToday {
  const now = new Date();
  return Sun.today(now.getTime(), -now.getTimezoneOffset());
}

/** Today's sunrise and sunset, as the settings show them (`_sunLabel`). */
export function sunLabel(): string {
  const sun = sunToday();
  const clock = (minutes: number) =>
    `${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, '0')}`;
  if (sun.sunrise == null || sun.sunset == null)
    return sun.polarNight
      ? tr('The sun does not rise today')
      : tr('The sun does not set today');
  return tr(
    'sunrise {0}, sunset {1} today',
    clock(sun.sunrise),
    clock(sun.sunset),
  );
}

/** Light or dark for the time now, or the system's (`themeModeAt`). */
function applyDark(): void {
  const choice = darkChoice();
  const scheme = Appearance.colorScheme(
    choice.mode,
    forcedDark(),
    choice.darkStart,
    choice.darkEnd,
    new Date().getHours(),
    choice.mode === 'sun' && sunToday().night,
    skin(),
  );
  setColorScheme(scheme as Parameters<typeof setColorScheme>[0]);
}

/** The page shown is dark whatever the theme mode says (the watch page's
 * `darkWatchPage`). */
export const forcedDark = signal(false);

/** Uses the theme mode [change] from now on. */
export function useDark(change: Partial<DarkChoice>): void {
  darkChoice.set({...darkChoice(), ...change});
  applyDark();
  void keep(DARK_KEY, JSON.stringify(darkChoice()));
}

/** Hands the warm light to the Rust side for the time now. */
function applyWarm(): void {
  const choice = warmChoice();
  const now = new Date();
  // The sun's place needs the local offset first.
  if (choice.eyeCare === 'sun') sunToday();
  warmNow.set(
    WarmLight.apply(
      choice.eyeCare,
      choice.warmth,
      choice.eyeCareStart,
      choice.eyeCareEnd,
      now.getHours() + now.getMinutes() / 60,
    ),
  );
}

/** Uses the warm light [change] from now on, the video included. */
export function useWarm(change: Partial<WarmChoice>): void {
  warmChoice.set({...warmChoice(), ...change});
  applyWarm();
  void keep(WARM_KEY, JSON.stringify(warmChoice()));
}

/** Seed colours offered in Settings (`accentChoices`); names go through
 * `tr`. */
export const ACCENTS: {name: string; rgb: number}[] = [
  {name: 'YouTube red', rgb: 0xe53935},
  {name: 'Cyan green', rgb: 0x26a69a},
  {name: 'Sky blue', rgb: 0x1e88e5},
  {name: 'Violet', rgb: 0x7e57c2},
  {name: 'Amber', rgb: 0xffb300},
  {name: 'Pink', rgb: 0xec407a},
  {name: 'Default green', rgb: 0x5cb67b},
  {name: 'Orange', rgb: 0xff9800},
  {name: 'Yellow', rgb: 0xffeb3b},
  {name: 'Lime', rgb: 0xcddc39},
  {name: 'Light green', rgb: 0x8bc34a},
  {name: 'Cyan', rgb: 0x009688},
  {name: 'Teal', rgb: 0x00bcd4},
  {name: 'Light blue', rgb: 0x03a9f4},
  {name: 'Indigo', rgb: 0x3f51b5},
  {name: 'Deep purple', rgb: 0x673ab7},
  {name: 'Blue gray', rgb: 0x607d8b},
  {name: 'Brown', rgb: 0x795548},
  {name: 'Gray', rgb: 0x9e9e9e},
];

/** Material's palette styles (`schemeVariantNames`). */
export const ACCENT_STYLES = [
  {id: 'tonalSpot', name: 'Default (Tonal Spot)'},
  {id: 'fidelity', name: 'Fidelity'},
  {id: 'content', name: 'Content'},
  {id: 'vibrant', name: 'Vibrant'},
  {id: 'expressive', name: 'Expressive'},
  {id: 'neutral', name: 'Neutral'},
  {id: 'monochrome', name: 'Monochrome'},
  {id: 'rainbow', name: 'Rainbow'},
  {id: 'fruitSalad', name: 'Fruit Salad'},
] as const;

/** Ready-made looks (`themePresets`): a seed colour and palette style,
 * and whether dark pages are black. */
export const PRESETS = [
  {name: 'Classic red', seed: 0xe53935, style: 'tonalSpot', black: false},
  {name: 'Bay blue', seed: 0x1e88e5, style: 'fidelity', black: false},
  {name: 'Forest green', seed: 0x2e7d32, style: 'tonalSpot', black: false},
  {name: 'Celadon', seed: 0x26a69a, style: 'content', black: false},
  {name: 'Lavender', seed: 0x7e57c2, style: 'tonalSpot', black: false},
  {name: 'Sakura', seed: 0xec407a, style: 'tonalSpot', black: false},
  {name: 'Sunset', seed: 0xf4511e, style: 'vibrant', black: false},
  {name: 'Graphite', seed: 0x607d8b, style: 'neutral', black: false},
  {name: 'OLED black', seed: 0x9e9e9e, style: 'monochrome', black: true},
] as const;

/** The accent chosen (`accentIndex`, `customAccent`, `schemeVariant`,
 * `systemAccent`): while [on], nsh-m3's colour scheme of it replaces the
 * skin's own colours; choosing a skin turns it off. The Legacy look always
 * has it. [index] is into [ACCENTS], or -1 for [custom]. */
export interface AccentChoice {
  on: boolean;
  index: number;
  custom: number;
  variant: string;
  system: boolean;
}
export const accent = signal(readAccent(''));
/** The accent Windows is set to, or -1 (`windowsAccent`). */
export const systemAccent = signal(-1);

/** The seed of the accent now, 0xRRGGBB, whether or not it is on. */
export function accentSeed(): number {
  const choice = accent();
  if (choice.system && systemAccent() >= 0) return systemAccent();
  return choice.index < 0
    ? choice.custom
    : (ACCENTS[choice.index]?.rgb ?? choice.custom);
}

/** What the accent is called (`accentLabel`). */
export function accentLabel(): string {
  const choice = accent();
  if (choice.system) return tr('Follow Windows accent color');
  return choice.index < 0
    ? tr('Custom')
    : tr(ACCENTS[choice.index]?.name ?? 'Custom');
}

/** Whether preset [index] is the look now (`ThemePreset.isApplied`). */
export function presetApplied(index: number): boolean {
  const preset = PRESETS[index]!;
  const choice = accent();
  return (
    choice.on &&
    !choice.system &&
    choice.index < 0 &&
    choice.custom === preset.seed &&
    choice.variant === preset.style &&
    pureBlack() === preset.black
  );
}

/** Uses the accent [change] from now on, and keeps it. */
export function useAccent(change: Partial<AccentChoice>): void {
  accent.set({...accent(), ...change});
  void keep(ACCENT_KEY, JSON.stringify(accent()));
}

/** Uses preset [index] (`ThemePreset.applyTo`). */
export function usePreset(index: number): void {
  const preset = PRESETS[index]!;
  useAccent({
    on: true,
    system: false,
    index: -1,
    custom: preset.seed,
    variant: preset.style,
  });
  useLookSwitch(pureBlack, preset.black);
}

/** The fonts Settings offers (lib/appearance_settings.dart `fontChoices`),
 * beside the ones installed on the computer. */
export function offeredFonts(): {value: string; title: string}[] {
  return [
    {
      value: 'auto',
      title: tr(
        'Automatic (default): Inter, with Chinese, Japanese and Korean characters in the forms of the interface language',
      ),
    },
    {value: 'Inter', title: tr('Inter (built-in)')},
    // The app no longer carries this face; offered only while it is the
    // one kept, so that the choice is not lost.
    ...(font() === 'Noto Sans CJK SC'
      ? [{value: 'Noto Sans CJK SC', title: 'Noto Sans CJK SC'}]
      : []),
    {value: 'system', title: tr('System default')},
    {value: 'Microsoft YaHei UI', title: tr('Microsoft YaHei')},
    {value: 'DengXian', title: tr('DengXian')},
  ];
}

/** Goes up when fonts the system lacks were downloaded. */
const fontPacks = signal(0);

/** Gets the font text in `forLanguage` needs where the system has none ('':
 * only those that came for a subtitle), and draws in it. */
export async function loadFontPacks(forLanguage: string): Promise<void> {
  if (await FontPacks.ready(forLanguage)) {
    fontPacks.set(untracked(fontPacks) + 1);
  }
}

/** The face for text in a CJK [language] whatever the interface's: the
 * system would take the interface language's forms. */
export function wordFace(language: string): string | undefined {
  if (!/^(ja|ko|zh)/.test(language)) return undefined;
  return SubtitleStyle.face('', language) || undefined;
}

/** Reads the kept skin, font, warm light, theme mode and accent. */
export async function readAppearance(): Promise<void> {
  const [keptSkin, keptFont, keptWarm, keptDark, keptAccent] =
    await Promise.all([
      Storage.getItem(SKIN_KEY).catch(() => null),
      Storage.getItem(FONT_KEY).catch(() => null),
      Storage.getItem(WARM_KEY).catch(() => null),
      Storage.getItem(DARK_KEY).catch(() => null),
      Storage.getItem(ACCENT_KEY).catch(() => null),
    ]);
  if (keptSkin != null) skin.set(keptSkin);
  if (keptFont) font.set(keptFont);
  warmChoice.set(readWarm(keptWarm ?? ''));
  darkChoice.set(readDark(keptDark ?? ''));
  accent.set(readAccent(keptAccent ?? ''));
  systemAccent.set(Accent.system());
  applyDark();
  applyWarm();
}

/** Reads the kept looks, then keeps the theme in step with them and the
 * language. */
export async function startAppearance(): Promise<void> {
  await readAppearance();
  // A schedule moves the light and the theme on its own; checked once a
  // minute while one is set and the app is in front, and on its return.
  effect(() => {
    const warm = ['hours', 'sun'].includes(warmChoice().eyeCare);
    const dark = ['hours', 'sun'].includes(darkChoice().mode);
    if (!(warm || dark) || lifecycle() === 'background') return;
    const check = () => {
      if (warm) applyWarm();
      if (dark) applyDark();
    };
    untracked(check);
    const timer = setInterval(check, WARM_CHECK_EVERY);
    cleanup(() => clearInterval(timer));
  });
  effect(() => {
    forcedDark();
    skin();
    skinRevision();
    untracked(applyDark);
  });
  effect(() => {
    void loadFontPacks(language());
  });
  ownSkins.set(Skins.own());
  // An own skin is read again as its files are edited, while it is worn
  // or the skins page is open, and the app is in front.
  effect(() => {
    const read = skinsPageOpen() || ownSkins().includes(skin());
    if (!read || lifecycle() === 'background') return;
    const timer = setInterval(reloadSkins, SKIN_CHECK_EVERY);
    cleanup(() => clearInterval(timer));
  });
  let accented = '';
  effect(() => {
    warmNow();
    skinRevision();
    fontPacks();
    const id = skin();
    // A skin of the user's own may bring font files, registered once each.
    const loaded = (more: boolean) => {
      if (more) fontPacks.set(untracked(fontPacks) + 1);
    };
    if (ownSkins().includes(id)) void Skins.loadFonts(id).then(loaded);
    // A pixel skin's Latin face knows no Chinese, Japanese or Korean.
    void FontPacks.forSkin(id, language()).then(loaded);
    // The colours are nsh-m3's Material 3 scheme in the Legacy look and
    // while an accent is chosen; the Legacy look's controls are nsh-m3's.
    const scheme =
      accent().on || id === LEGACY_SKIN
        ? JSON.stringify(m3Scheme(accentSeed(), accent().variant, pureBlack()))
        : '';
    m3Look.set(id === LEGACY_SKIN);
    Accent.choose(scheme, id === LEGACY_SKIN ? accentSeed() : -1, pureBlack());
    // The skin's drawings are made again in a new scheme, once.
    if (scheme !== accented) {
      accented = scheme;
      untracked(forgetSkinDrawings);
    }
    try {
      const theme = JSON.parse(
        Skins.theme(id, font(), language(), pureBlack()),
      );
      // Through a see-through window the accent's words need more contrast.
      if (glassOn() && glassState().shown)
        for (const side of Object.values<Record<string, string>>(
          theme.cssVars,
        )) {
          if (!side['glass-primary']) continue;
          side.primary = side['glass-primary'];
          side['primary-foreground'] = side['glass-primary-foreground'];
        }
      setTheme(theme);
      if (platform.os === 'windows') {
        const side = colorScheme() === 'dark' ? 'dark' : 'light';
        SystemSettings.tintTitleBar(theme.cssVars[side].background);
      }
    } catch (error) {
      console.warn(`skin ${id} was not applied: ${String(error)}`);
    }
  });
}

export function useSkin(id: string): void {
  // The Legacy look is made by the accent: it keeps it.
  if (accent().on && id !== LEGACY_SKIN) useAccent({on: false});
  skin.set(id);
  void keep(SKIN_KEY, id);
}

export function useFont(value: string): void {
  font.set(value);
  void Storage.setItem(FONT_KEY, value);
}
