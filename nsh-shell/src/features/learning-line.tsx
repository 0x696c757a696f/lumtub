// The subtitle line while learning: its words one by one with their
// readings, a press on a word opening its card
// (lib/ui/pages/watch_page.dart `subtitleViewFor`). Playback waits while the
// pointer rests on the line (悬停暂停).
import {cleanup, effect, signal, untracked, View} from 'nsh';
import {Learning, SubtitleStyle, WordCards, type WordView} from 'lumtub-native';
import {touchFirst} from '../app/form';
import {tr} from '../app/l10n';
import {learningState, noticePacks, refreshLearning} from '../app/learning';
import {subtitleLook} from '../app/preferences';
import type {Rect} from '../app/stage';
import {type Ground, onGlass, Pressable, RubyLine} from '../ui';
import {
  type LineWidth,
  subtitleColor,
  subtitleSizes,
  SubtitleText,
} from './ui-subtitle';
import {openedIn, openWord} from './word-card';

/** On yellow or amber subtitles the amber of a hard word cannot be told
 * apart: those take light blue (`_hardColorOn`). */
const onAmber: Ground = Object.create(onGlass, {hard: {value: '#7fdbff'}});

function groundFor(rgb: number): Ground {
  const [r, g, b] = [rgb >> 16, (rgb >> 8) & 255, rgb & 255];
  const [most, least] = [Math.max(r, g, b), Math.min(r, g, b)];
  if (most === least || most !== Math.max(r, g)) return onGlass;
  const hue =
    60 * (most === r ? (g - b) / (most - least) : 2 + (b - r) / (most - least));
  const amber = hue >= 20 && hue <= 75 && (most - least) / most > 0.35;
  return amber ? onAmber : onGlass;
}

/** How long playback waits after the pointer leaves the line, in ms. */
const RESUME_AFTER = 350;
/** How often the pack is asked whether what lines show changed, while the
 * video plays: a dictionary read, a word graded on another page. */
const POLL = 1000;
/** How far a finger moves across the line before it is a swipe. */
const SWIPE = 24;

export interface LearningLineProps {
  /** The subtitle line playing now. */
  text: string;
  /** The second subtitle now, over the first; blurred until pointed at or
   * pressed when [blur]. */
  second: string;
  /** The languages of the two. */
  language: string;
  secondLanguage: string;
  blur: boolean;
  /** The translation was pressed to show plainly, until another line comes. */
  revealed: boolean;
  onRevealed: (on: boolean) => void;
  /** The line is drawn with its words to press (a dictionary is ready),
   * else as plain text. */
  words: boolean;
  /** The picture's height. */
  height: number;
  widest: LineWidth;
  /** The player's bars show. */
  bars: boolean;
  playing: boolean;
  onToggle: () => void;
  /** A finger swiped across the line: -1 to the line before, 1 to the
   * next. */
  onSwipe?: (step: number) => void;
}

/** The second subtitle's line: what it says up to a blank line. */
const cleaned = (text: string) => text.split(/\n\s*\n/)[0].trim();

/** A line as one gap-free piece, for a language with no dictionary yet. */
const plain = (text: string): WordView[] => [
  {
    text,
    reading: null,
    isWord: false,
    language: '',
    hard: false,
    known: false,
    learning: false,
    unknown: false,
    hidden: false,
    saved: false,
  },
];

export function LearningLine(props: LearningLineProps) {
  let waiting: ReturnType<typeof setTimeout> | undefined;
  /** The pointer on the line stopped playback, which goes on after. */
  let held = false;

  // A paused video asks nothing: no timer wakes the app for it.
  effect(() => {
    if (!props.playing) return;
    const timer = setInterval(() => {
      const kept = untracked(() => learningState().revision);
      if (Learning.revision() !== kept) refreshLearning();
    }, POLL);
    cleanup(() => clearInterval(timer));
  });
  cleanup(() => {
    if (waiting) clearTimeout(waiting);
  });

  const words = () => {
    const cut = (learningState().revision, WordCards.line(props.text));
    if (!cut) noticePacks();
    return cut ?? plain(props.text);
  };
  const look = () => subtitleLook();
  const sizes = () => subtitleSizes(props.height, false, props.bars);
  const size = () => sizes().size;

  const hover = (over: boolean) => {
    if (waiting) clearTimeout(waiting);
    if (!learningState().hoverPause) return;
    if (!over) {
      waiting = setTimeout(() => {
        if (!held) return;
        held = false;
        if (!props.playing) props.onToggle();
      }, RESUME_AFTER);
    } else if (!held && props.playing) {
      held = true;
      props.onToggle();
    }
  };
  /** Opens the card of the words [first] to [last], which goes on with the
   * playback the pointer stopped (`takeHoverPause`). */
  const open = (first: number, last: number, anchor?: Rect) => {
    if (waiting) clearTimeout(waiting);
    const opening = openWord({
      sentence: props.text,
      first,
      last,
      translation: cleaned(props.second),
      translationShown: true,
      anchor,
      resume: held,
    });
    if (opening) held = false;
  };

  const reveal = () => props.onRevealed(!props.revealed);

  /** A held finger picks words: no swipe meanwhile. */
  const picking = signal(false);
  return (
    <View
      accessible={false}
      style={{
        position: 'absolute',
        left: 0,
        right: 0,
        bottom: sizes().bottom,
        alignItems: 'center',
        gap: sizes().gap,
        pointerEvents: 'box-none',
      }}
    >
      <If when={cleaned(props.second)}>
        {text => {
          const line = () => (
            <SubtitleText
              second
              text={text()}
              language={props.secondLanguage}
              size={sizes().second}
              outline={sizes().outline}
              widest={props.widest}
            />
          );
          return (
            <If when={props.blur} else={line()}>
              <Pressable
                look={props.revealed ? 'plain' : 'blurred'}
                accessibilityLabel={tr('Show the translation')}
                onPress={reveal}
                style={{alignItems: 'center'}}
              >
                {line()}
              </Pressable>
            </If>
          );
        }}
      </If>
      <If when={props.text}>
        <If
          when={props.words}
          else={
            <SubtitleText
              text={props.text}
              language={props.language}
              size={size()}
              outline={sizes().outline}
              widest={props.widest}
            />
          }
        >
          <View
            style={{maxWidth: props.widest, opacity: look().opacity}}
            panActivation={
              touchFirst && props.onSwipe && !picking()
                ? {activeOffsetX: SWIPE, failOffsetY: SWIPE}
                : undefined
            }
            onPanEnd={
              touchFirst && props.onSwipe
                ? e => picking() || props.onSwipe?.(e.velocity.x < 0 ? 1 : -1)
                : undefined
            }
          >
            <RubyLine
              words={words()}
              size={size()}
              color={subtitleColor(look().color)}
              bold={look().bold}
              font={SubtitleStyle.face(look().font, props.language)}
              ground={groundFor(look().color)}
              outline={sizes().outline}
              background={look().background}
              chosen={openedIn(props.text)}
              onWords={open}
              onHover={hover}
              onPicking={picking.set}
            />
          </View>
        </If>
      </If>
    </View>
  );
}
