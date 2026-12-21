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
import {SystemSettings} from 'lumtub-native';
import {tv, TV} from './tv';
import {
  compact,
  minCardWidth,
  motionChoice,
  plainSkin,
  SKIN_GLASS_MIN,
  skinBackdrop,
  skinGlass,
  VIDEO_LAYOUTS,
  videoLayout,
} from '../ui';
import {navigate, type Section} from './nav';

/** The pages the app may open on (`startPages`). */
export const START_PAGES: {id: Section; name: string}[] = [
  {id: 'home', name: 'Home'},
  {id: 'explore', name: 'Explore'},
  {id: 'subscriptions', name: 'Subscriptions'},
  {id: 'history', name: 'History'},
  {id: 'playlists', name: 'Playlist'},
];
/** The narrowest card offered, in points (`cardWidth`, 180 to 420). */
export const CARD_WIDTHS = Array.from({length: 13}, (_, i) => 180 + i * 20);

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

/** iOS's Reduce Transparency: skins show their page colour, not pictures. */
const REDUCE_TRANSPARENCY = SystemSettings.access().reduceTransparency;

/** Applies 低占用模式 and 减少动画 to the ui layer's motion. */
function applyMotion(): void {
  const choice = motionPreference();
  motionChoice.set(
    lowResource() || choice === 'reduced'
      ? true
      : choice === 'full'
        ? false
        : null,
  );
  plainSkin.set(lowResource() || REDUCE_TRANSPARENCY);
}

const KEY = 'looks';

interface Kept {
  railIconsOnly?: boolean;
  watchHidesRail?: boolean;
  cardWidth?: number;
  startPage?: string;
  systemTitleBar?: boolean;
  hideTitleBar?: boolean;
  hideMenuBar?: boolean;
  showStatusBar?: boolean;
  lowResource?: boolean;
  motion?: string;
  thumbnailQuality?: string;
  skinBackground?: boolean;
  glassOpacity?: number;
  layout?: string;
  pureBlack?: boolean;
  darkWatchPage?: boolean;
  compact?: boolean;
  textScale?: number;
  transition?: string;
  navigation?: string;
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
    lowResource: lowResource(),
    motion: motionPreference(),
    thumbnailQuality: thumbnailQuality(),
    skinBackground: skinBackdrop(),
    glassOpacity: skinGlass(),
    layout: videoLayout(),
    pureBlack: pureBlack(),
    darkWatchPage: darkWatchPage(),
    compact: compact(),
    textScale: textScale(),
    transition: pageTransition(),
    navigation: navigationStyle(),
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
  if (typeof kept.railIconsOnly === 'boolean')
    railIconsOnly.set(kept.railIconsOnly);
  if (typeof kept.watchHidesRail === 'boolean')
    watchHidesRail.set(kept.watchHidesRail);
  for (const [setting, value] of [
    [systemTitleBar, kept.systemTitleBar],
    [hideTitleBar, kept.hideTitleBar],
    [hideMenuBar, kept.hideMenuBar],
    [showStatusBar, kept.showStatusBar],
    [lowResource, kept.lowResource],
    [skinBackdrop, kept.skinBackground],
    [pureBlack, kept.pureBlack],
    [darkWatchPage, kept.darkWatchPage],
    [compact, kept.compact],
  ] as const) {
    if (typeof value === 'boolean') setting.set(value);
  }
  if (TEXT_SCALES.includes(kept.textScale ?? -1))
    textScale.set(kept.textScale!);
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
  const layout = VIDEO_LAYOUTS.find(l => l.id === kept.layout);
  if (layout) videoLayout.set(layout.id);
  const transition = PAGE_TRANSITIONS.find(t => t.id === kept.transition);
  if (transition) pageTransition.set(transition.id);
  const navigation = NAVIGATION_STYLES.find(n => n.id === kept.navigation);
  if (navigation) navigationStyle.set(navigation.id);
  const motion = MOTIONS.find(m => m.id === kept.motion);
  if (motion) motionPreference.set(motion.id);
  const quality = THUMBNAIL_QUALITIES.find(q => q.id === kept.thumbnailQuality);
  if (quality) thumbnailQuality.set(quality.id);
  if (typeof kept.glassOpacity === 'number')
    skinGlass.set(Math.min(1, Math.max(SKIN_GLASS_MIN, kept.glassOpacity)));
  applyMotion();
  if (CARD_WIDTHS.includes(kept.cardWidth ?? -1))
    minCardWidth.set(kept.cardWidth!);
  const start = START_PAGES.find(p => p.id === kept.startPage);
  if (start) {
    startPage.set(start.id);
    if (start.id !== 'home') navigate({name: start.id});
  }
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

export function useCardWidth(width: number): void {
  if (!CARD_WIDTHS.includes(width)) return;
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
export function useSkinGlass(opacity: number): void {
  skinGlass.set(Math.min(1, Math.max(SKIN_GLASS_MIN, opacity)));
  save();
}
