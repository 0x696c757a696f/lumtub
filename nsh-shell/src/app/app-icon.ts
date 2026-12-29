// The app's icon (`AppIcon`), on the window, the Dock or the home screen
// (app_icon.rs) and in the tray.
import {Storage, signal} from 'nsh';
import {AppIcon as Shown} from 'lumtub-native';
import classic from './icons/classic.png';
import gold from './icons/gold.png';
import tabor from './icons/tabor.png';

export const APP_ICONS = [
  {id: 'classic', name: 'Classic', image: classic},
  {id: 'tabor', name: 'Light of Tabor', image: tabor},
  {id: 'gold', name: 'Gold ground', image: gold},
] as const;
export type AppIcon = (typeof APP_ICONS)[number]['id'];
export const appIcon = signal<AppIcon>('classic');

const KEY = 'appIcon';

function show(id: AppIcon): void {
  appIcon.set(id);
  void Shown.show(id);
}

export async function startAppIcon(): Promise<void> {
  const kept = await Storage.getItem(KEY).catch(() => null);
  const icon = APP_ICONS.find(i => i.id === kept);
  if (icon) show(icon.id);
}

export function useAppIcon(id: string): void {
  const icon = APP_ICONS.find(i => i.id === id);
  if (!icon) return;
  show(icon.id);
  void Storage.setItem(KEY, icon.id);
}

/** The chosen icon's picture. */
export function appIconImage(): (typeof APP_ICONS)[number]['image'] {
  return APP_ICONS.find(i => i.id === appIcon())!.image;
}
