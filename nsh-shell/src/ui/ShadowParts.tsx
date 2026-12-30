// A line as the video says it and as the learner said it, and how close
// the take came (lib/ui/learning/shadow_parts.dart).
import {signal, Text, View} from 'nsh';
import type {ShadowShape} from 'lumtub-native';
import {tr} from '../app/l10n';
import {tv} from '../app/tv';
import {type Ground, StateChip} from './GlassCard';
import {Icon} from './Icon';
import {Meter} from './Panel';
import {space, type} from './tokens';

/** The height of a wave, in points; larger on a TV. */
const WAVE = {other: 44, tv: 52};
/** How thick the melody line is, in points. */
const STROKE = 1.6;

const PARTS = ['pitch', 'rhythm', 'length'] as const;
type Part = (typeof PARTS)[number];

/** What the core says of a part of the take, and how closely it fits. */
const noteOf = (shape: ShadowShape, part: Part) =>
  ({
    pitch: {note: shape.notePitch, fit: shape.pitch},
    rhythm: {note: shape.noteRhythm, fit: shape.rhythm},
    length: {note: shape.noteLength, fit: shape.speed},
  })[part];

/** Loudness as bars mirrored about the middle, and the pitch over them as a
 * line, broken where nothing is voiced, ±12 semitones from the speaker's median filling the height. */
function ShadowWave(props: {
  peaks: number[];
  pitch: (number | null)[];
  color: string;
  line: string;
}) {
  const width = signal(0);
  const tall = () => (tv() ? WAVE.tv : WAVE.other);
  const y = (pitch: number) =>
    tall() / 2 - Math.max(-1, Math.min(1, pitch / 12)) * tall() * 0.45;
  /** Each pair of neighbouring voiced points, as a turned bar. */
  const strokes = () => {
    const step = width() / props.peaks.length;
    return props.pitch.flatMap((pitch, i) => {
      const next = props.pitch[i + 1];
      if (step <= 0 || pitch === null || next === null || next === undefined)
        return [];
      const rise = y(next) - y(pitch);
      const long = Math.hypot(step, rise);
      return {
        left: (i + 1) * step - long / 2,
        top: (y(pitch) + y(next)) / 2 - STROKE / 2,
        width: long,
        turn: Math.atan2(rise, step),
      };
    });
  };
  return (
    <View
      accessible={false}
      onLayout={e => width.set(e.bounds.size.width)}
      style={{height: tall(), flexDirection: 'row', alignItems: 'center'}}
    >
      <Each of={props.peaks}>
        {peak => (
          <View
            style={{
              flex: 1,
              height: Math.max(1, peak() * tall() * 0.95),
              marginHorizontal: 0.5,
              borderRadius: 2,
              backgroundColor: props.color,
            }}
          />
        )}
      </Each>
      <Each of={strokes()}>
        {stroke => (
          <View
            style={{
              position: 'absolute',
              left: stroke().left,
              top: stroke().top,
              width: stroke().width,
              height: STROKE,
              borderRadius: STROKE / 2,
              backgroundColor: props.line,
              transform: [{rotate: `${stroke().turn}rad`}],
            }}
          />
        )}
      </Each>
    </View>
  );
}

/** What to work on after a take, in words with a bar for how closely it
 * fits and a tick when it is close. */
function ShadowNote(props: {
  part: Part;
  note: string;
  fit: number;
  ground: Ground;
}) {
  const close = () => props.note === 'close';
  const accent = () => (close() ? props.ground.learning : props.ground.hard);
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
      <Text style={{flex: 1, color: props.ground.ink, fontSize: type.caption}}>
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
export function ShadowVerdict(props: {shape: ShadowShape; ground: Ground}) {
  const verdict = () =>
    props.shape.incomplete || props.shape.score < 0
      ? {label: tr('Can’t judge'), color: props.ground.quiet}
      : props.shape.score >= 80
        ? {label: tr('Very close'), color: props.ground.learning}
        : props.shape.score >= 55
          ? {label: tr('Fairly close'), color: props.ground.hard}
          : {label: tr('Keep practising'), color: props.ground.quiet};
  return <StateChip label={verdict().label} color={verdict().color} />;
}

/** The line as the video says it and, once recorded, the learner's take
 * under it with what to work on. */
export function ShadowShapes(props: {shape: ShadowShape; ground: Ground}) {
  return (
    <>
      <ShadowWave
        peaks={props.shape.original}
        pitch={props.shape.originalPitch}
        color={props.ground.wash(0.35)}
        line={props.ground.wash(0.85)}
      />
      <If when={props.shape.take.length > 0}>
        <Text style={{color: props.ground.quiet, fontSize: type.caption}}>
          {tr('Your take')}
        </Text>
        <ShadowWave
          peaks={props.shape.take}
          pitch={props.shape.takePitch}
          color={`${props.ground.own.slice(0, 7)}59`}
          line={props.ground.own}
        />
        <If
          when={!props.shape.incomplete}
          else={
            <Text style={{color: props.ground.hard, fontSize: type.caption}}>
              {tr(
                'Can’t compare this take reliably: too much of the line is missing or too quiet. Record it again.',
              )}
            </Text>
          }
        >
          <Each of={PARTS}>
            {part => (
              <If when={noteOf(props.shape, part()).note}>
                {note => (
                  <ShadowNote
                    part={part()}
                    note={note()}
                    fit={noteOf(props.shape, part()).fit}
                    ground={props.ground}
                  />
                )}
              </If>
            )}
          </Each>
        </If>
      </If>
    </>
  );
}
