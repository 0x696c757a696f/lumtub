// Settings › Speed settings (lib/ui/pages/settings_subpages.dart
// `openPlaySpeed`): the default speed and the list the player's menu shows.
import {signal, Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {
  addSpeed,
  defaultSpeed,
  removeSpeed,
  resetSpeeds,
  speeds,
  useDefaultSpeed,
} from '../app/preferences';
import {say} from '../app/say';
import {tv} from '../app/tv';
import {
  Button,
  confirm,
  dismiss,
  Icon,
  Modal,
  Prompt,
  space,
  type,
} from '../ui';
import {emptyEntry, type Entry, tipEntry} from './setting-section';
import {PlainRow} from './setting-tiles';

const label = (speed: number) => `${Number(speed.toFixed(2))}x`;

/** What to do with [speed] (`_speedSheet`): make it the default one, or take
 * it off the list. */
function SpeedDialog(props: {speed: number; onDone: () => void}) {
  const choice = (
    icon: 'checkCircle' | 'trash',
    title: string,
    change: (speed: number) => void,
    disabled?: boolean,
  ) => (
    <PlainRow
      leading={<Icon name={icon} size={24} tone="muted-foreground" />}
      title={title}
      disabled={disabled}
      onPress={() =>
        dismiss(() => {
          const {speed, onDone} = props;
          onDone();
          change(speed);
        })
      }
    />
  );
  return (
    <Modal open rows title={label(props.speed)} onClose={props.onDone}>
      {choice('checkCircle', tr('Set as default speed'), useDefaultSpeed)}
      {choice(
        'trash',
        tr('Delete this item'),
        removeSpeed,
        speeds().length === 1 || props.speed === defaultSpeed(),
      )}
    </Modal>
  );
}

/** The list's name, and Add. */
function SpeedHeading() {
  const adding = signal(false);
  const add = (text?: string) => {
    adding.set(false);
    const value = text?.trim();
    if (value && !addSpeed(Number(value)))
      say(tr('Speed must be between 0.1 and 5'));
  };
  return (
    <>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          minHeight: 41,
          paddingStart: space.lg,
          paddingEnd: space.sm,
        }}
      >
        <Text
          role="header"
          class="text-foreground"
          style={{
            flex: 1,
            fontSize: type.title,
            lineHeight: 24,
            fontWeight: '600',
          }}
        >
          {tr('Speed list')}
        </Text>
        <Button
          label={tr('Add')}
          variant="ghost"
          onPress={() => adding.set(true)}
        />
      </View>
      <If when={adding()}>
        <Prompt
          title={tr('Add speed')}
          label={tr('Custom speed')}
          labelled
          decimal
          confirm={tr('Confirm')}
          plain
          help={() => tr('Between 0.1 and 5')}
          onDone={add}
        />
      </If>
    </>
  );
}

/** A button for each speed, the default one filled with the accent. */
function SpeedButtons() {
  /** The speed whose choices are asked, 0 for none. */
  const chosen = signal(0);
  return (
    <>
      <View
        style={{
          // One line stands in the middle, more start at its start.
          alignItems: 'center',
          // A TV's list keeps to one line beside the side menu.
          paddingHorizontal: tv() ? space.sm : space.lg,
          paddingTop: space.md,
          paddingBottom: space.lg,
        }}
      >
        <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
          <Each of={speeds()} key={speed => String(speed)}>
            {speed => (
              <Button
                label={label(speed())}
                variant={speed() === defaultSpeed() ? 'primary' : 'tonal'}
                onPress={() => chosen.set(speed())}
              />
            )}
          </Each>
        </View>
      </View>
      <If when={chosen()}>
        {speed => <SpeedDialog speed={speed()} onDone={() => chosen.set(0)} />}
      </If>
    </>
  );
}

export function speedEntries(): Entry[] {
  return [
    emptyEntry(
      tr(
        'Tap the buttons below to set the default (preferred) speed or delete it',
      ),
    ),
    {
      title: tr('Default speed'),
      row: () => (
        <PlainRow
          title={tr('Default speed')}
          subtitle={label(defaultSpeed())}
        />
      ),
    },
    {title: tr('Speed list'), row: () => <SpeedHeading />},
    {title: '', id: 'speeds', row: () => <SpeedButtons />},
    tipEntry(() =>
      tr("The speed menu in the player's bottom bar uses this list."),
    ),
  ];
}

/** The page's Reset, in its heading. */
export function SpeedReset() {
  const reset = async () => {
    const sure = await confirm(
      tr('Reset speed?'),
      tr(
        'Restores the default speed list and sets the default speed back to 1x.',
      ),
      tr('Reset'),
      false,
    );
    if (sure) resetSpeeds();
  };
  return (
    <Button label={tr('Reset')} variant="ghost" onPress={() => void reset()} />
  );
}
