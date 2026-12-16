// What the learning pack draws over a video: a dark glass card and the
// small labels in it. They stay dark and the same under every skin, as the
// player's own overlays do (lib/ui/learning/learning_style.dart).
import {type JSX, Text, View} from 'nsh';
import {space, type} from './tokens';

/** The colours that mean something under every skin: a word being learnt,
 * a word above the learner's level, and a word the learner has not met. */
export const WORD_COLORS = {
  learning: '#5ee0a0',
  hard: '#ffc23d',
  unknown: '#9fb3c8',
  known: '#cbd5e1',
} as const;

/** The words' colour on the card, and its quieter one. */
export const CARD_INK = '#f4f4f5';
export const CARD_QUIET = 'rgba(244, 244, 245, 0.66)';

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
        borderColor: 'rgba(255, 255, 255, 0.14)',
        backgroundColor: 'rgba(22, 22, 26, 0.94)',
        boxShadow: '0 12px 32px rgba(0, 0, 0, 0.45)',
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
        borderColor: `${props.color}59`,
        backgroundColor: `${props.color}1f`,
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
