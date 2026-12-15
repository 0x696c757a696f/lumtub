// The skin and the text font, kept across runs, applied as the theme with
// the font stacks for the language shown (Skins.theme, from the Rust side).
import { effect, setTheme, signal, Storage } from "nsh";
import { Skins, WarmLight } from "lumtub-native";
import { language, tr } from "./l10n";

/** The skin the app starts in; its theme is also the build's (`nsh.json`). */
export const START_SKIN = "mint";
const SKIN_KEY = "skin";
const FONT_KEY = "font";
const WARM_KEY = "warmLight";
/** How often a schedule is looked at again, in milliseconds. */
const WARM_CHECK_EVERY = 60_000;

export const skin = signal(START_SKIN);
/** The font chosen in Settings, as the Flutter app stores it. */
export const font = signal("auto");

/** 护眼暖色 (`EyeCare`): off, always on, or on the hours set. */
export const EYE_CARE = ["off", "always", "hours"] as const;
export type EyeCare = (typeof EYE_CARE)[number];
/** The warm light as the Flutter app keeps it: when, how warm (0.1 to 1)
 * and, for set hours, from which hour until which. */
export interface WarmChoice {
  eyeCare: EyeCare;
  warmth: number;
  eyeCareStart: number;
  eyeCareEnd: number;
}
export const DEFAULT_WARM: WarmChoice = { eyeCare: "off", warmth: 0.4, eyeCareStart: 20, eyeCareEnd: 7 };
export const warmChoice = signal<WarmChoice>({ ...DEFAULT_WARM });
/** How warm the window is now, 0 when the light is off. */
export const warmNow = signal(0);

/** Hands the warm light to the Rust side for the time now. */
function applyWarm(): void {
  const choice = warmChoice();
  const now = new Date();
  warmNow.set(WarmLight.apply(choice.eyeCare, choice.warmth, choice.eyeCareStart, choice.eyeCareEnd, now.getHours() + now.getMinutes() / 60));
}

/** A kept warm light, or none when it is not one. */
function readWarm(raw: string | null): WarmChoice | null {
  if (!raw) return null;
  try {
    const kept = JSON.parse(raw) as Partial<WarmChoice>;
    const hour = (h: unknown): h is number => typeof h === "number" && Number.isInteger(h) && h >= 0 && h <= 23;
    if (!(EYE_CARE as readonly unknown[]).includes(kept.eyeCare) || typeof kept.warmth !== "number" || !hour(kept.eyeCareStart) || !hour(kept.eyeCareEnd)) return null;
    return { eyeCare: kept.eyeCare as EyeCare, warmth: Math.min(1, Math.max(0.1, kept.warmth)), eyeCareStart: kept.eyeCareStart, eyeCareEnd: kept.eyeCareEnd };
  } catch {
    return null;
  }
}

/** Uses the warm light [change] from now on, the video included. */
export function useWarm(change: Partial<WarmChoice>): void {
  warmChoice.set({ ...warmChoice(), ...change });
  applyWarm();
  void Storage.setItem(WARM_KEY, JSON.stringify(warmChoice()));
}

/** The fonts Settings offers (lib/appearance_settings.dart `fontChoices`). */
export function fontChoices(): { value: string; title: string }[] {
  return [
    { value: "auto", title: tr("Automatic (default): Inter, with Chinese, Japanese and Korean characters in the forms of the interface language") },
    { value: "Inter", title: tr("Inter (built-in)") },
    { value: "Noto Sans CJK SC", title: tr("Noto Sans CJK SC (built-in)") },
    { value: "system", title: tr("System default") },
    { value: "Microsoft YaHei UI", title: tr("Microsoft YaHei") },
    { value: "DengXian", title: tr("DengXian") },
  ];
}

/** Reads the kept skin and font, then keeps the theme in step with them
 * and the language. */
export async function startAppearance(): Promise<void> {
  const [keptSkin, keptFont, keptWarm] = await Promise.all([
    Storage.getItem(SKIN_KEY).catch(() => null),
    Storage.getItem(FONT_KEY).catch(() => null),
    Storage.getItem(WARM_KEY).catch(() => null),
  ]);
  if (keptSkin) skin.set(keptSkin);
  if (keptFont) font.set(keptFont);
  const warm = readWarm(keptWarm);
  if (warm) warmChoice.set(warm);
  applyWarm();
  // A schedule moves the light on its own; checked once a minute.
  setInterval(() => {
    if (warmChoice().eyeCare === "hours") applyWarm();
  }, WARM_CHECK_EVERY);
  effect(() => {
    warmNow();
    const id = skin();
    try {
      setTheme(JSON.parse(Skins.theme(id, font(), language())));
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
