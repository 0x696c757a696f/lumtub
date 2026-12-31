// A subtitle line as words, each with its reading above it
// (lib/ui/learning/ruby_line.dart `ChineseRubyLine`), over a picture or in a
// list; a press on a word opens its card, and a drag across several opens
// them as one phrase.
import {cleanup, signal, View, type ViewRef} from 'nsh';
import {Button as BaseButton} from 'nsh/base';
import type {WordView} from 'lumtub-native';
import {type Rect, rectOf} from '../app/stage';
import type {Ground} from './GlassCard';
import {tint} from './colors';
import {OutlinedText} from './OutlinedText';

export interface RubyLineProps {
  words: WordView[];
  /** The words' size in points; the readings take half of it. */
  size: number;
  /** The words' colour, weight and face. */
  color: string;
  bold: boolean;
  font?: string;
  /** What the line stands on, for the colours of a word's state. */
  ground: Ground;
  /** The outline round its letters, in points; without it the line is one of
   * a list, from its start, with the saved words marked. */
  outline?: number;
  /** A plate behind the line, instead of a shadow behind its letters. */
  background?: boolean;
  /** The words (first to last) whose card is open. */
  chosen?: {first: number; last: number};
  /** The words [first] to [last] were pressed, or dragged across; [anchor]
   * is where they are in the window. */
  onWords: (first: number, last: number, anchor?: Rect) => void;
  /** A held finger is dragging across the words, or let go. */
  onPicking?: (picking: boolean) => void;
  /** The pointer came onto the line or left it. */
  onHover?: (over: boolean) => void;
}

/** The box round [boxes]. */
function around(boxes: Rect[]): Rect | undefined {
  if (boxes.length === 0) return undefined;
  const x = Math.min(...boxes.map(b => b.x));
  const y = Math.min(...boxes.map(b => b.y));
  return {
    x,
    y,
    width: Math.max(...boxes.map(b => b.x + b.width)) - x,
    height: Math.max(...boxes.map(b => b.y + b.height)) - y,
  };
}

/** How long a press on a word lasts before a drag picks a phrase. */
const LONG_PRESS = 400;

const clamp = (value: number, least: number, most: number) =>
  Math.min(Math.max(value, least), most);

/** The height a reading takes, of its size, and that of the box it is drawn
 * in, which has room for what hangs under its letters. */
const READING = {line: 1.08, box: 1.3};

/** The line's height, of its size, in a list. */
const LISTED = 1.45;

/** Text between words wraps at its spaces: runs of words and the spaces
 * after them. */
const PIECES = /\S+\s*|\s+/g;

/** [text] between words as the pieces it wraps at; each its own object, as
 * two pieces may read alike. */
function pieces(text: string): {text: string}[] {
  return (text.replace(/\s*\n\s*/g, ' ').match(PIECES) ?? []).map(piece => ({
    text: piece,
  }));
}

/** A line of words with their readings, wrapping and centred. */
export function RubyLine(props: RubyLineProps) {
  const drag = signal<{from: number; to: number} | undefined>(undefined);
  const picked = (i: number) => {
    const range = drag()
      ? {
          first: Math.min(drag()!.from, drag()!.to),
          last: Math.max(drag()!.from, drag()!.to),
        }
      : props.chosen;
    return range !== undefined && i >= range.first && i <= range.last;
  };
  const places = new Map<number, ViewRef>();
  const choose = async (first: number, last: number) => {
    const boxes = await Promise.all(
      [...places]
        .filter(([i]) => i >= first && i <= last)
        .map(([, view]) => rectOf(view).catch(() => undefined)),
    );
    props.onWords(first, last, around(boxes.filter(box => box !== undefined)));
  };
  /** Where the words are, read when a finger is held on one: a touch that
   * moves does not enter the words it comes over. */
  let boxes: [number, Rect][] | undefined;
  /** The press lasted long enough to pick: it is then no tap. */
  let held = false;
  let waiting: ReturnType<typeof setTimeout> | undefined;
  /** Gives up a press or a pick without choosing. */
  const cancel = () => {
    clearTimeout(waiting);
    if (boxes) {
      boxes = undefined;
      props.onPicking?.(false);
    }
    drag.set(undefined);
  };
  cleanup(cancel);
  const press = (i: number) => {
    held = false;
    clearTimeout(waiting);
    waiting = setTimeout(() => void hold(i), LONG_PRESS);
    drag.set({from: i, to: i});
  };
  const hold = async (i: number) => {
    held = true;
    props.onPicking?.(true);
    drag.set({from: i, to: i});
    // Its own list: the finger may be gone before every box is read.
    const found: [number, Rect][] = [];
    boxes = found;
    for (const [at, view] of places) {
      const box = await rectOf(view).catch(() => undefined);
      if (box) found.push([at, box]);
    }
  };
  const moved = (e: {pageX: number; pageY: number}) => {
    // A finger that moves before the hold is a swipe.
    if (!boxes) clearTimeout(waiting);
    const d = drag();
    const over = boxes?.find(
      ([, b]) =>
        e.pageX >= b.x &&
        e.pageX <= b.x + b.width &&
        e.pageY >= b.y &&
        e.pageY <= b.y + b.height,
    );
    if (d && over) drag.set({from: d.from, to: over[0]});
  };
  const release = () => {
    clearTimeout(waiting);
    const d = drag();
    if (boxes) {
      boxes = undefined;
      props.onPicking?.(false);
      drag.set(undefined);
      if (d) void choose(Math.min(d.from, d.to), Math.max(d.from, d.to));
      return;
    }
    drag.set(undefined);
    if (d && d.from !== d.to)
      void choose(Math.min(d.from, d.to), Math.max(d.from, d.to));
  };
  const listed = () => props.outline === undefined;
  const flat = () => listed() || props.background;
  const ruby = () => Math.max(9, props.size * 0.5);
  /** The room beside word [i], next to what stands [by] places on: a
   * hair and the outline's, unless a space is there. */
  const beside = (i: number, by: 1 | -1) => {
    const next = props.words[i + by];
    if (next && !next.isWord && (by < 0 ? /\s$/ : /^\s/).test(next.text))
      return 0;
    const hair = props.words[i]?.language === 'ja' ? 0 : 1;
    return hair + (props.outline ?? 0) / 2;
  };
  /** The room inside the ground of a word learnt or picked. */
  const inside = (word: WordView, i: number) =>
    (word.learning ? clamp(props.size * 0.12, 2, 4) : 0) +
    (picked(i) ? clamp(props.size * 0.08, 1.5, 3) : 0);
  const base = () => ({
    fontSize: props.size,
    lineHeight: listed() ? props.size * LISTED : undefined,
    fontWeight: props.bold
      ? listed()
        ? ('600' as const)
        : ('700' as const)
      : ('400' as const),
    fontFamily: props.font || undefined,
    color: props.color,
  });
  /** How a word is underlined: dotted while it is new, plainly where it is
   * in the vocabulary book (told only in a list). */
  const underline = (word: WordView) => {
    if (word.learning) return undefined;
    if (word.unknown) return 'dotted' as const;
    return listed() && word.saved ? ('solid' as const) : undefined;
  };
  const readingGap = () =>
    clamp(props.size * 0.07, 1, 3) - ruby() * (READING.box - READING.line);
  /** The reading over [word]; [fitted] is kept within the word and half a
   * letter each side. */
  const reading = (word: WordView, fitted?: boolean) => {
    const size = () =>
      fitted
        ? Math.min(
            ruby(),
            ((word.text.length + 1) * props.size) /
              Math.max(1, word.reading?.length ?? 0),
          )
        : ruby();
    return (
      <OutlinedText
        outline={(props.outline ?? 0) / 2}
        flat={flat()}
        style={{
          ...base(),
          fontSize: size(),
          fontWeight: '500',
          opacity: 0.92,
          numberOfLines: 1,
          lineHeight: ruby() * READING.box,
          marginBottom: fitted ? 0 : readingGap(),
        }}
      >
        {word.reading ?? ''}
      </OutlinedText>
    );
  };
  return (
    <View
      onTouchMove={moved}
      onTouchEnd={release}
      onTouchCancel={cancel}
      onMouseEnter={() => props.onHover?.(true)}
      onMouseLeave={() => (cancel(), props.onHover?.(false))}
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        justifyContent: listed() ? 'flex-start' : 'center',
        alignItems: 'flex-end',
        rowGap: Math.max(2, props.size * 0.14),
        paddingHorizontal: props.background
          ? Math.max(8, props.size * 0.36)
          : 0,
        paddingVertical: props.background ? Math.max(2, props.size * 0.14) : 0,
        borderRadius: Math.max(8, props.size * 0.24),
        backgroundColor: props.background ? tint('video', 0.74) : 'transparent',
      }}
    >
      <Each of={props.words}>
        {(word, i) => (
          <If
            when={word().isWord}
            else={
              <Each of={pieces(word().text)}>
                {piece => (
                  <OutlinedText
                    outline={props.outline ?? 0}
                    flat={flat()}
                    style={base()}
                  >
                    {piece().text}
                  </OutlinedText>
                )}
              </Each>
            }
          >
            <BaseButton
              ref={(view: ViewRef) => places.set(i(), view)}
              accessibilityLabel={word().text}
              onPress={() => void (held || choose(i(), i()))}
              onPressDown={() => press(i())}
              onMouseEnter={() =>
                drag() && drag.set({from: drag()!.from, to: i()})
              }
              onMouseUp={release}
              class="hover:bg-on-video/15 focus-visible:ring-2 focus-visible:ring-ring"
              style={{
                alignItems: 'center',
                borderRadius: Math.max(3, props.size * 0.18),
                marginStart: beside(i(), -1),
                marginEnd: beside(i(), 1),
                paddingHorizontal: inside(word(), i()),
                opacity: word().hidden ? 0 : 1,
                borderWidth: picked(i()) ? 1.5 : 0,
                borderColor: tint('reading', 0.9),
                backgroundColor: picked(i())
                  ? tint('reading-fill', 0.36)
                  : word().learning
                    ? `${props.ground.learning.slice(0, 7)}24`
                    : 'transparent',
                borderBottomWidth: word().learning ? 1.5 : undefined,
                borderBottomColor: word().learning
                  ? `${props.ground.learning.slice(0, 7)}9e`
                  : undefined,
              }}
            >
              <If when={word().reading && !word().known}>
                <If when={word().language === 'ja'} else={reading(word())}>
                  {/* A Japanese reading does not widen its word: it reaches
                      half a letter past each side, else shrinks. */}
                  <View
                    style={{
                      alignSelf: 'stretch',
                      height: ruby() * READING.box,
                      marginBottom: readingGap(),
                    }}
                  >
                    <View
                      style={{
                        position: 'absolute',
                        left: -props.size / 2,
                        right: -props.size / 2,
                        top: 0,
                        alignItems: 'center',
                      }}
                    >
                      {reading(word(), true)}
                    </View>
                  </View>
                </If>
              </If>
              <OutlinedText
                outline={props.outline ?? 0}
                flat={flat()}
                style={{
                  ...base(),
                  color: word().learning
                    ? props.ground.learning
                    : word().hard
                      ? props.ground.hard
                      : props.color,
                  textDecorationLine: underline(word()) ? 'underline' : 'none',
                  textDecorationStyle: underline(word()),
                  textDecorationThickness: 1.8,
                }}
              >
                {word().text}
              </OutlinedText>
            </BaseButton>
          </If>
        )}
      </Each>
    </View>
  );
}
