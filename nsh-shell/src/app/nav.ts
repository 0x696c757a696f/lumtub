// Where the app is: the page shown and the way back, as the Flutter app's
// `PageMode` and its back stack (lib/app/navigation_actions.dart).

import {signal} from 'nsh';
import type {
  ChannelSummary,
  Playable,
  PostSummary,
  VideoSummary,
} from 'lumtub-native';
import {takeBack} from './back-hold';
import {touchFirst} from './form';
import {restoreQueue} from './queue';
import {tv} from './tv';

/** What the player plays: a video, or a downloaded or local file. */
export type WatchTarget = {video: VideoSummary} | {playable: Playable};

/** The video playing now, on the watch page or in the mini player over
 * the other pages. */
export const playing = signal<WatchTarget | undefined>(undefined);
/** Where the playing video is, in seconds. */
export const playingAt = signal(0);
/** How long it is, 0 while unknown. */
export const playingLength = signal(0);

/** A youtu.be link that starts at [seconds] (lib/timestamp_link.dart);
 * none for a live stream or at the very start. */
export function timestampLink(
  id: string,
  seconds: number,
  live: boolean,
): string | undefined {
  const whole = Math.floor(seconds);
  if (live || whole <= 0 || !/^[A-Za-z0-9_-]{11}$/.test(id)) return undefined;
  return `https://youtu.be/${id}?t=${whole}`;
}

/** The rail's pages, in the Flutter app's order. */
export type Section =
  | 'home'
  | 'explore'
  | 'subscriptions'
  | 'history'
  | 'playlists'
  | 'downloads'
  | 'learning';

export type SettingsSub =
  | 'subtitles'
  | 'translation'
  | 'sponsorblock'
  | 'speed'
  | 'font'
  | 'color'
  | 'picture'
  | 'blocked'
  | 'groups'
  | 'media'
  | 'group'
  | 'mediaGroup'
  | 'piped'
  | 'invidious'
  | 'components'
  | 'servers';

/** What Wander's page narrows its picks to; empty for any. */
export interface WanderChoices {
  way: string;
  topic: string;
  language: string;
  source: string;
}

export type Page =
  | {name: Section}
  | {name: 'search'; query: string}
  // [own]: a phone's group as a page of its own; [sub]: a page inside a
  // group (Flutter's pushed settings pages).
  | {
      name: 'settings';
      category?: string;
      own?: boolean;
      sub?: SettingsSub;
      /** The block list's group whose entries the page lists. */
      group?: string;
    }
  | {name: 'watch'; video?: VideoSummary; playable?: Playable}
  // [post]: a linked community post, shown with its comments.
  | {
      name: 'channel';
      channel: ChannelSummary;
      tab?: 'posts';
      post?: PostSummary;
    }
  | {name: 'playlist'; id: string}
  | {name: 'youtubePlaylist'; playlist: VideoSummary}
  | {name: 'skins'}
  | {name: 'watchStats'}
  | {name: 'logs'}
  | {name: 'licenses'}
  | {name: 'support'}
  | {name: 'gallery'}
  | {name: 'vocabulary'}
  | {name: 'review'; video?: string}
  | {name: 'levelTest'; language?: string}
  | {name: 'levelVideos'}
  | {name: 'wanderCollections'}
  // The pool as the choices on Wander's page narrow it.
  | {name: 'wanderPool'; choices: WanderChoices};

/** The longest way back kept. */
const MAX_BACK = 50;

export const page = signal<Page>({name: 'home'});
const backStack: Page[] = [];
let popped: Page | undefined;

/** Whether [p] was reached by going back. */
export function isPop(p: Page): boolean {
  return p === popped;
}

/** Shows [next], keeping where the app was for `back`. */
export function navigate(next: Page) {
  const current = page();
  if (JSON.stringify(current) === JSON.stringify(next)) return;
  popped = undefined;
  backStack.push(current);
  if (backStack.length > MAX_BACK) backStack.shift();
  page.set(next);
}

/** Whether there is a page to go back to. */
export function canGoBack(): boolean {
  return backStack.length > 0;
}

/** The page `back` would show. */
export function previousPage(): Page | undefined {
  return backStack[backStack.length - 1];
}

/** Goes back a page; false when there is nowhere to go. */
export function back(): boolean {
  if (takeBack()) return true;
  const previous = backStack.pop();
  if (!previous) return false;
  popped = previous;
  if (previous.name === 'watch') restoreQueue(previous);
  page.set(previous);
  return true;
}

/** The rail entry [p] belongs to, none for pages outside the rail. */
export function sectionOf(p: Page): Section | null {
  switch (p.name) {
    case 'home':
    case 'explore':
    case 'subscriptions':
    case 'history':
    case 'playlists':
    case 'downloads':
    case 'learning':
      return p.name;
    case 'vocabulary':
    case 'review':
    case 'levelTest':
    case 'levelVideos':
      return 'learning';
    case 'wanderCollections':
    case 'wanderPool':
      return 'explore';
    default:
      return null;
  }
}

/** The pages of Settings: its own and the ones it opens. */
const SETTINGS_PAGES: Page['name'][] = [
  'settings',
  'skins',
  'logs',
  'licenses',
  'support',
  'watchStats',
];

/** Settings were opened over the watch page, and Back leads there. */
export function overWatch(): boolean {
  let p = page();
  let i = backStack.length - 1;
  if (!SETTINGS_PAGES.includes(p.name)) return false;
  while (SETTINGS_PAGES.includes(p.name) && i >= 0) p = backStack[i--]!;
  return p.name === 'watch';
}

/** The rail entry the navigation marks: under the watch page, that of the
 * page it was opened from, as the Flutter app keeps its mode there. */
export function markedSection(): Section | null {
  let p = page();
  for (let i = backStack.length - 1; p.name === 'watch' && i >= 0; i--) {
    p = backStack[i]!;
  }
  // What a search found is Explore's.
  if (p.name === 'search') return 'explore';
  return p.name === 'watch' ? 'home' : sectionOf(p);
}

/** How the watch page uses the window (lib/ui/player_controls.dart):
 * with the frame, in theater mode (the rail hidden, the picture across the
 * page), filling the window (W), which full screen (F) also does, or
 * the window made a small picture in picture over the others. */
export type PlayerLayout = 'normal' | 'theater' | 'fill' | 'pip';
export const playerLayout = signal<PlayerLayout>('normal');

/** Theater mode is chosen: kept for the session, apart from full screen and
 * from leaving the watch page (lib/theater_mode.dart). */
let theater = false;
export function setTheater(on: boolean): void {
  theater = on;
  playerLayout.set(framedLayout());
}
/** The layout the watch page goes back to when the player stops filling. */
export function framedLayout(): PlayerLayout {
  return theater ? 'theater' : 'normal';
}

/** Whether the player is full screen, its window in [mode]. A phone or
 * tablet has no window to set: there the player filling the screen is it. */
export function isFullScreen(mode: string | undefined): boolean {
  return touchFirst && !tv()
    ? playerLayout() === 'fill'
    : mode === 'fullScreen';
}
