// How the shell is laid out, kept across runs as the Flutter app keeps
// them (lib/appearance_settings.dart, lib/app_preferences.dart): the rail's
// labels, the rail on the watch page, the narrowest video card and the
// page the app opens on.
import {
  effect,
  fontScale,
  setFontScale,
  type Signal,
  signal,
  Storage,
  untracked,
} from 'nsh';
import {Looks, SystemSettings} from 'lumtub-native';
import {tv, TV} from './tv';
import {
  compact,
  minCardWidth,
  motionChoice,
  plainSkin,
  solidBackdrop,
  SKIN_GLASS_MIN,
  skinBackdrop,
  skinGlass,
  VIDEO_LAYOUTS,
  videoLayout,
  wheelGlide,
} from '../ui';
import {navigate, type Section} from './nav';
import {keep} from './keep';

/** The pages the app may open on (`startPages`). */
export const START_PAGES: {id: Section; name: string}[] = [
  {id: 'home', name: 'Home'},
  {id: 'explore', name: 'Explore'},
  {id: 'subscriptions', name: 'Subscriptions'},
  {id: 'history', name: 'History'},
  {id: 'playlists', name: 'Playlist'},
];

/** The rail shows icons only; pointing at one shows its name. */
export const railIconsOnly = signal(false);
/** The watch page hides the rail, as theater mode always does. */
export const watchHidesRail = signal(false);
export const startPage = signal<Section>('home');
/** The text's size over the system's (`textScale`, 80% to 200%). */
export const TEXT_SCALES = Array.from(
  {length: 25},
  (_, i) => Math.round((0.8 + i * 0.05) * 100) / 100,
);
export const textScale = signal(1);
/** Dark pages are black (`pureBlack`). */
export const pureBlack = signal(false);
/** The watch page is dark under a light theme too (`darkWatchPage`). */
export const darkWatchPage = signal(false);
/** The window bars (`systemTitleBar`, `hideTitleBar`, `hideMenuBar`,
 * `showStatusBar`): under a skin with its own title bar and menu bar,
 * the system's title bar instead of both, the window buttons moved into
 * the menu bar, or no menu bar. */
export const systemTitleBar = signal(false);
export const hideTitleBar = signal(false);
export const hideMenuBar = signal(false);
export const showStatusBar = signal(true);

/** 导航栏样式 (`NavigationStyle`): the rail on wide windows, or always
 * the rail or the bottom bar. */
export const NAVIGATION_STYLES = [
  {id: 'auto', name: 'Auto (sidebar on wide windows)'},
  {id: 'rail', name: 'Always use sidebar'},
  {id: 'bottom', name: 'Always use bottom bar'},
] as const;
export type NavigationStyle = (typeof NAVIGATION_STYLES)[number]['id'];
export const navigationStyle = signal<NavigationStyle>('auto');
/** The narrowest window with the rail under `auto`, in points. */
export const RAIL_MIN_WIDTH = 720;

/** 页面过渡动画 (`PageTransition`). */
export const PAGE_TRANSITIONS = [
  {id: 'fade', name: 'Fade (default)'},
  {id: 'zoom', name: 'Scale'},
  {id: 'slide', name: 'Swipe up'},
  {id: 'cupertino', name: 'Swipe left or right'},
  {id: 'none', name: 'No animation'},
] as const;
export type PageTransition = (typeof PAGE_TRANSITIONS)[number]['id'];
export const pageTransition = signal<PageTransition>('fade');

/** 减少动画 (`MotionPreference`). */
export const MOTIONS = [
  {id: 'system', name: 'Follow system'},
  {id: 'reduced', name: 'Reduce animations'},
  {id: 'full', name: 'Keep animations'},
] as const;
export type MotionPreference = (typeof MOTIONS)[number]['id'];
export const motionPreference = signal<MotionPreference>('system');

/** 缩略图画质 (`ThumbnailQuality`): the picture YouTube serves per video. */
export const THUMBNAIL_QUALITIES = [
  {id: 'mqdefault', name: 'Standard (320×180, uses the least data)'},
  {id: 'hqdefault', name: 'High (480×360, default)'},
  {id: 'sddefault', name: 'Higher (640×480)'},
  {
    id: 'maxresdefault',
    name: 'Highest (1280×720, not available for some videos)',
  },
] as const;
export type ThumbnailQuality = (typeof THUMBNAIL_QUALITIES)[number]['id'];
export const thumbnailQuality = signal<ThumbnailQuality>('hqdefault');

/** 低占用模式: no animations, the smallest thumbnails, nothing loaded
 * while the pointer rests on a video, and the skin drawn plainly (no
 * patterns, pictures or ornaments). */
export const lowResource = signal(false);

/** The thumbnail file asked for now: the smallest in 低占用模式. */
export function thumbnailFile(): ThumbnailQuality {
  return lowResource() ? 'mqdefault' : thumbnailQuality();
}

/** iOS's Reduce Transparency: the window shows its page colour, not
 * patterns or pictures. */
const REDUCE_TRANSPARENCY = SystemSettings.access().reduceTransparency;

/** Applies 低占用模式 and 减少动画 to the ui layer's motion, and the first
 * to the pictures kept in memory. */
function applyMotion(): void {
  const choice = motionPreference();
  motionChoice.set(
    lowResource() || choice === 'reduced'
      ? true
      : choice === 'full'
        ? false
        : null,
  );
  wheelGlide.set(choice !== 'reduced');
  plainSkin.set(lowResource());
  solidBackdrop.set(REDUCE_TRANSPARENCY);
  Looks.keepPictures(lowResource());
}

const KEY = 'looks';

/** The signals kept across runs, by their stored names. */
const slots = () =>
  ({
    railIconsOnly,
    watchHidesRail,
    cardWidth: minCardWidth,
    startPage,
    systemTitleBar,
    hideTitleBar,
    hideMenuBar,
    showStatusBar,
    lowResource,
    motion: motionPreference,
    thumbnailQuality,
    skinBackground: skinBackdrop,
    glassOpacity: skinGlass,
    layout: videoLayout,
    pureBlack,
    darkWatchPage,
    compact,
    textScale,
    transition: pageTransition,
    navigation: navigationStyle,
  }) as unknown as Record<string, Signal<unknown>>;

function save(): void {
  const kept = Object.entries(slots()).map(([key, slot]) => [key, slot()]);
  void keep(KEY, JSON.stringify(Object.fromEntries(kept)));
}

/** Reads the kept looks. */
export async function readLooks(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  const values = JSON.parse(Looks.read(raw ?? '')) as Record<string, unknown>;
  for (const [key, slot] of Object.entries(slots())) slot.set(values[key]);
  applyMotion();
}

/** Reads the kept looks and opens the start page. */
export async function startLooks(): Promise<void> {
  await readLooks();
  // On a TV the theme's sizes times the TV's text factor, then the
  // system's text scale (docs/TV.md section 3).
  const system = untracked(fontScale);
  effect(() =>
    setFontScale(
      tv()
        ? textScale() * TV.text * system
        : textScale() === 1
          ? 'system'
          : textScale(),
    ),
  );
  const start = untracked(startPage);
  if (start !== 'home') navigate({name: start});
}

/** Sets one of the looks' switches and keeps it. */
export function useLookSwitch(setting: Signal<boolean>, on: boolean): void {
  setting.set(on);
  save();
}

export function useTextScale(scale: number): void {
  if (!TEXT_SCALES.includes(scale)) return;
  textScale.set(scale);
  save();
}

export function useNavigationStyle(id: string): void {
  const style = NAVIGATION_STYLES.find(n => n.id === id);
  if (!style) return;
  navigationStyle.set(style.id);
  save();
}

export function usePageTransition(id: string): void {
  const transition = PAGE_TRANSITIONS.find(t => t.id === id);
  if (!transition) return;
  pageTransition.set(transition.id);
  save();
}

export function useVideoLayout(id: string): void {
  const layout = VIDEO_LAYOUTS.find(l => l.id === id);
  if (!layout) return;
  videoLayout.set(layout.id);
  save();
}

export function useRailIconsOnly(on: boolean): void {
  railIconsOnly.set(on);
  save();
}

export function useWatchHidesRail(on: boolean): void {
  watchHidesRail.set(on);
  save();
}

/** The narrowest card [width] in points, 180 to 420 (`cardWidth`). */
export function useCardWidth(width: number): void {
  minCardWidth.set(width);
  save();
}

export function useStartPage(id: string): void {
  const page = START_PAGES.find(p => p.id === id);
  if (!page) return;
  startPage.set(page.id);
  save();
}

/** Sets one of the window bars' switches; hiding the title bar and hiding
 * the menu bar each turn the other off, as the Flutter app's do. */
export function useWindowBar(
  which: 'system' | 'title' | 'menu' | 'status',
  on: boolean,
): void {
  if (which === 'system') systemTitleBar.set(on);
  if (which === 'status') showStatusBar.set(on);
  if (which === 'title') {
    hideTitleBar.set(on);
    if (on) hideMenuBar.set(false);
  }
  if (which === 'menu') {
    hideMenuBar.set(on);
    if (on) hideTitleBar.set(false);
  }
  save();
}

export function useLowResource(on: boolean): void {
  lowResource.set(on);
  applyMotion();
  save();
}

export function useMotion(id: string): void {
  const motion = MOTIONS.find(m => m.id === id);
  if (!motion) return;
  motionPreference.set(motion.id);
  applyMotion();
  save();
}

export function useThumbnailQuality(id: string): void {
  const quality = THUMBNAIL_QUALITIES.find(q => q.id === id);
  if (!quality) return;
  thumbnailQuality.set(quality.id);
  save();
}

/** 皮肤背景: the skin's pictures, landscape and ornaments behind the pages. */
export function useSkinBackground(on: boolean): void {
  skinBackdrop.set(on);
  save();
}

/** How solid a glass skin's panes are, 0.3 to 1. */
export function useSkinGlass(opacity: number, preview = false): void {
  skinGlass.set(Math.min(1, Math.max(SKIN_GLASS_MIN, opacity)));
  if (!preview) save();
}
