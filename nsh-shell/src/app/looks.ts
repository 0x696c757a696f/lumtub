// How the shell is laid out, kept across runs as the Flutter app keeps
// them (lib/appearance_settings.dart, lib/app_preferences.dart): the rail's
// labels, the rail on the watch page, the narrowest video card and the
// page the app opens on.
import { signal, Storage } from "nsh";
import { minCardWidth } from "../ui";
import { navigate, type Section } from "./nav";

/** The pages the app may open on (`startPages`). */
export const START_PAGES: { id: Section; name: string }[] = [
  { id: "home", name: "Home" },
  { id: "explore", name: "Explore" },
  { id: "subscriptions", name: "Subscriptions" },
  { id: "history", name: "History" },
  { id: "playlists", name: "Playlist" },
];
/** The narrowest card offered, in points (`cardWidth`, 180 to 420). */
export const CARD_WIDTHS = Array.from({ length: 13 }, (_, i) => 180 + i * 20);

/** The rail shows icons only; pointing at one shows its name. */
export const railIconsOnly = signal(false);
/** The watch page hides the rail, as theater mode always does. */
export const watchHidesRail = signal(false);
export const startPage = signal<Section>("home");
/** The window bars (`systemTitleBar`, `hideTitleBar`, `hideMenuBar`,
 * `showStatusBar`): under a skin with its own title bar and menu bar,
 * the system's title bar instead of both, the window buttons moved into
 * the menu bar, or no menu bar. */
export const systemTitleBar = signal(false);
export const hideTitleBar = signal(false);
export const hideMenuBar = signal(false);
export const showStatusBar = signal(true);

const KEY = "looks";

interface Kept {
  railIconsOnly?: boolean;
  watchHidesRail?: boolean;
  cardWidth?: number;
  startPage?: string;
  systemTitleBar?: boolean;
  hideTitleBar?: boolean;
  hideMenuBar?: boolean;
  showStatusBar?: boolean;
}

function save(): void {
  const kept: Kept = {
    railIconsOnly: railIconsOnly(),
    watchHidesRail: watchHidesRail(),
    cardWidth: minCardWidth(),
    startPage: startPage(),
    systemTitleBar: systemTitleBar(),
    hideTitleBar: hideTitleBar(),
    hideMenuBar: hideMenuBar(),
    showStatusBar: showStatusBar(),
  };
  void Storage.setItem(KEY, JSON.stringify(kept));
}

/** Reads the kept looks and opens the start page. */
export async function startLooks(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  let kept: Kept = {};
  try {
    kept = raw ? (JSON.parse(raw) as Kept) : {};
  } catch {
    kept = {};
  }
  if (typeof kept.railIconsOnly === "boolean") railIconsOnly.set(kept.railIconsOnly);
  if (typeof kept.watchHidesRail === "boolean") watchHidesRail.set(kept.watchHidesRail);
  for (const [setting, value] of [
    [systemTitleBar, kept.systemTitleBar],
    [hideTitleBar, kept.hideTitleBar],
    [hideMenuBar, kept.hideMenuBar],
    [showStatusBar, kept.showStatusBar],
  ] as const) {
    if (typeof value === "boolean") setting.set(value);
  }
  if (CARD_WIDTHS.includes(kept.cardWidth ?? -1)) minCardWidth.set(kept.cardWidth!);
  const start = START_PAGES.find((p) => p.id === kept.startPage);
  if (start) {
    startPage.set(start.id);
    if (start.id !== "home") navigate({ name: start.id });
  }
}

export function useRailIconsOnly(on: boolean): void {
  railIconsOnly.set(on);
  save();
}

export function useWatchHidesRail(on: boolean): void {
  watchHidesRail.set(on);
  save();
}

export function useCardWidth(width: number): void {
  if (!CARD_WIDTHS.includes(width)) return;
  minCardWidth.set(width);
  save();
}

export function useStartPage(id: string): void {
  const page = START_PAGES.find((p) => p.id === id);
  if (!page) return;
  startPage.set(page.id);
  save();
}

/** Sets one of the window bars' switches; hiding the title bar and hiding
 * the menu bar each turn the other off, as the Flutter app's do. */
export function useWindowBar(which: "system" | "title" | "menu" | "status", on: boolean): void {
  if (which === "system") systemTitleBar.set(on);
  if (which === "status") showStatusBar.set(on);
  if (which === "title") {
    hideTitleBar.set(on);
    if (on) hideMenuBar.set(false);
  }
  if (which === "menu") {
    hideMenuBar.set(on);
    if (on) hideTitleBar.set(false);
  }
  save();
}
