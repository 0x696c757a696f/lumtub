// A line as the video says it and as the learner said it, and how close
// the take came (lib/ui/learning/shadow_parts.dart).
import {Text, View} from 'nsh';
import type {ShadowShape} from 'lumtub-native';
import {tr} from '../app/l10n';
import {cardInk, cardQuiet, StateChip, WORD_COLORS} from './GlassCard';
import {Icon} from './Icon';
import {Meter} from './Panel';
import {space, type} from './tokens';

/** The height of a wave, in points. */
const WAVE = 44;
/** The pitch's dots, in points. */
const DOT = 3;

/** Loudness as bars mirrored about the middle, and the pitch over them as
 * dots, ±12 semitones from the speaker's median filling the height. */
export function ShadowWave(props: {
  peaks: number[];
  pitch: (number | null)[];
  color: string;
  line: string;
}) {
  const place = (i: number) =>
    `${((i + 0.5) / props.peaks.length) * 100}%` as const;
  return (
    <View
      accessible={false}
      style={{height: WAVE, flexDirection: 'row', alignItems: 'center'}}
    >
      <Each of={props.peaks}>
        {peak => (
          <View
            style={{
              flex: 1,
              height: Math.max(1, peak() * WAVE * 0.95),
              marginHorizontal: 0.5,
              borderRadius: 2,
              backgroundColor: props.color,
            }}
          />
        )}
      </Each>
      <Each of={props.pitch}>
        {(pitch, i) => (
          <If when={pitch() !== null}>
            <View
              style={{
                position: 'absolute',
                left: place(i()),
                top:
                  WAVE / 2 -
                  Math.max(-1, Math.min(1, pitch()! / 12)) * WAVE * 0.45 -
                  DOT / 2,
                width: DOT,
                height: DOT,
                borderRadius: DOT / 2,
                backgroundColor: props.line,
              }}
            />
          </If>
        )}
      </Each>
    </View>
  );
}

/** What to work on after a take, in words with a bar for how closely it
 * fits and a tick when it is close. */
export function ShadowNote(props: {
  part: 'pitch' | 'rhythm' | 'length';
  note: string;
  fit: number;
}) {
  const close = () => props.note === 'close';
  const accent = () => (close() ? WORD_COLORS.learning : WORD_COLORS.hard);
  const text = () => {
    const {part, note} = props;
    if (part === 'pitch')
      return note === 'close'
        ? tr('Pitch: close to the original')
        : note === 'flat'
          ? tr('Pitch: flatter than the original; let it rise and fall more')
          : note === 'wide'
            ? tr('Pitch: swings more than the original')
            : tr('Pitch: the melody goes another way');
    if (part === 'rhythm') {
      return note === 'close'
        ? tr('Rhythm: in step with the original')
        : note === 'rushed early'
          ? tr('Rhythm: ahead of the original in the first half')
          : note === 'dragged early'
            ? tr('Rhythm: behind the original in the first half')
            : note === 'rushed late'
              ? tr('Rhythm: ahead of the original in the second half')
              : tr('Rhythm: behind the original in the second half');
    }
    return note === 'slow'
      ? tr('Length: noticeably slower than the original')
      : note === 'fast'
        ? tr('Length: noticeably faster than the original')
        : tr('Length: about as long as the original');
  };
  return (
    <View
      accessible
      accessibilityLabel={text()}
      style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
    >
      <If
        when={close()}
        else={
          <View
            style={{
              width: 8,
              height: 8,
              margin: 3,
              borderRadius: 4,
              backgroundColor: accent(),
            }}
          />
        }
      >
        <Icon name="check" size={14} color={accent()} />
      </If>
      <Text style={{flex: 1, color: cardInk(), fontSize: type.caption}}>
        {text()}
      </Text>
      <If when={props.fit >= 0}>
        <View style={{width: 52}}>
          <Meter value={props.fit / 100} color={accent()} height={4} />
        </View>
      </If>
    </View>
  );
}

/** The take in one of three words, not a number. */
export function ShadowVerdict(props: {shape: ShadowShape}) {
  const verdict = () =>
    props.shape.incomplete || props.shape.score < 0
      ? {label: tr('Can’t judge'), color: cardQuiet()}
      : props.shape.score >= 80
        ? {label: tr('Very close'), color: WORD_COLORS.learning}
        : props.shape.score >= 55
          ? {label: tr('Close'), color: WORD_COLORS.hard}
          : {label: tr('Keep practising'), color: cardQuiet()};
  return <StateChip label={verdict().label} color={verdict().color} />;
}
