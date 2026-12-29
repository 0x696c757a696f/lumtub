// The AI's explanation of one subtitle line: its parts in cards under
// headings, and the slim rail of their icons beside it on a wide panel
// (lib/ui/learning/line_explanation.dart `_ExplanationBody`).
import {type JSX, signal, Text, View} from 'nsh';
import {grown, textGrowth} from '../app/form';
import {tr} from '../app/l10n';
import {tv} from '../app/tv';
import {Button} from './Button';
import {tint} from './colors';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {inkOf} from './Panel';
import {space, type} from './tokens';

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

/** The parts of an explanation that have a heading, in the order shown. */
export type ExplanationPart =
  | 'parts'
  | 'grammar'
  | 'why'
  | 'alternatives'
  | 'mistakes'
  | 'words';

const PARTS: {part: ExplanationPart; icon: IconName; title: string}[] = [
  {part: 'parts', icon: 'puzzlePiece', title: 'Its parts'},
  {part: 'grammar', icon: 'textAa', title: 'How it is built'},
  {part: 'why', icon: 'chatCenteredText', title: 'Why it is said this way'},
  {
    part: 'alternatives',
    icon: 'arrowsLeftRight',
    title: 'Other ways to say it',
  },
  {part: 'mistakes', icon: 'warningCircle', title: 'Common mistakes'},
  {part: 'words', icon: 'bookOpenText', title: 'Words to learn'},
];

/** The headings of the parts, for the answer as text. */
export const explanationHeadings = () => PARTS.map(p => tr(p.title));

/** The parts [answer] has; none when it is plain text. */
const given = (answer: Explanation) =>
  answer.text ? [] : PARTS.filter(p => answer[p.part].length > 0);

/** A part's heading stands beside it from this width on. */
const HEADING_BESIDE = 500;
const HEADING_WIDTH = 120;
/** Tiles stand two to a row from this width on. */
const TWO_TILES = 420;
/** The mark before a point of the grammar, and a part's number. */
const DOT = 5;
const NUMBER = 24;
/** The line at the start of the reason. */
const REASON_LINE = 3;

const bodySize = () => (tv() ? type.title : type.body);
const body = () =>
  ({
    fontSize: bodySize(),
    lineHeight: Math.round(bodySize() * 1.6),
    userSelect: 'text',
  }) as const;
const quiet = {
  fontSize: type.caption,
  lineHeight: type.caption * 1.5,
  userSelect: 'text',
} as const;

/** A card in the panel. */
function Tile(props: {width?: number; children: JSX.Element}) {
  return (
    <View
      class="bg-low border border-border rounded-(--radius-lg)"
      style={{width: props.width, padding: space.md}}
    >
      {props.children}
    </View>
  );
}

/** A small neutral label: a part's role, a word's class or level. */
function Tag(props: {label: string}) {
  return (
    <View
      class="border border-border"
      style={{
        backgroundColor: tint('foreground', 0.06),
        borderRadius: 4,
        paddingHorizontal: space.xs + 2,
        paddingVertical: 1,
      }}
    >
      <Text
        class="text-muted-foreground"
        style={{fontSize: type.small, fontWeight: '600'}}
      >
        {props.label}
      </Text>
    </View>
  );
}

/** A part under its heading, which stands beside it where [wide]. */
function Section(props: {
  icon: IconName;
  title: string;
  wide: boolean;
  onPlace: (y: number) => void;
  children: JSX.Element;
}) {
  const heading = () => (
    <View
      style={{flexDirection: 'row', alignItems: 'flex-start', gap: space.sm}}
    >
      <Icon name={props.icon} size={18} />
      <Text
        role="header"
        class={props.wide ? 'text-muted-foreground' : 'text-foreground'}
        style={{fontSize: type.body, fontWeight: '700', flexShrink: 1}}
      >
        {tr(props.title)}
      </Text>
    </View>
  );
  return (
    <View
      class="border-t border-border"
      onLayout={e => props.onPlace(e.bounds.origin.y)}
      style={{
        flexDirection: props.wide ? 'row' : 'column',
        gap: props.wide ? space.md : space.sm,
        paddingVertical: space.md,
      }}
    >
      <If when={props.wide} else={heading()}>
        <View
          class="bg-low rounded-(--radius)"
          style={{
            width: HEADING_WIDTH,
            alignSelf: 'flex-start',
            paddingHorizontal: space.sm,
            paddingVertical: space.xs,
          }}
        >
          {heading()}
        </View>
      </If>
      <View style={{flex: props.wide ? 1 : undefined, gap: space.sm}}>
        {props.children}
      </View>
    </View>
  );
}

/** One way of saying something in a mistake: [wrong], struck through, or
 * the right one. */
function Way(props: {text: string; wrong?: boolean}) {
  return (
    <View
      style={{flexDirection: 'row', alignItems: 'flex-start', gap: space.sm}}
    >
      <Icon
        name={props.wrong ? 'x' : 'check'}
        size={16}
        color={props.wrong ? tint('destructive') : inkOf('learning')}
      />
      <Text
        accessibilityLabel={`${props.wrong ? tr('Wrong') : tr('Right')}: ${props.text}`}
        class={props.wrong ? 'text-muted-foreground' : 'text-foreground'}
        style={{
          flex: 1,
          fontSize: type.body,
          fontWeight: '600',
          userSelect: 'text',
          textDecorationLine: props.wrong ? 'line-through' : 'none',
        }}
      >
        {props.text}
      </Text>
    </View>
  );
}

function Note(props: {text: string}) {
  return (
    <If when={props.text}>
      <Text class="text-muted-foreground" style={quiet}>
        {props.text}
      </Text>
    </If>
  );
}

/** Words done and what they lead to: an icon and its word in green. */
export function DoneMark(props: {label: string}) {
  return (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}>
      <Icon name="check" size={16} color={inkOf('learning')} />
      <Text
        style={{
          color: inkOf('learning'),
          fontSize: type.body,
          fontWeight: '500',
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}

/** The explanation's parts that were given; with [onAdd], each word to
 * learn can be put in the vocabulary book. */
export function LineExplanation(props: {
  explanation: Explanation;
  /** The words put there already. */
  added?: string[];
  onAdd?: (word: Explanation['words'][number]) => void;
  /** A word's CEFR level, "" without one. */
  levelOf?: (word: string) => string;
  /** Where a part starts, from the explanation's top. */
  onPlace?: (part: ExplanationPart, y: number) => void;
}) {
  const e = () => props.explanation;
  const width = signal(0);
  const wide = () => width() >= grown(HEADING_BESIDE);
  /** The width of the tiles beside a heading, or under it. */
  const tiles = () => width() - (wide() ? HEADING_WIDTH + space.md : 0);
  const tile = () =>
    tiles() >= grown(TWO_TILES)
      ? Math.floor((tiles() - space.sm) / 2)
      : undefined;
  /** Whether a word's button stands under it: beside large text it would
   * leave the word no room. */
  const under = () => textGrowth() > 1.35;
  const contents: Record<ExplanationPart, () => JSX.Element> = {
    parts: () => (
      <Each of={e().parts}>
        {(p, i) => (
          <Tile>
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'flex-start',
                gap: space.md,
              }}
            >
              <View
                accessible={false}
                class="border border-border"
                style={{
                  width: NUMBER,
                  height: NUMBER,
                  borderRadius: NUMBER / 2,
                  alignItems: 'center',
                  justifyContent: 'center',
                }}
              >
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.small, fontWeight: '700'}}
                >
                  {i() + 1}
                </Text>
              </View>
              <View style={{flex: 1, gap: 2}}>
                <View
                  style={{
                    flexDirection: 'row',
                    flexWrap: 'wrap',
                    alignItems: 'center',
                    columnGap: space.sm,
                    rowGap: 2,
                  }}
                >
                  <Text
                    class="text-foreground select-text"
                    style={{fontSize: type.title, fontWeight: '700'}}
                  >
                    {p().text}
                  </Text>
                  <If when={p().role}>
                    <Tag label={p().role} />
                  </If>
                </View>
                <If when={p().meaning}>
                  <Text
                    class="text-foreground select-text"
                    style={{fontSize: type.body}}
                  >
                    {p().meaning}
                  </Text>
                </If>
                <Note text={p().note} />
              </View>
            </View>
          </Tile>
        )}
      </Each>
    ),
    grammar: () => (
      <Each of={e().grammar}>
        {g => (
          <View
            style={{
              flexDirection: 'row',
              alignItems: 'flex-start',
              gap: space.sm,
            }}
          >
            <View
              accessible={false}
              class="bg-muted-foreground"
              style={{
                width: DOT,
                height: DOT,
                borderRadius: DOT / 2,
                marginTop: (body().lineHeight - DOT) / 2,
              }}
            />
            <Text class="text-foreground" style={{...body(), flex: 1}}>
              {g()}
            </Text>
          </View>
        )}
      </Each>
    ),
    why: () => (
      <View
        class="bg-low rounded-(--radius)"
        style={{
          padding: space.md,
          borderStartWidth: REASON_LINE,
          borderColor: tint('primary'),
        }}
      >
        <Text class="text-foreground" style={body()}>
          {e().why}
        </Text>
      </View>
    ),
    alternatives: () => (
      <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
        <Each of={e().alternatives}>
          {a => (
            <Tile width={tile() ?? tiles()}>
              <Text
                class="text-foreground select-text"
                style={{fontSize: bodySize(), fontWeight: '600'}}
              >
                {a().text}
              </Text>
              <Note text={a().note} />
            </Tile>
          )}
        </Each>
      </View>
    ),
    mistakes: () => (
      <Each of={e().mistakes}>
        {m => (
          <Tile>
            <View style={{gap: space.xs}}>
              <If when={m().wrong}>
                <Way text={m().wrong} wrong />
              </If>
              <If when={m().right}>
                <Way text={m().right} />
              </If>
              <Note text={m().note} />
            </View>
          </Tile>
        )}
      </Each>
    ),
    words: () => (
      <Each of={e().words}>
        {w => (
          <Tile>
            <View
              style={{
                flexDirection: under() ? 'column' : 'row',
                alignItems: under() ? 'flex-start' : 'center',
                gap: space.sm,
              }}
            >
              <View style={{flex: under() ? undefined : 1, gap: 2}}>
                <View
                  style={{
                    flexDirection: 'row',
                    flexWrap: 'wrap',
                    alignItems: 'center',
                    columnGap: space.sm,
                    rowGap: 2,
                  }}
                >
                  <Text
                    class="text-foreground select-text"
                    style={{fontSize: type.body, fontWeight: '700'}}
                  >
                    {w().word}
                  </Text>
                  <Note text={w().reading} />
                  <Each
                    of={[w().pos, props.levelOf?.(w().word) ?? ''].filter(
                      Boolean,
                    )}
                  >
                    {label => <Tag label={label()} />}
                  </Each>
                </View>
                <Note text={w().meaning} />
              </View>
              <If when={props.onAdd}>
                <If
                  when={!props.added?.includes(w().word)}
                  else={<DoneMark label={tr('Added')} />}
                >
                  <Button
                    label={tr('Vocabulary book')}
                    accessibilityLabel={`${tr('Vocabulary book')}: ${w().word}`}
                    icon="plus"
                    size="sm"
                    variant="quiet"
                    onPress={() => props.onAdd?.(w())}
                  />
                </If>
              </If>
            </View>
          </Tile>
        )}
      </Each>
    ),
  };
  return (
    <View onLayout={l => width.set(l.bounds.size.width)}>
      <If when={e().text || e().meaning}>
        {text => (
          <Text
            class="text-foreground"
            style={{...body(), paddingBottom: space.md}}
          >
            {text()}
          </Text>
        )}
      </If>
      <Each of={given(e())} key={p => p.part}>
        {p => (
          <Section
            icon={p().icon}
            title={p().title}
            wide={wide()}
            onPlace={y => props.onPlace?.(p().part, y)}
          >
            {contents[p().part]()}
          </Section>
        )}
      </Each>
    </View>
  );
}

/** A slim column of the parts' icons, each named by its tooltip, that
 * goes to the part; none for an answer with fewer than two. */
export function ExplanationRail(props: {
  explanation: Explanation;
  onPick: (part: ExplanationPart) => void;
}) {
  return (
    <If when={given(props.explanation).length > 1}>
      <View style={{width: 48, paddingTop: space.sm, alignItems: 'center'}}>
        <Each of={given(props.explanation)} key={p => p.part}>
          {p => (
            <Button
              label={tr(p().title)}
              icon={p().icon}
              iconOnly
              variant="ghost"
              onPress={() => props.onPick(p().part)}
            />
          )}
        </Each>
      </View>
    </If>
  );
}
