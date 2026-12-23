// The AI's explanation of one subtitle line, as parts under headings
// (lib/ui/learning/line_explanation.dart).
import {type JSX, Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {Button} from './Button';
import {cardInk, cardQuiet} from './GlassCard';
import {space, type} from './tokens';
import {tint} from './colors';

/** What `WordCards.explain` answers, read from its JSON. */
export interface Explanation {
  translation: string;
  meaning: string;
  parts: {text: string; role: string; meaning: string; note: string}[];
  grammar: string[];
  why: string;
  alternatives: {text: string; note: string}[];
  mistakes: {wrong: string; right: string; note: string}[];
  words: {word: string; reading: string; meaning: string; pos: string}[];
  /** The model's words when it wrote no parts. */
  text: string;
}

const NONE: Explanation = {
  translation: '',
  meaning: '',
  parts: [],
  grammar: [],
  why: '',
  alternatives: [],
  mistakes: [],
  words: [],
  text: '',
};

/** [json] as an explanation; the model's reply as it stands when it is not one. */
export function explanationOf(json: string): Explanation {
  try {
    return {...NONE, ...(JSON.parse(json) as Partial<Explanation>)};
  } catch {
    return {...NONE, text: json};
  }
}

function Part(props: {title: string; children: JSX.Element}) {
  return (
    <View style={{gap: space.xs}}>
      <Text
        style={{color: cardQuiet(), fontSize: type.caption, fontWeight: '600'}}
      >
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}

const body = {
  color: cardInk(),
  fontSize: type.body,
  userSelect: 'text',
} as const;
const quiet = {
  color: cardQuiet(),
  fontSize: type.caption,
  userSelect: 'text',
} as const;

/** The explanation's parts that were given; with [onAdd], each word to
 * learn can be put in the vocabulary book. */
export function LineExplanation(props: {
  explanation: Explanation;
  /** The words put there already. */
  added?: string[];
  onAdd?: (word: Explanation['words'][number]) => void;
}) {
  const e = () => props.explanation;
  return (
    <View style={{gap: space.md}}>
      <If when={e().translation}>
        <Text style={{...body, fontWeight: '600'}}>{e().translation}</Text>
      </If>
      <If when={e().meaning}>
        <Text style={body}>{e().meaning}</Text>
      </If>
      <If when={e().text}>
        <Text style={body}>{e().text}</Text>
      </If>
      <If when={e().parts.length > 0}>
        <Part title={tr('Its parts')}>
          <Each of={e().parts}>
            {p => (
              <Text style={body}>
                <Text style={{fontWeight: '600'}}>{p().text}</Text>
                {[p().role, p().meaning, p().note]
                  .filter(Boolean)
                  .join(' · ')
                  .replace(/^/, '  ')}
              </Text>
            )}
          </Each>
        </Part>
      </If>
      <If when={e().grammar.length > 0}>
        <Part title={tr('How it is built')}>
          <Each of={e().grammar}>{g => <Text style={body}>{g()}</Text>}</Each>
        </Part>
      </If>
      <If when={e().why}>
        <Part title={tr('Why it is said this way')}>
          <Text style={body}>{e().why}</Text>
        </Part>
      </If>
      <If when={e().alternatives.length > 0}>
        <Part title={tr('Other ways to say it')}>
          <Each of={e().alternatives}>
            {a => (
              <View>
                <Text style={body}>{a().text}</Text>
                <If when={a().note}>
                  <Text style={quiet}>{a().note}</Text>
                </If>
              </View>
            )}
          </Each>
        </Part>
      </If>
      <If when={e().mistakes.length > 0}>
        <Part title={tr('Common mistakes')}>
          <Each of={e().mistakes}>
            {m => (
              <View>
                <If when={m().wrong || m().right}>
                  <Text style={body}>
                    <Text
                      style={{
                        color: tint('word-wrong'),
                        textDecorationLine: 'line-through',
                      }}
                    >
                      {m().wrong}
                    </Text>
                    {m().wrong && m().right ? '  ' : ''}
                    <Text style={{color: tint('learn')}}>{m().right}</Text>
                  </Text>
                </If>
                <If when={m().note}>
                  <Text style={quiet}>{m().note}</Text>
                </If>
              </View>
            )}
          </Each>
        </Part>
      </If>
      <If when={e().words.length > 0}>
        <Part title={tr('Words to learn')}>
          <Each of={e().words}>
            {w => (
              <View
                style={{
                  flexDirection: 'row',
                  flexWrap: 'wrap',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  gap: space.sm,
                }}
              >
                <Text style={{...body, flexShrink: 1}}>
                  <Text style={{fontWeight: '600'}}>{w().word}</Text>
                  {[w().reading, w().pos, w().meaning]
                    .filter(Boolean)
                    .join(' · ')
                    .replace(/^/, '  ')}
                </Text>
                <If when={props.onAdd}>
                  <If
                    when={!props.added?.includes(w().word)}
                    else={<Text style={quiet}>{tr('Added')}</Text>}
                  >
                    <Button
                      label={tr('Vocabulary book')}
                      accessibilityLabel={`${tr('Vocabulary book')}: ${w().word}`}
                      icon="plus"
                      size="sm"
                      onPress={() => props.onAdd?.(w())}
                    />
                  </If>
                </If>
              </View>
            )}
          </Each>
        </Part>
      </If>
    </View>
  );
}
