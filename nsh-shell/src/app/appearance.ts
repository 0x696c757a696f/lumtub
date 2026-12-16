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
import {Skins, Sun, type SunToday, WarmLight} from 'lumtub-native';
import {language, tr} from './l10n';
import {forgetSkinDrawings, skinRevision} from '../ui';
import {pureBlack} from './looks';

/** The skin the app starts in; its theme is also the build's (`nsh.json`). */
export const START_SKIN = 'mint';
const SKIN_KEY = 'skin';
const FONT_KEY = 'font';
const WARM_KEY = 'warmLight';
const DARK_KEY = 'themeMode';
/** How often a schedule is looked at again, in milliseconds. */
const WARM_CHECK_EVERY = 60_000;
/** How often the user's skins folder is looked at for saved changes. */
const SKIN_CHECK_EVERY = 2_000;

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

/** The fonts Settings offers (lib/appearance_settings.dart `fontChoices`). */
export function fontChoices(): {value: string; title: string}[] {
  return [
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
}

/** Reads the kept skin and font, then keeps the theme in step with them
 * and the language. */
export async function startAppearance(): Promise<void> {
  const [keptSkin, keptFont, keptWarm, keptDark] = await Promise.all([
    Storage.getItem(SKIN_KEY).catch(() => null),
    Storage.getItem(FONT_KEY).catch(() => null),
    Storage.getItem(WARM_KEY).catch(() => null),
    Storage.getItem(DARK_KEY).catch(() => null),
  ]);
  if (keptSkin) skin.set(keptSkin);
  if (keptFont) font.set(keptFont);
  const warm = readWarm(keptWarm);
  if (warm) warmChoice.set(warm);
  const dark = readDark(keptDark);
  if (dark) darkChoice.set(dark);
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
  effect(() => {
    warmNow();
    skinRevision();
    const id = skin();
    try {
      setTheme(JSON.parse(Skins.theme(id, font(), language(), pureBlack())));
    } catch (error) {
      console.warn(`skin ${id} was not applied: ${String(error)}`);
    }
  });
}

export function useSkin(id: string): void {
  skin.set(id);
  void Storage.setItem(SKIN_KEY, id);
}

export function useFont(value: string): void {
  font.set(value);
  void Storage.setItem(FONT_KEY, value);
}
