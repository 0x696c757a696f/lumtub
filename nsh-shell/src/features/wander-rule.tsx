import {signal, Text, View} from 'nsh';
import {Wander, type WanderRule} from 'lumtub-native';
import {tr} from '../app/l10n';
import {
  dismiss,
  Button,
  Chips,
  Modal,
  RadioMark,
  space,
  type,
  ValueSlider,
} from '../ui';
import {PlainRow, PlainSwitch} from './setting-tiles';
import {Small} from './wander-page';

/** The room at each side of a rule's ring (Material's 40-point button). */
const RADIO_ROOM = 10;

/** The rules picks follow (lib/wander/wander_models.dart `WanderMode`). */
export const MODES = ['pure', 'diverse', 'free'];

/** What a mode is called. */
export function modeLabel(kind: string): string {
  switch (kind) {
    case 'pure':
      return tr('Pure chance');
    case 'free':
      return tr('Free wander');
    default:
      return tr('Diverse wander');
  }
}

/** What a mode does. */
export function modeText(kind: string): string {
  switch (kind) {
    case 'pure':
      return tr(
        'Every video is equally likely at every pick, and one may come again.',
      );
    case 'free':
      return tr(
        'Like Diverse wander, along the dimensions you choose, in your order. With none, every video is equally likely. Each video comes once per wander.',
      );
    default:
      return tr(
        'First a language, every language equally likely; then a topic within it; then a channel; then a video. Each video comes once per wander.',
      );
  }
}

/** What Diverse and Free wander can balance (`WanderDimension`). */
const DIMENSIONS: [string, string][] = [
  ['language', 'Language'],
  ['region', 'Region'],
  ['creator', 'Channel'],
  ['decade', 'Decade'],
  ['topic', 'Topic'],
  ['curator', 'Collection'],
  ['heat', 'Popularity'],
];

/** What a part of the panel is about. */
function Heading(props: {text: string}) {
  return (
    <Text
      role="header"
      class="text-foreground"
      style={{fontSize: type.body, lineHeight: 20, fontWeight: '600'}}
    >
      {props.text}
    </Text>
  );
}

/** A kind of video and how likely it is, as a slider and its words. */
function Weight(props: {
  label: string;
  help: string;
  value: number;
  max: number;
  onChange: (value: number) => void;
}) {
  return (
    <View style={{paddingBottom: space.sm}}>
      <View style={{flexDirection: 'row', alignItems: 'center'}}>
        <Text
          class="text-foreground"
          style={{flex: 1, fontSize: type.body, lineHeight: 20}}
        >
          {props.label}
        </Text>
        <Text
          class="text-foreground"
          style={{
            fontSize: type.body,
            lineHeight: 20,
            fontWeight: '600',
            fontVariant: ['tabular-nums'],
          }}
        >
          {String(props.value)}
        </Text>
      </View>
      <View style={{flexDirection: 'row'}}>
        <ValueSlider
          tight
          label={props.label}
          value={props.value}
          min={0}
          max={props.max}
          step={1}
          onChange={props.onChange}
          onChangeEnd={props.onChange}
        />
      </View>
      <Small text={props.help} />
    </View>
  );
}

/** One of the rules: its name and what it does, in a box. */
function Rule(props: {kind: string; on: boolean; onPick: () => void}) {
  return (
    <View
      class={`rounded-(--radius) border ${props.on ? 'border-muted-foreground bg-muted' : 'border-border'}`}
    >
      <PlainRow
        role="radio"
        pad={{start: space.lg, end: space.xl, y: space.sm}}
        look="loose"
        leading={
          <View style={{paddingHorizontal: RADIO_ROOM}}>
            <RadioMark on={props.on} />
          </View>
        }
        title={modeLabel(props.kind)}
        subtitle={modeText(props.kind)}
        checked={props.on}
        onPress={props.onPick}
      />
    </View>
  );
}

/** How the next video is picked (`_ModePanel`): the rule, what Free wander
 * balances, how likely each popularity is, and whether only videos from
 * before generative AI come. [onSaved] is called once the rule is kept. */
export function RulePanel(props: {
  rule: WanderRule;
  onClose: () => void;
  onSaved: () => void;
}) {
  const mode = signal(props.rule.mode);
  const balance = signal([...props.rule.balance]);
  const hot = signal(props.rule.hot);
  const cold = signal(props.rule.cold);
  const other = signal(props.rule.other);
  const beforeAi = signal(props.rule.beforeAi);
  const forgot = signal(false);
  const allZero = () => hot() === 0 && cold() === 0 && other() === 0;
  const save = () => {
    props.onClose();
    void Wander.setRule({
      mode: mode(),
      balance: balance(),
      hot: hot(),
      cold: cold(),
      other: other(),
      maxWeight: props.rule.maxWeight,
      beforeAi: beforeAi(),
    }).then(props.onSaved);
  };
  return (
    <Modal
      as="panel"
      open
      width={520}
      title={tr('How the next video is picked')}
      onClose={props.onClose}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(props.onClose)}
          />
          <Button
            label={tr('Use this rule')}
            variant="primary"
            disabled={allZero()}
            onPress={save}
          />
        </>
      }
    >
      <View>
        <View role="radiogroup" style={{gap: space.xs}}>
          <Each of={MODES}>
            {kind => (
              <Rule
                kind={kind()}
                on={mode() === kind()}
                onPick={() => mode.set(kind())}
              />
            )}
          </Each>
        </View>
        <If when={mode() === 'free'}>
          <View style={{gap: space.sm, paddingTop: space.lg}}>
            <Heading text={tr('Balance, in this order:')} />
            <Chips
              items={DIMENSIONS}
              label={([key, name]) =>
                balance().includes(key)
                  ? `${balance().indexOf(key) + 1}. ${tr(name)}`
                  : tr(name)
              }
              selected={([key]) => balance().includes(key)}
              onPick={([key]) =>
                balance.set(
                  balance().includes(key)
                    ? balance().filter(k => k !== key)
                    : [...balance(), key],
                )
              }
            />
          </View>
        </If>
        <View
          style={{
            gap: space.xs,
            paddingTop: space.lg + space.xs,
            paddingBottom: space.sm,
          }}
        >
          <Heading text={tr('Popularity')} />
          <Small
            text={tr(
              'How likely each kind is at every pick. Equal weights pick as if there were none; 0 leaves a kind out.',
            )}
          />
        </View>
        <Weight
          label={tr('Popular of all time')}
          help={tr(
            'Found by Wander’s own searches, sorted by views of all time: at least 100K views.',
          )}
          value={hot()}
          max={props.rule.maxWeight}
          onChange={hot.set}
        />
        <Weight
          label={tr('Little known')}
          help={tr(
            'Found by Wander’s own searches: 1K to 50K views, at least 4 minutes, a month old or more.',
          )}
          value={cold()}
          max={props.rule.maxWeight}
          onChange={cold.set}
        />
        <Weight
          label={tr('Everything else')}
          help={tr(
            'Videos people chose, new uploads of the channels they follow, and the live cameras and old videos Wander found.',
          )}
          value={other()}
          max={props.rule.maxWeight}
          onChange={other.set}
        />
        <If when={allZero()}>
          <Text
            role="alert"
            class="text-destructive"
            style={{fontSize: type.caption, lineHeight: 16}}
          >
            {tr('At least one kind needs a weight above 0.')}
          </Text>
        </If>
        <View style={{paddingVertical: space.sm}}>
          <PlainSwitch
            pad={{start: 0, end: space.xs, y: space.sm}}
            look="loose"
            title={tr('Only from before generative AI')}
            subtitle={tr(
              'Only videos published before 30 November 2022, when ChatGPT came out. Live cameras are not affected.',
            )}
            checked={beforeAi()}
            onChange={beforeAi.set}
          />
        </View>
        <Small
          text={tr(
            'Videos Wander showed lately wait while others are left, so a wander rarely repeats. Only their IDs are kept, on this device.',
          )}
        />
        <View style={{alignItems: 'flex-start', paddingBottom: space.lg}}>
          <Button
            label={
              forgot()
                ? tr('Every video may come again')
                : tr('Let shown videos come again')
            }
            variant="ghost"
            disabled={forgot()}
            onPress={() => {
              void Wander.forgetShown();
              forgot.set(true);
            }}
          />
        </View>
        <View
          class="bg-low border border-border rounded-(--radius)"
          style={{padding: space.md}}
        >
          <Small
            text={tr(
              'Picks use your system’s secure random numbers, on this device. Nothing you watched and no paid placement change the chances; view counts count only through the weights above.',
            )}
          />
        </View>
      </View>
    </Modal>
  );
}
