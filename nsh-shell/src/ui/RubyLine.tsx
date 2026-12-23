// A subtitle line as words, each with its reading above it
// (lib/ui/learning/ruby_line.dart `ChineseRubyLine`); a press on a word
// opens its card, and a drag across several opens them as one phrase.
import {signal, View} from 'nsh';
import {Button as BaseButton} from 'nsh/base';
import type {WordView} from 'lumtub-native';
import {WORD_COLORS} from './GlassCard';
import {tint} from './colors';
import {OutlinedText} from './OutlinedText';

export interface RubyLineProps {
  words: WordView[];
  /** The words' size in points; the readings take half of it. */
  size: number;
  /** The words' colour, `#rrggbb`, and the subtitle style's weight and face. */
  color: string;
  bold: boolean;
  font: string;
  /** The outline round its letters, in points. */
  outline: number;
  /** A plate behind the line, instead of a shadow behind its letters. */
  background: boolean;
  /** The words (first to last) whose card is open. */
  chosen?: {first: number; last: number};
  onWord: (index: number) => void;
  /** The pointer was dragged from the word [first] to [last]. */
  onPhrase: (first: number, last: number) => void;
  /** The pointer came onto the line or left it. */
  onHover: (over: boolean) => void;
}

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
  const release = () => {
    const d = drag();
    drag.set(undefined);
    if (d && d.from !== d.to)
      props.onPhrase(Math.min(d.from, d.to), Math.max(d.from, d.to));
  };
  const ruby = () => Math.max(9, props.size * 0.5);
  const base = () => ({
    fontSize: props.size,
    fontWeight: props.bold ? ('700' as const) : ('400' as const),
    fontFamily: props.font || undefined,
    color: props.color,
  });
  return (
    <View
      onMouseEnter={() => props.onHover(true)}
      onMouseLeave={() => (drag.set(undefined), props.onHover(false))}
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        justifyContent: 'center',
        alignItems: 'flex-end',
        rowGap: Math.max(2, props.size * 0.14),
        paddingHorizontal: props.background
          ? Math.max(8, props.size * 0.36)
          : 0,
        paddingVertical: props.background ? Math.max(2, props.size * 0.14) : 0,
        borderRadius: Math.max(8, props.size * 0.24),
        backgroundColor: props.background ? tint('video', 0.62) : 'transparent',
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
                    outline={props.outline}
                    flat={props.background}
                    style={base()}
                  >
                    {piece().text}
                  </OutlinedText>
                )}
              </Each>
            }
          >
            <BaseButton
              accessibilityLabel={word().text}
              onPress={() => props.onWord(i())}
              onPressDown={() => drag.set({from: i(), to: i()})}
              onMouseEnter={() =>
                drag() && drag.set({from: drag()!.from, to: i()})
              }
              onMouseUp={release}
              class="hover:bg-on-video/15 focus-visible:ring-2 focus-visible:ring-ring"
              style={{
                alignItems: 'center',
                borderRadius: Math.max(3, props.size * 0.18),
                paddingHorizontal: Math.max(1, props.size * 0.04),
                opacity: word().hidden ? 0 : 1,
                borderWidth: picked(i()) ? 1.5 : 0,
                borderColor: tint('reading', 0.9),
                backgroundColor: picked(i())
                  ? tint('reading-fill', 0.36)
                  : word().learning
                    ? tint('learn', 0.14)
                    : 'transparent',
                borderBottomWidth: word().learning ? 1.5 : undefined,
                borderBottomColor: word().learning
                  ? tint('learn', 0.62)
                  : undefined,
              }}
            >
              <If when={word().reading && !word().known}>
                <OutlinedText
                  outline={props.outline / 2}
                  flat={props.background}
                  style={{
                    ...base(),
                    fontSize: ruby(),
                    fontWeight: '500',
                    opacity: 0.92,
                    lineHeight: ruby() * 1.1,
                  }}
                >
                  {word().reading ?? ''}
                </OutlinedText>
              </If>
              <OutlinedText
                outline={props.outline}
                flat={props.background}
                style={{
                  ...base(),
                  color: word().learning
                    ? WORD_COLORS.learning
                    : word().hard
                      ? WORD_COLORS.hard
                      : props.color,
                  textDecorationLine: word().unknown ? 'underline' : 'none',
                  textDecorationStyle: 'dotted',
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
