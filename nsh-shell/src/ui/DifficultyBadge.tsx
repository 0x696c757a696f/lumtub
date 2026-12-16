import {Text, View} from 'nsh';
import {VideoWords} from 'lumtub-native';
import {tr} from '../app/l10n';
import {learningState} from '../app/learning';
import {difficultyRevision} from '../app/learning-study';
import {learningMode} from '../app/preferences';

/** The label and colour of each difficulty, 0 easy to 4 too hard. */
const LEVELS: [string, string][] = [
  ['Easy', '#2E7D32'],
  ['Just right', '#1565C0'],
  ['Challenging', '#B26A00'],
  ['Difficult', '#E65100'],
  ['Too hard', '#B71C1C'],
];

/** How hard video [id] is for the learner, from the last time its
 * subtitles were read: shown with learning on and the pack unlocked
 * (`DifficultyBadge`). */
export function DifficultyBadge(props: {id: string}) {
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
            style={{
              position: 'absolute',
              left: 6,
              top: 6,
              borderRadius: 4,
              paddingHorizontal: 4,
              paddingVertical: 1,
              backgroundColor: color,
            }}
          >
            <Text style={{color: '#ffffff', fontSize: 12, fontWeight: '600'}}>
              {tr(label)}
            </Text>
          </View>
        );
      }}
    </If>
  );
}
