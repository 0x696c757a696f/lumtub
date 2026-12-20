// The skin and the text font, kept across runs, applied as the theme with
// the font stacks for the language shown (Skins.theme, from the Rust side).
import {
  effect,
  setColorScheme,
  setTheme,
  signal,
  Storage,
  untracked,
} from 'nsh';
import {Accent, Skins, Sun, type SunToday, WarmLight} from 'lumtub-native';
import {language, tr} from './l10n';
import {forgetSkinDrawings, m3Look, skinRevision} from '../ui';
import {m3Scheme} from './m3';
import {installedFonts, loadInstalledFonts} from './system-fonts';
import {pureBlack, useLookSwitch} from './looks';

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

/** 护眼暖色 (`EyeCare`): off, always on, or on the hours set. */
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
export const DEFAULT_WARM: WarmChoice = {
  eyeCare: 'off',
  warmth: 0.4,
  eyeCareStart: 20,
  eyeCareEnd: 7,
};
export const warmChoice = signal<WarmChoice>({...DEFAULT_WARM});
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

/** 主题模式 (`themeMode` and `darkSchedule`): the system's, light, dark,
 * dark from sunset to sunrise, or dark on the hours set. */
export const THEME_MODES = ['system', 'light', 'dark', 'sun', 'hours'] as const;
export type ThemeMode = (typeof THEME_MODES)[number];
export interface DarkChoice {
  mode: ThemeMode;
  /** With `hours`: dark from this hour until [darkEnd]. */
  darkStart: number;
  darkEnd: number;
}
export const DEFAULT_DARK: DarkChoice = {
  mode: 'system',
  darkStart: 19,
  darkEnd: 7,
};
export const darkChoice = signal<DarkChoice>({...DEFAULT_DARK});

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

/** Whether [hour] falls between [start] and [end] o'clock, through
 * midnight when [end] is earlier (`inHours`). */
export function inHours(hour: number, start: number, end: number): boolean {
  if (start === end) return true;
  return start < end
    ? hour >= start && hour < end
    : hour >= start || hour < end;
}

/** Light or dark for the time now, or the system's (`themeModeAt`). */
function applyDark(): void {
  const choice = darkChoice();
  if (forcedDark()) return setColorScheme('dark');
  if (choice.mode === 'sun')
    setColorScheme(sunToday().night ? 'dark' : 'light');
  else if (choice.mode === 'hours')
    setColorScheme(
      inHours(new Date().getHours(), choice.darkStart, choice.darkEnd)
        ? 'dark'
        : 'light',
    );
  else setColorScheme(choice.mode);
}

/** The page shown is dark whatever the theme mode says (the watch page's
 * `darkWatchPage`). */
export const forcedDark = signal(false);

/** Uses the theme mode [change] from now on. */
export function useDark(change: Partial<DarkChoice>): void {
  darkChoice.set({...darkChoice(), ...change});
  applyDark();
  void Storage.setItem(DARK_KEY, JSON.stringify(darkChoice()));
}

/** A kept theme mode, or none when it is not one. */
function readDark(raw: string | null): DarkChoice | null {
  if (!raw) return null;
  try {
    const kept = JSON.parse(raw) as Partial<DarkChoice>;
    if (
      !(THEME_MODES as readonly unknown[]).includes(kept.mode) ||
      !isHour(kept.darkStart) ||
      !isHour(kept.darkEnd)
    )
      return null;
    return {
      mode: kept.mode as ThemeMode,
      darkStart: kept.darkStart,
      darkEnd: kept.darkEnd,
    };
  } catch {
    return null;
  }
}

function isHour(h: unknown): h is number {
  return typeof h === 'number' && Number.isInteger(h) && h >= 0 && h <= 23;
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

/** A kept warm light, or none when it is not one. */
function readWarm(raw: string | null): WarmChoice | null {
  if (!raw) return null;
  try {
    const kept = JSON.parse(raw) as Partial<WarmChoice>;
    if (
      !(EYE_CARE as readonly unknown[]).includes(kept.eyeCare) ||
      typeof kept.warmth !== 'number' ||
      !isHour(kept.eyeCareStart) ||
      !isHour(kept.eyeCareEnd)
    )
      return null;
    return {
      eyeCare: kept.eyeCare as EyeCare,
      warmth: Math.min(1, Math.max(0.1, kept.warmth)),
      eyeCareStart: kept.eyeCareStart,
      eyeCareEnd: kept.eyeCareEnd,
    };
  } catch {
    return null;
  }
}

/** Uses the warm light [change] from now on, the video included. */
export function useWarm(change: Partial<WarmChoice>): void {
  warmChoice.set({...warmChoice(), ...change});
  applyWarm();
  void Storage.setItem(WARM_KEY, JSON.stringify(warmChoice()));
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
export const DEFAULT_ACCENT: AccentChoice = {
  on: false,
  index: 0,
  custom: 0xe53935,
  variant: 'tonalSpot',
  system: false,
};
export const accent = signal<AccentChoice>({...DEFAULT_ACCENT});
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
  void Storage.setItem(ACCENT_KEY, JSON.stringify(accent()));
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

/** A kept accent, or none when it is not one. */
function readAccent(raw: string | null): AccentChoice | null {
  if (!raw) return null;
  try {
    const kept = JSON.parse(raw) as Partial<AccentChoice>;
    if (
      typeof kept.on !== 'boolean' ||
      typeof kept.system !== 'boolean' ||
      !Number.isInteger(kept.index) ||
      kept.index! < -1 ||
      kept.index! >= ACCENTS.length ||
      !Number.isInteger(kept.custom) ||
      !ACCENT_STYLES.some(s => s.id === kept.variant)
    )
      return null;
    return {
      on: kept.on,
      system: kept.system,
      index: kept.index!,
      custom: kept.custom! & 0xffffff,
      variant: kept.variant!,
    };
  } catch {
    return null;
  }
}

/** The fonts Settings offers (lib/appearance_settings.dart `fontChoices`). */
export function fontChoices(): {value: string; title: string}[] {
  loadInstalledFonts();
  const offered = [
    {
      value: 'auto',
      title: tr(
        'Automatic (default): Inter, with Chinese, Japanese and Korean characters in the forms of the interface language',
      ),
    },
    {value: 'Inter', title: tr('Inter (built-in)')},
    {value: 'Noto Sans CJK SC', title: tr('Noto Sans CJK SC (built-in)')},
    {value: 'system', title: tr('System default')},
    {value: 'Microsoft YaHei UI', title: tr('Microsoft YaHei')},
    {value: 'DengXian', title: tr('DengXian')},
  ];
  // "Installed system fonts": the rest of what the computer has.
  const taken = new Set(offered.map(f => f.value));
  return [
    ...offered,
    ...installedFonts()
      .filter(name => !taken.has(name))
      .map(name => ({value: name, title: name})),
  ];
}

/** Reads the kept skin and font, then keeps the theme in step with them
 * and the language. */
export async function startAppearance(): Promise<void> {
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
  const warm = readWarm(keptWarm);
  if (warm) warmChoice.set(warm);
  const dark = readDark(keptDark);
  if (dark) darkChoice.set(dark);
  const kept = readAccent(keptAccent);
  if (kept) accent.set(kept);
  systemAccent.set(Accent.system());
  applyDark();
  applyWarm();
  // A schedule moves the light and the theme on its own; checked once a
  // minute.
  setInterval(() => {
    if (warmChoice().eyeCare === 'hours' || warmChoice().eyeCare === 'sun')
      applyWarm();
    if (darkChoice().mode === 'sun' || darkChoice().mode === 'hours')
      applyDark();
  }, WARM_CHECK_EVERY);
  effect(() => {
    forcedDark();
    untracked(applyDark);
  });
  ownSkins.set(Skins.own());
  setInterval(() => {
    if (skinsPageOpen() || ownSkins().includes(skin())) reloadSkins();
  }, SKIN_CHECK_EVERY);
  let accented = '';
  effect(() => {
    warmNow();
    skinRevision();
    const id = skin();
    // The colours are nsh-m3's Material 3 scheme in the Legacy look and
    // while an accent is chosen; the Legacy look's controls are nsh-m3's.
    const scheme =
      accent().on || id === LEGACY_SKIN
        ? JSON.stringify(m3Scheme(accentSeed(), accent().variant, pureBlack()))
        : '';
    m3Look.set(id === LEGACY_SKIN);
    Accent.choose(scheme);
    // The skin's drawings are made again in a new scheme, once.
    if (scheme !== accented) {
      accented = scheme;
      untracked(forgetSkinDrawings);
    }
    try {
      setTheme(JSON.parse(Skins.theme(id, font(), language(), pureBlack())));
    } catch (error) {
      console.warn(`skin ${id} was not applied: ${String(error)}`);
    }
  });
}

export function useSkin(id: string): void {
  // The Legacy look is made by the accent: it keeps it.
  if (accent().on && id !== LEGACY_SKIN) useAccent({on: false});
  skin.set(id);
  void Storage.setItem(SKIN_KEY, id);
}

export function useFont(value: string): void {
  font.set(value);
  void Storage.setItem(FONT_KEY, value);
}
