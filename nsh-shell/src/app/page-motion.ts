// How one page gives way to the next, as in the Flutter app: the pages of
// its shell cross-fade, sliding a little between a phone's bottom tabs
// (`PageSwitcher`), and the pages it pushes take the page transition
// (lib/ui/theme.dart), which on iOS is always Cupertino's. Both pages are
// drawn while it lasts (`shell/PageStack.tsx`).
import {type MotionSpec, platform, untracked, windowSize} from 'nsh';
import {motion, motionReduced} from '../ui';
import {PHONE_BELOW} from './form';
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
import {type Page, sectionOf} from './nav';
import {tv} from './tv';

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

export function pushed(p: Page): boolean {
  if (p.name === 'settings') return !!(p.own || p.sub);
  return PUSHED.includes(p.name);
}

/** Whether [p] lies over the whole window, the bars too, as the pages
 * Flutter pushes on its root navigator: a settings page's own pages, and
 * on a phone the ones named here. A TV keeps its side menu. */
export function bare(p: Page): boolean {
  if (tv()) return false;
  if (p.name === 'settings') return pushed(p);
  return (
    windowSize().width < PHONE_BELOW &&
    ['skins', 'watchStats', 'logs'].includes(p.name)
  );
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
export function keyOf(p: Page): string {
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
      return `settings:${p.category ?? ''}:${p.own ?? ''}:${p.sub ?? ''}:${p.group ?? ''}`;
    default:
      return p.name;
  }
}

/** The page transition in force: always Cupertino's on iOS. */
function style(): PageTransition {
  return platform.os === 'ios' ? 'cupertino' : untracked(pageTransition);
}

const fade = (from: number, to: number, start = 0, end = 1) => [
  {offset: 0, value: from, easing: 'linear' as const},
  {offset: start, value: from, easing: 'linear' as const},
  {offset: end, value: to, easing: 'linear' as const},
  {offset: 1, value: to},
];

/** How the two pages of a change move. [over] says which lies on top,
 * [opaque] whether it covers the other with the page colour. */
export type Transition = {
  incoming?: MotionSpec;
  leaving?: MotionSpec;
  over: 'incoming' | 'leaving';
  opaque: boolean;
};

/** A pushed page coming in, or ([back]) going away. */
function routeTransition(back: boolean): Transition | undefined {
  const {width, height} = untracked(windowSize);
  const side = untracked(rtl) ? -1 : 1;
  const top = back ? 'leaving' : 'incoming';
  switch (style()) {
    case 'fade': {
      // Material's `FadeForwards`: the page on the way out is gone in the
      // first quarter, the other takes three quarters to show.
      const duration = TIMES.fadeForwards;
      return {
        over: top,
        opaque: false,
        incoming: {
          duration,
          keyframes: {
            translateX: emphasized((back ? -0.25 : 0.25) * width * side, 0),
            opacity: fade(0, 1, 0, 0.75),
          },
        },
        leaving: {
          duration,
          keyframes: {
            translateX: emphasized(0, (back ? 0.25 : -0.25) * width * side),
            opacity: fade(1, 0, 0, 0.25),
          },
        },
      };
    }
    case 'zoom': {
      const duration = TIMES.zoom;
      return {
        over: top,
        opaque: true,
        incoming: {
          duration,
          keyframes: {
            scale: emphasized(back ? 1.05 : 0.85, 1),
            ...(back ? {} : {opacity: fade(0, 1, 0.125, 0.25)}),
          },
        },
        leaving: {
          duration,
          keyframes: {
            scale: emphasized(1, back ? 0.9 : 1.05),
            ...(back ? {opacity: fade(1, 0, 0.0825, 0.2075)} : {}),
          },
        },
      };
    }
    case 'slide': {
      // Material's `FadeUpwards` leaves the page under it still.
      const duration = TIMES.fadeUpwards;
      const away = 0.25 * height;
      return {
        over: top,
        opaque: true,
        incoming: back
          ? undefined
          : {
              duration,
              keyframes: {
                translateY: [{value: away, easing: FAST_OUT_SLOW_IN}, 0],
                opacity: [{value: 0, easing: EASE_IN}, 1],
              },
            },
        leaving: back
          ? {
              duration,
              keyframes: {
                translateY: [{value: 0, easing: FAST_OUT_SLOW_IN}, away],
                opacity: [{value: 1, easing: EASE_IN}, 0],
              },
            }
          : {duration, keyframes: {opacity: [1, 1]}},
      };
    }
    case 'cupertino': {
      const duration = TIMES.cupertino;
      const under = (-width / 3) * side;
      return {
        over: top,
        opaque: true,
        incoming: {
          duration,
          keyframes: {
            translateX: back
              ? [{value: under, easing: LINEAR_TO_EASE_OUT}, 0]
              : fastEaseInToSlowEaseOut(width * side, 0),
          },
        },
        leaving: {
          duration,
          keyframes: {
            translateX: back
              ? fastEaseInToSlowEaseOut(0, width * side)
              : [{value: 0, easing: LINEAR_TO_EASE_OUT}, under],
          },
        },
      };
    }
    default:
      return undefined;
  }
}

/** A change of the shell's page: the two cross-fade, sliding between the
 * bottom bar's tabs. */
function switchTransition(from: Page, to: Page, tabs: boolean): Transition {
  const [a, b] = [tabOf(from), tabOf(to)];
  const way = tabs && a !== undefined && b !== undefined ? Math.sign(b - a) : 0;
  const dx =
    TAB_PAGE_SLIDE *
    untracked(windowSize).width *
    way *
    (untracked(rtl) ? -1 : 1);
  const timing = way
    ? {duration: motion.slow, easing: EASE}
    : {duration: motion.normal, easing: 'linear' as const};
  return {
    over: 'incoming',
    opaque: false,
    incoming: {
      ...timing,
      keyframes: {opacity: [0, 1], ...(way ? {translateX: [dx, 0]} : {})},
    },
    leaving: {
      ...timing,
      keyframes: {opacity: [1, 0], ...(way ? {translateX: [0, -dx]} : {})},
    },
  };
}

/** The change from [from] to [to], none where one page just takes the
 * other's place: the watch page, low resource mode, and pushed pages while
 * motion is reduced (the shell's keep a short cross-fade). [tabs] says
 * whether the app shows its bottom bar. */
export function transitionBetween(
  from: Page,
  to: Page,
  back: boolean,
  tabs: boolean,
): Transition | undefined {
  if (to.name === 'watch' || from.name === 'watch' || untracked(lowResource))
    return undefined;
  const route = back ? pushed(from) : pushed(to);
  if (untracked(motionReduced)) {
    if (route) return undefined;
    const quiet = {duration: TIMES.quiet, easing: 'linear' as const};
    return {
      over: 'incoming',
      opaque: false,
      incoming: {...quiet, keyframes: {opacity: [0, 1]}},
      leaving: {...quiet, keyframes: {opacity: [1, 0]}},
    };
  }
  return route ? routeTransition(back) : switchTransition(from, to, tabs);
}
