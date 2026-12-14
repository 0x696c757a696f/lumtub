// The skin and the text font, kept across runs, applied as the theme with
// the font stacks for the language shown (Skins.theme, from the Rust side).
import { effect, setTheme, signal, Storage } from "nsh";
import { Skins } from "lumtub-native";
import { language, tr } from "./l10n";

/** The skin the app starts in; its theme is also the build's (`nsh.json`). */
export const START_SKIN = "mint";
const SKIN_KEY = "skin";
const FONT_KEY = "font";

export const skin = signal(START_SKIN);
/** The font chosen in Settings, as the Flutter app stores it. */
export const font = signal("auto");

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
  const [keptSkin, keptFont] = await Promise.all([
    Storage.getItem(SKIN_KEY).catch(() => null),
    Storage.getItem(FONT_KEY).catch(() => null),
  ]);
  if (keptSkin) skin.set(keptSkin);
  if (keptFont) font.set(keptFont);
  effect(() => {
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
