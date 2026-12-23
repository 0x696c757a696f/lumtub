// A word of a subtitle line, opened (lib/ui/learning/word_card.dart): the
// word and where it stands for the learner, its dictionary entries and the
// things to do with it. Dark glass over the picture.
import {Scroll, signal, Text, View} from 'nsh';
import type {CardEntry, WordCard as Card} from 'lumtub-native';
import {tr, trn} from '../app/l10n';
import {Button} from './Button';
import {
  cardInk,
  cardQuiet,
  GlassCard,
  StateChip,
  WORD_COLORS,
} from './GlassCard';
import {Explanation, LineExplanation} from './LineExplanation';
import {OnOff} from './OnOff';
import {Spinner} from './Spinner';
import {display, space, type} from './tokens';
import {tint} from './colors';
import {felt} from '../app/haptics';

/** The meanings of an entry shown before "All meanings". */
const FEW = 3;
const SKY = () => tint('reading');

export interface WordCardProps {
  card: Card;
  width: number;
  maxHeight: number;
  /** The trial's note, or "" outside it. */
  note: string;
  /** The trial is near its end, which its note stands out for. */
  ending?: boolean;
  /** The line is of subtitles a machine heard, where a word may be wrong. */
  automatic?: boolean;
  /** Whether the pack's AI explanation can be asked for. */
  canExplain: boolean;
  /** The explanation: undefined before it is asked for, "busy" while it is. */
  explanation?: Explanation | 'busy';
  /** Why the explanation or the voice failed, or "". */
  problem: string;
  onClose: () => void;
  onKnown: () => void;
  onAdd: () => void;
  onSay: () => void;
  onHearLine: () => void;
  onExplain: (fresh: boolean) => void;
  /** The whole line kept as a card of its own: whether it is, and not to
   * review it; [onSaveLine] keeps it. Without them the line cannot be kept. */
  line?: {kept: boolean; reviewOff: boolean};
  onSaveLine?: () => void;
  onReviewOff?: (off: boolean) => void;
}

function EntryView(props: {entry: CardEntry; all: boolean; phrase?: boolean}) {
  const e = () => props.entry;
  const lines = () => (props.all ? e().lines : e().lines.slice(0, FEW));
  return (
    <View style={{gap: 2}}>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          alignItems: 'center',
          gap: space.sm,
        }}
      >
        <If when={props.phrase}>
          <StateChip label={tr('Phrase')} color={WORD_COLORS.unknown} />
        </If>
        <If when={e().title}>
          <Text
            style={{
              color: cardInk(),
              fontSize: type.body,
              fontWeight: '600',
              userSelect: 'text',
            }}
          >
            {e().title}
          </Text>
        </If>
        <If when={e().reading}>
          <Text style={{color: SKY(), fontSize: type.body, userSelect: 'text'}}>
            {e().reading}
          </Text>
        </If>
        <If when={e().stars > 0}>
          <Text style={{color: WORD_COLORS.hard, fontSize: type.caption}}>
            {'★'.repeat(e().stars)}
          </Text>
        </If>
        <Each of={e().tags.map(tag => ({tag}))}>
          {t => <StateChip label={t().tag} color={WORD_COLORS.unknown} />}
        </Each>
      </View>
      <If when={e().note}>
        <Text
          style={{
            color: cardQuiet(),
            fontSize: type.caption,
            userSelect: 'text',
          }}
        >
          {e().note}
        </Text>
      </If>
      <Each of={lines().map(line => ({line}))}>
        {l => (
          <Text
            style={{color: cardInk(), fontSize: type.body, userSelect: 'text'}}
          >
            {l().line}
          </Text>
        )}
      </Each>
      <If when={props.all}>
        <Each of={e().aside.map(line => ({line}))}>
          {l => (
            <Text
              style={{
                color: cardQuiet(),
                fontSize: type.caption,
                userSelect: 'text',
              }}
            >
              {l().line}
            </Text>
          )}
        </Each>
        <If when={e().forms}>
          <Text
            style={{
              color: cardQuiet(),
              fontSize: type.caption,
              userSelect: 'text',
            }}
          >
            {e().forms}
          </Text>
        </If>
      </If>
    </View>
  );
}

const STATUS = {
  known: {label: 'Known', role: 'known'},
  learning: {label: 'Being learnt', role: 'learning'},
  new: {label: 'New word', role: 'hard'},
} as const;

/** The card of one word. */
export function WordCard(props: WordCardProps) {
  const all = signal(false);
  const c = () => props.card;
  const status = () => STATUS[c().status as keyof typeof STATUS];
  const long = () =>
    [...c().entries, ...c().phrases].some(
      e => e.lines.length > FEW || e.aside.length > 0 || e.forms,
    );
  return (
    <GlassCard width={props.width} maxHeight={props.maxHeight}>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'flex-start',
          gap: space.sm,
          padding: space.lg,
          paddingBottom: space.sm,
        }}
      >
        <View style={{flex: 1, gap: 2}}>
          <If when={c().above}>
            <Text style={{color: SKY(), fontSize: type.body}}>{c().above}</Text>
          </If>
          <Text
            style={{
              color: cardInk(),
              fontSize: display.md,
              fontWeight: '700',
              userSelect: 'text',
            }}
          >
            {c().text}
          </Text>
          <View
            style={{
              flexDirection: 'row',
              flexWrap: 'wrap',
              gap: space.sm,
              marginTop: space.xs,
            }}
          >
            <If when={c().level}>
              <StateChip label={c().level} color={WORD_COLORS.hard} />
            </If>
            <If when={status()}>
              {s => (
                <StateChip
                  label={tr(s().label)}
                  color={WORD_COLORS[s().role]}
                />
              )}
            </If>
          </View>
        </View>
        <Button
          label={tr('Read aloud')}
          icon="speakerHigh"
          iconOnly
          variant="video"
          onPress={props.onSay}
        />
        <Button
          label={tr('Close')}
          icon="x"
          iconOnly
          variant="video"
          onPress={props.onClose}
        />
      </View>
      <Scroll
        style={{flexShrink: 1}}
        contentStyle={{
          paddingHorizontal: space.lg,
          paddingBottom: space.lg,
          gap: space.md,
        }}
      >
        <If when={c().formOf}>
          <Text style={{color: cardQuiet(), fontSize: type.body}}>
            {tr('A form of {0}', c().formOf)}
          </Text>
        </If>
        <If when={c().inflection}>
          <Text style={{color: cardQuiet(), fontSize: type.caption}}>
            {c().inflection}
          </Text>
        </If>
        <If
          when={c().entries.length > 0}
          else={
            <Text style={{color: cardQuiet(), fontSize: type.body}}>
              {tr('Not in the dictionary')}
            </Text>
          }
        >
          <Each of={c().entries}>
            {e => <EntryView entry={e()} all={all()} />}
          </Each>
        </If>
        <Each of={c().phrases}>
          {e => <EntryView entry={e()} all={all()} phrase />}
        </Each>
        <If when={c().parts.length > 0}>
          <View style={{gap: space.xs}}>
            <Each of={c().parts}>
              {e => <EntryView entry={e()} all={false} />}
            </Each>
          </View>
        </If>
        <If when={long()}>
          <Button
            label={all() ? tr('Fewer meanings') : tr('All meanings')}
            size="sm"
            variant="video"
            onPress={() => all.set(!all())}
          />
        </If>
        <If when={c().source}>
          <Text style={{color: cardQuiet(), fontSize: type.caption - 1}}>
            {c().source}
          </Text>
        </If>
        <If when={c().heard >= 2}>
          <Text style={{color: cardQuiet(), fontSize: type.caption}}>
            {trn(c().heard, 'Heard in {0} video', 'Heard in {0} videos')}
          </Text>
        </If>
        <If when={props.automatic}>
          <Text style={{color: cardQuiet(), fontSize: type.caption}}>
            {tr('Auto-generated subtitles: a word may be misheard')}
          </Text>
        </If>
        <If when={props.note}>
          <Text
            style={{
              color: props.ending ? WORD_COLORS.hard : cardQuiet(),
              fontSize: type.caption,
              fontWeight: props.ending ? '600' : '400',
            }}
          >
            {props.note}
          </Text>
        </If>
        <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
          <If when={c().status}>
            <Button
              label={c().marked ? tr('Known') : tr('Mark as known')}
              icon="check"
              size="sm"
              variant="video"
              active={c().marked}
              onPress={felt(props.onKnown)}
            />
          </If>
          <If when={c().canAdd}>
            <Button
              label={
                c().kept
                  ? tr('In vocabulary book')
                  : tr('Add to vocabulary book')
              }
              icon="bookmarkSimple"
              fill={c().kept}
              size="sm"
              variant={c().kept ? 'video' : 'primary'}
              disabled={c().kept}
              onPress={felt(props.onAdd)}
            />
          </If>
          <Button
            label={tr('Hear the line')}
            icon="speakerHigh"
            size="sm"
            variant="video"
            onPress={props.onHearLine}
          />
          <If when={props.canExplain}>
            <Button
              label={tr('Explain this line with AI')}
              icon="sparkle"
              size="sm"
              variant="video"
              busy={props.explanation === 'busy'}
              onPress={() => props.onExplain(false)}
            />
          </If>
        </View>
        <If when={props.problem}>
          <Text
            role="alert"
            style={{color: tint('word-wrong'), fontSize: type.caption}}
          >
            {props.problem}
          </Text>
        </If>
        <If when={props.explanation === 'busy'}>
          <View
            style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
          >
            <Spinner size={16} onPrimary />
            <Text style={{color: cardQuiet(), fontSize: type.body}}>
              {tr('Asking AI…')}
            </Text>
          </View>
        </If>
        <If
          when={
            props.explanation !== undefined &&
            props.explanation !== 'busy' &&
            props.explanation
          }
        >
          {e => (
            <View style={{gap: space.sm}}>
              <Text
                style={{
                  color: cardInk(),
                  fontSize: type.body,
                  fontWeight: '600',
                }}
              >
                {tr('AI explanation')}
              </Text>
              <LineExplanation explanation={e() as Explanation} />
              <View style={{flexDirection: 'row'}}>
                <Button
                  label={tr('Ask again')}
                  icon="arrowsClockwise"
                  size="sm"
                  variant="video"
                  onPress={() => props.onExplain(true)}
                />
              </View>
              <Text style={{color: cardQuiet(), fontSize: type.caption}}>
                {tr('Explained from this line and the lines around it')}
              </Text>
              <If when={props.line}>
                {line => (
                  <If
                    when={line().kept}
                    else={
                      <View style={{flexDirection: 'row'}}>
                        <Button
                          label={tr('Save this line')}
                          icon="plus"
                          size="sm"
                          variant="video"
                          onPress={felt(() => props.onSaveLine?.())}
                        />
                      </View>
                    }
                  >
                    <View
                      style={{
                        flexDirection: 'row',
                        alignItems: 'center',
                        flexWrap: 'wrap',
                        gap: space.md,
                      }}
                    >
                      <Text
                        style={{
                          color: WORD_COLORS.learning,
                          fontSize: type.body,
                          fontWeight: '600',
                        }}
                      >
                        {tr('Line saved')}
                      </Text>
                      <View
                        style={{
                          flexDirection: 'row',
                          alignItems: 'center',
                          gap: space.sm,
                        }}
                      >
                        <Text
                          style={{color: cardQuiet(), fontSize: type.caption}}
                        >
                          {tr("Save only, don't review")}
                        </Text>
                        <OnOff
                          label={tr("Save only, don't review")}
                          checked={line().reviewOff}
                          onChange={on => props.onReviewOff?.(on)}
                        />
                      </View>
                    </View>
                  </If>
                )}
              </If>
            </View>
          )}
        </If>
      </Scroll>
    </GlassCard>
  );
}
