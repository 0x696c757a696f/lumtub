// The four grades of a review (lib/ui/learning/review_page.dart
// `_GradeButtons`), each with how long the card then stays away.
import {fontScale, Text, View} from 'nsh';
import {type BookCard, Reviews} from 'lumtub-native';
import {touchFirst} from '../app/form';
import {tr} from '../app/l10n';
import {intervalLabel} from '../app/learning-study';
import {tv} from '../app/tv';
import {Button, type Ground, Icon, KeyCap, space, tint, type} from '../ui';

/** The grades in the order of their keys, 1 to 4. */
const GRADES = ['Forgot', 'Hard', 'Remembered', 'Easy'] as const;
/** The grade a TV's remote starts on, Remembered. */
const FIRST = 2;
/** Text larger than this has the grades one under the other. */
const STACKED_FROM = 1.35;
/** A grade's height beside the others, and in a row of its own. */
const HEIGHT = {beside: 56, row: 52};

/** The grades side by side, or [stacked] in rows; without their intervals
 * while [quiet]. */
export function GradeButtons(props: {
  card: BookCard;
  quiet: boolean;
  ground: Ground;
  stacked?: boolean;
  /** Gives the caller the focus of Remembered on a TV. */
  main: (focus: () => void) => void;
  onGrade: (grade: number) => void;
}) {
  const intervals = () => Reviews.preview(props.card.key);
  const stacked = () => props.stacked || fontScale() > STACKED_FROM;
  const after = (i: number) => intervalLabel(intervals()[i] ?? 0);
  const interval = (i: number) => (
    <View
      accessible={false}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        justifyContent: 'center',
        gap: space.xs,
      }}
    >
      <Icon name="clock" size={13} color={props.ground.quiet} />
      <Text style={{color: props.ground.quiet, fontSize: type.caption}}>
        {after(i)}
      </Text>
    </View>
  );
  const grade = (i: number) => (
    <Button
      label={tr(GRADES[i])}
      accessibilityLabel={
        props.quiet ? tr(GRADES[i]) : `${tr(GRADES[i])}, ${after(i)}`
      }
      hue={props.ground.grades[i]}
      variant={props.ground.other}
      height={stacked() ? HEIGHT.row : HEIGHT.beside}
      wide={stacked()}
      focus={i === FIRST ? props.main : undefined}
      glyph={() => (
        <View
          accessible={false}
          style={{
            width: 8,
            height: 8,
            borderRadius: 4,
            backgroundColor: tint(props.ground.grades[i]),
          }}
        />
      )}
      end={tone => {
        if (stacked()) return props.quiet ? null : interval(i);
        if (touchFirst || tv()) return null;
        return <KeyCap label={String(i + 1)} tone={tone} />;
      }}
      onPress={() => props.onGrade(i + 1)}
    />
  );
  return (
    <View style={{flexDirection: stacked() ? 'column' : 'row', gap: space.sm}}>
      <Each of={GRADES}>
        {(_, i) => (
          <View style={{flex: stacked() ? undefined : 1, gap: space.xs}}>
            {grade(i())}
            <If when={!stacked() && !props.quiet}>{interval(i())}</If>
          </View>
        )}
      </Each>
    </View>
  );
}
