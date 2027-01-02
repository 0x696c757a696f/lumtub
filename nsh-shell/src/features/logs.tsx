// Logs (lib/ui/pages/settings_subpages.dart `_LogsPage`): Lumtub's own log,
// the newest first, by how much it matters.
import {
  Clipboard,
  computed,
  List,
  openUrl,
  platform,
  resource,
  signal,
  Text,
  View,
} from 'nsh';
import {FileDialog} from 'nsh/desktop';
import {type LogRecord, Logs} from 'lumtub-native';
import {touchFirst} from '../app/form';
import {tr, trFileMessage} from '../app/l10n';
import {scrollKeys} from '../app/page-scroll';
import {saveExport} from '../app/save-export';
import {say} from '../app/say';
import {
  ChipMenu,
  Chips,
  confirm,
  LineMenuItem,
  PageBar,
  space,
  type,
  smoothWheel,
} from '../ui';

const ISSUES = 'https://github.com/0x696c757a696f/lumtub/issues/new/choose';

/** How much is shown, each with what matters more. */
const LEVELS = [
  ['debug', 'All'],
  ['info', 'Info and above'],
  ['warn', 'Warnings and above'],
  ['error', 'Errors only'],
] as const;

const TONES: Record<string, string> = {
  error: 'text-destructive',
  warn: 'text-primary',
  debug: 'text-muted-foreground',
};

/** How tall a record of one line is, before it is measured. */
const RECORD = 50;

/** Saves the logs as a text file (`_export`): as other exports on phones,
 * the save dialog on desktops, the download folder where that cannot
 * open. */
async function exportLog(): Promise<void> {
  try {
    if (touchFirst) {
      const name = await saveExport(await Logs.exportToShare());
      if (name) say(`${tr('Log exported')}\n${name}`);
      return;
    }
    const path = await FileDialog.saveFile({
      fileName: Logs.exportName(),
      filters: [{name: 'TXT', extensions: ['txt']}],
      title: tr('Export log'),
    }).catch(() => undefined);
    if (path === null) return;
    const saved = await (path ? Logs.exportTo(path) : Logs.export());
    say(`${tr('Log exported')}\n${saved}`);
  } catch (error) {
    say(tr('Export failed: {0}', trFileMessage(error)));
  }
}

async function copyLog(): Promise<void> {
  await Clipboard.writeText(await Logs.read());
  say(tr('Copied'));
}

function Record(props: {record: LogRecord; last: boolean}) {
  return (
    <View
      class={props.last ? '' : 'border-b border-border'}
      style={{
        paddingVertical: space.sm,
        marginHorizontal: space.lg,
      }}
    >
      <If when={props.record.time}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, lineHeight: 17}}
        >
          {props.record.time}
        </Text>
      </If>
      <Text
        class={`select-text ${TONES[props.record.level] ?? 'text-foreground'}`}
        style={{
          fontSize: type.caption,
          lineHeight: 16,
          fontFamily: 'monospace',
        }}
      >
        {props.record.text}
      </Text>
    </View>
  );
}

export function LogsPage() {
  const level = signal('debug');
  /** Read again as it goes up. */
  const cleared = signal(0);
  const read = resource(
    () => [level(), cleared()] as const,
    ([least]) => Logs.records(least),
  );
  // The records before stay on screen while others are read.
  let before: LogRecord[] | undefined;
  const records = computed(() => (before = read() ?? before));
  const clear = async () => {
    const sure = await confirm(
      tr('Clear logs?'),
      tr('Deletes Lumtub logs saved on this device.'),
      tr('Clear all'),
    );
    if (!sure) return;
    Logs.clear();
    cleared.set(cleared() + 1);
    say(tr('Cleared'));
  };
  return (
    <View style={{flex: 1}}>
      <PageBar
        title={tr('Logs')}
        trailing={
          <ChipMenu label={tr('More')} icon="dotsThreeVertical" iconOnly onBar>
            <LineMenuItem
              label={tr('Copy log')}
              onSelect={() => void copyLog()}
            />
            <LineMenuItem
              label={tr('Export log')}
              onSelect={() => void exportLog()}
            />
            <LineMenuItem
              label={tr('Bug reports')}
              onSelect={() => void openUrl(ISSUES)}
            />
            <If when={!touchFirst && platform.os !== 'web'}>
              <LineMenuItem
                label={tr('Open log folder')}
                onSelect={() => void Logs.reveal()}
              />
            </If>
            <LineMenuItem
              label={tr('Clear logs')}
              onSelect={() => void clear()}
            />
          </ChipMenu>
        }
      />
      <View style={{paddingHorizontal: space.lg, paddingVertical: space.xs}}>
        <Chips
          items={[...LEVELS]}
          label={([, name]) => tr(name)}
          selected={([id]) => id === level()}
          onPick={([id]) => level.set(id)}
        />
      </View>
      <If
        when={records()?.length !== 0}
        else={
          <View
            style={{flex: 1, alignItems: 'center', justifyContent: 'center'}}
          >
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.body, lineHeight: 20}}
            >
              {tr('No logs yet')}
            </Text>
          </View>
        }
      >
        <List
          smoothWheel={smoothWheel()}
          each={records() ?? []}
          keyExtractor={record => String(record.id)}
          estimatedItemSize={RECORD}
          style={{flex: 1}}
          contentStyle={{paddingTop: space.sm, paddingBottom: 40}}
          {...scrollKeys()}
        >
          {(record, index) => (
            <Record
              record={record()}
              last={index() === (records()?.length ?? 0) - 1}
            />
          )}
        </List>
      </If>
    </View>
  );
}
