// 应用图标 (`AppIcon`): the picture the tray shows. The window and the
// taskbar keep the executable's icon: NSH sets them from it only.
import { Storage, signal } from "nsh";
import classic from "./icons/classic.png";
import gold from "./icons/gold.png";
import tabor from "./icons/tabor.png";

export const APP_ICONS = [
  { id: "classic", name: "Classic", image: classic },
  { id: "tabor", name: "Light of Tabor", image: tabor },
  { id: "gold", name: "Gold ground", image: gold },
] as const;
export type AppIcon = (typeof APP_ICONS)[number]["id"];
export const appIcon = signal<AppIcon>("classic");

const KEY = "appIcon";

export async function startAppIcon(): Promise<void> {
  const kept = await Storage.getItem(KEY).catch(() => null);
  const icon = APP_ICONS.find((i) => i.id === kept);
  if (icon) appIcon.set(icon.id);
}

export function useAppIcon(id: string): void {
  const icon = APP_ICONS.find((i) => i.id === id);
  if (!icon) return;
  appIcon.set(icon.id);
  void Storage.setItem(KEY, icon.id);
}

/** The chosen icon's picture. */
export function appIconImage(): (typeof APP_ICONS)[number]["image"] {
  return APP_ICONS.find((i) => i.id === appIcon())!.image;
}
