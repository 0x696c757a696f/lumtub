// How a page comes in when the app moves to it, as the Flutter app's: the
// pages of its shell cross-fade, sliding a little between a phone's bottom
// tabs (`PageSwitcher`), and the pages it pushes take the page transition
// (lib/ui/theme.dart), which on iOS is always Cupertino's.
import {
  createMotion,
  effect,
  type MotionSpec,
  platform,
  untracked,
  type ViewStyle,
  windowSize,
} from 'nsh';
import {motion, motionReduced} from '../ui';
import {isPhone} from './form';
import {rtl} from './l10n';
import {lowResource, pageTransition, type PageTransition} from './looks';
import {
  EASE,
  EASE_IN,
  emphasized,
  fastEaseInToSlowEaseOut,
  FAST_OUT_SLOW_IN,
  LINEAR_TO_EASE_OUT,
  TAB_PAGE_SLIDE,
  TIMES,
} from './motion';
import {isPop, page, type Page, sectionOf} from './nav';

/** The pages the Flutter app pushes over its shell (`MaterialPageRoute`). */
const PUSHED: Page['name'][] = [
  'skins',
  'watchStats',
  'logs',
  'support',
  'vocabulary',
  'review',
  'levelTest',
  'levelVideos',
];

function pushed(p: Page): boolean {
  // A phone's settings group is a page of its own (`openSettingsCategory`).
  if (p.name === 'settings') return !!p.category && isPhone();
  return PUSHED.includes(p.name);
}

/** The bottom bar's tab [p] is on, none for a page not in it
 * (`_slideIndex`). */
function tabOf(p: Page): number | undefined {
  if (p.name === 'search') return undefined;
  switch (sectionOf(p)) {
    case 'home':
      return 0;
    case 'explore':
      return 1;
    case 'subscriptions':
      return 2;
    case 'learning':
      return 3;
    case 'history':
    case 'playlists':
    case 'downloads':
      return 4;
    default:
      return undefined;
  }
}

/** What tells one page from another. */
function keyOf(p: Page): string {
  switch (p.name) {
    case 'channel':
      return `channel:${p.channel.id}`;
    case 'playlist':
      return `playlist:${p.id}`;
    case 'youtubePlaylist':
      return `youtube:${p.playlist.id}`;
    case 'search':
      return `search:${p.query}`;
    case 'settings':
      return `settings:${p.category ?? ''}`;
    default:
      return p.name;
  }
}

/** A pushed page coming in ([back]: the one under it coming back). */
function routeMotion(
  chosen: PageTransition,
  back: boolean,
): MotionSpec | undefined {
  const {width, height} = untracked(windowSize);
  const side = untracked(rtl) ? -1 : 1;
  const fade = (from: number, to: number) => [
    {offset: 0, value: 0, easing: 'linear' as const},
    {offset: from, value: 0, easing: 'linear' as const},
    {offset: to, value: 1, easing: 'linear' as const},
    {offset: 1, value: 1},
  ];
  const style = platform.os === 'ios' ? 'cupertino' : chosen;
  switch (style) {
    case 'fade':
      return {
        duration: TIMES.fadeForwards,
        keyframes: {
          translateX: emphasized((back ? -0.25 : 0.25) * width * side, 0),
          opacity: fade(0, 0.75),
        },
      };
    case 'zoom':
      return {
        duration: TIMES.zoom,
        keyframes: {
          scale: emphasized(back ? 1.05 : 0.85, 1),
          ...(back ? {} : {opacity: fade(0.125, 0.25)}),
        },
      };
    case 'slide':
      // Material's `FadeUpwards` leaves the page under it still.
      return back
        ? undefined
        : {
            duration: TIMES.fadeUpwards,
            keyframes: {
              translateY: [{value: 0.25 * height, easing: FAST_OUT_SLOW_IN}, 0],
              opacity: [{value: 0, easing: EASE_IN}, 1],
            },
          };
    case 'cupertino':
      return {
        duration: TIMES.cupertino,
        keyframes: {
          translateX: back
            ? [{value: (-width / 3) * side, easing: LINEAR_TO_EASE_OUT}, 0]
            : fastEaseInToSlowEaseOut(width * side, 0),
        },
      };
    default:
      return undefined;
  }
}

/** A change of the shell's page. */
function switchMotion(from: Page, to: Page, tabs: boolean): MotionSpec {
  const [a, b] = [tabOf(from), tabOf(to)];
  const way = tabs && a !== undefined && b !== undefined ? Math.sign(b - a) : 0;
  if (!way)
    return {
      duration: motion.normal,
      easing: 'linear',
      keyframes: {opacity: [0, 1]},
    };
  const dx =
    TAB_PAGE_SLIDE *
    untracked(windowSize).width *
    way *
    (untracked(rtl) ? -1 : 1);
  return {
    duration: motion.slow,
    easing: EASE,
    keyframes: {opacity: [0, 1], translateX: [dx, 0]},
  };
}

/** The pages' style: each new page but the watch page comes in as above.
 * [bottomTabs] says whether the app shows its bottom bar. */
export function usePageMotion(bottomTabs: () => boolean): ViewStyle {
  const m = createMotion();
  let last = untracked(page);
  effect(() => {
    const to = page();
    const from = last;
    last = to;
    if (
      keyOf(to) === keyOf(from) ||
      to.name === 'watch' ||
      from.name === 'watch' ||
      untracked(lowResource)
    )
      return;
    const back = isPop(to);
    const route = back ? pushed(from) : pushed(to);
    let spec: MotionSpec | undefined;
    if (untracked(motionReduced)) {
      // Pushed pages just change; the shell's keep a short fade.
      spec = route
        ? undefined
        : {
            duration: TIMES.quiet,
            easing: 'linear',
            keyframes: {opacity: [0, 1]},
          };
    } else {
      spec = route
        ? routeMotion(untracked(pageTransition), back)
        : switchMotion(from, to, untracked(bottomTabs));
    }
    if (!spec) return;
    m.reset();
    // Reduced motion keeps its short fade, which NSH would skip.
    void m.play(spec, {ignoreReduceMotion: true});
  });
  return m.style;
}
