// What the learning pack draws over a video: a dark glass card and the
// small labels in it. They stay dark and the same under every skin, as the
// player's own overlays do (lib/ui/learning/learning_style.dart).
import {type JSX, Text, View} from 'nsh';
import {tint} from './colors';
import {space, type} from './tokens';

/** The colours that mean something under every skin: a word being learnt,
 * a word above the learner's level, and a word the learner has not met
 * (fixed roles of the theme). */
export const WORD_COLORS = {
  get learning(): string {
    return tint('learn');
  },
  get hard(): string {
    return tint('word-hard');
  },
  get unknown(): string {
    return tint('word-unknown');
  },
  get known(): string {
    return tint('word-known');
  },
};

/** The words' colour on the card, and its quieter one. */
export const cardInk = () => tint('on-glass');
export const cardQuiet = () => tint('on-glass', 0.66);

/** A rounded dark pane that holds [children], for laying over a picture. */
export function GlassCard(props: {
  width?: number;
  maxHeight?: number;
  children?: JSX.Element;
}) {
  return (
    <View
      role="dialog"
      style={{
        width: props.width,
        maxHeight: props.maxHeight,
        borderRadius: 16,
        borderWidth: 1,
        borderColor: tint('on-video', 0.14),
        backgroundColor: tint('glass', 0.94),
        boxShadow: `0 12px 32px ${tint('shadow', 0.45)}`,
        overflow: 'hidden',
      }}
    >
      {props.children}
    </View>
  );
}

/** A small rounded label in [color], on a faint wash of it: a word's state
 * or level. */
export function StateChip(props: {label: string; color: string}) {
  return (
    <View
      style={{
        paddingHorizontal: space.sm,
        paddingVertical: 2,
        borderRadius: 12,
        borderWidth: 1,
        borderColor: `${props.color.slice(0, 7)}59`,
        backgroundColor: `${props.color.slice(0, 7)}1f`,
      }}
    >
      <Text
        style={{
          color: props.color,
          fontSize: type.caption - 1,
          fontWeight: '600',
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}
