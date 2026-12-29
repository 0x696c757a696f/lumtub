import {Text, View} from 'nsh';
import {VideoWords} from 'lumtub-native';
import {tr} from '../app/l10n';
import {learningState} from '../app/learning';
import {difficultyRevision} from '../app/learning-study';
import {learningMode} from '../app/preferences';
import {type ColorRole, tint} from './colors';
import {rests, tip} from './Tip';
import {type} from './tokens';

/** The label and colour of each difficulty, 0 easy to 4 too hard. */
const LEVELS: [string, ColorRole][] = [
  ['Easy', 'difficulty-easy'],
  ['Just right', 'difficulty-right'],
  ['Challenging', 'difficulty-challenging'],
  ['Difficult', 'difficulty-difficult'],
  ['Too hard', 'difficulty-hard'],
];

/** How hard video [id] is for the learner, from the last time its
 * subtitles were read: shown with learning on and the pack unlocked
 * (`DifficultyBadge`). */
export function DifficultyBadge(props: {
  id: string;
  below?: boolean;
  /** How far in from the picture's corner. */
  inset?: number;
}) {
  const known = () => {
    difficultyRevision();
    return learningMode() && learningState().unlocked
      ? VideoWords.knownOf(props.id)
      : null;
  };
  return (
    <If when={known()}>
      {share => {
        const [label, color] = LEVELS[VideoWords.band(share())];
        return (
          <View
            accessibilityLabel={`${tr(label)}, ${Math.floor(share() * 100)} % ${tr('of what is said you know')}`}
            tooltip={tip(
              `${Math.floor(share() * 100)} % ${tr('of what is said you know')}`,
            )}
            onMouseEnter={rests}
            style={{
              position: 'absolute',
              left: props.inset ?? 6,
              // Under the members badge, where there is one.
              top: props.below ? 34 : (props.inset ?? 6),
              borderRadius: 4,
              paddingHorizontal: 4,
              paddingVertical: 1,
              backgroundColor: tint(color),
            }}
          >
            <Text
              style={{
                color: tint('difficulty-foreground'),
                fontSize: type.caption,
                fontWeight: '600',
              }}
            >
              {tr(label)}
            </Text>
          </View>
        );
      }}
    </If>
  );
}
