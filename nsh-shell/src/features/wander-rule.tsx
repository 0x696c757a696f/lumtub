import {Scroll, signal, Text, View} from 'nsh';
import {Wander, type WanderRule} from 'lumtub-native';
import {tr} from '../app/l10n';
import {
  dismiss,
  Button,
  Chips,
  Icon,
  Modal,
  OnOff,
  space,
  Tap,
  type,
  ValueSlider,
} from '../ui';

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

/** A kind of video and how likely it is, as a slider and its words. */
function Weight(props: {
  label: string;
  help: string;
  value: number;
  max: number;
  onChange: (value: number) => void;
}) {
  return (
    <View style={{gap: space.xs}}>
      <View style={{flexDirection: 'row', alignItems: 'center'}}>
        <Text class="text-foreground" style={{flex: 1, fontSize: type.body}}>
          {props.label}
        </Text>
        <Text
          class="text-foreground"
          style={{fontSize: type.body, fontVariant: ['tabular-nums']}}
        >
          {String(props.value)}
        </Text>
      </View>
      <View style={{flexDirection: 'row'}}>
        <ValueSlider
          label={props.label}
          value={props.value}
          min={0}
          max={props.max}
          step={1}
          onChange={props.onChange}
          onChangeEnd={props.onChange}
        />
      </View>
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {props.help}
      </Text>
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
      <Scroll style={{maxHeight: 440}} contentStyle={{gap: space.md}}>
        <View role="radiogroup" style={{gap: space.xs}}>
          <Each of={MODES}>
            {kind => (
              <Tap
                label={modeLabel(kind())}
                selected={mode() === kind()}
                onPress={() => mode.set(kind())}
              >
                <View
                  class={`border rounded-(--radius) ${mode() === kind() ? 'bg-card border-primary' : 'border-border'}`}
                  style={{
                    flexDirection: 'row',
                    alignItems: 'center',
                    gap: space.sm,
                    padding: space.sm,
                  }}
                >
                  <Icon
                    name={mode() === kind() ? 'checkCircle' : 'circle'}
                    size={18}
                    fill={mode() === kind()}
                    tone={mode() === kind() ? 'primary' : 'muted-foreground'}
                  />
                  <View style={{flex: 1, gap: space.xs}}>
                    <Text
                      class="text-foreground"
                      style={{fontSize: type.body, fontWeight: '600'}}
                    >
                      {modeLabel(kind())}
                    </Text>
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.caption}}
                    >
                      {modeText(kind())}
                    </Text>
                  </View>
                </View>
              </Tap>
            )}
          </Each>
        </View>
        <If when={mode() === 'free'}>
          <View style={{gap: space.sm}}>
            <Text
              class="text-foreground"
              style={{fontSize: type.body, fontWeight: '600'}}
            >
              {tr('Balance, in this order:')}
            </Text>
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
        <Text
          class="text-foreground"
          style={{fontSize: type.body, fontWeight: '600'}}
        >
          {tr('Popularity')}
        </Text>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {tr(
            'How likely each kind is at every pick. Equal weights pick as if there were none; 0 leaves a kind out.',
          )}
        </Text>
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
            style={{fontSize: type.caption}}
          >
            {tr('At least one kind needs a weight above 0.')}
          </Text>
        </If>
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}
        >
          <View style={{flex: 1, gap: space.xs}}>
            <Text class="text-foreground" style={{fontSize: type.body}}>
              {tr('Only from before generative AI')}
            </Text>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption}}
            >
              {tr(
                'Only videos published before 30 November 2022, when ChatGPT came out. Live cameras are not affected.',
              )}
            </Text>
          </View>
          <OnOff
            label={tr('Only from before generative AI')}
            checked={beforeAi()}
            onChange={beforeAi.set}
          />
        </View>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {tr(
            'Videos Wander showed lately wait while others are left, so a wander rarely repeats. Only their IDs are kept, on this device.',
          )}
        </Text>
        <View style={{alignItems: 'flex-start'}}>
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
          class="bg-card border border-border rounded-(--radius)"
          style={{padding: space.md}}
        >
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr(
              'Picks use your system’s secure random numbers, on this device. Nothing you watched and no paid placement change the chances; view counts count only through the weights above.',
            )}
          </Text>
        </View>
      </Scroll>
    </Modal>
  );
}
