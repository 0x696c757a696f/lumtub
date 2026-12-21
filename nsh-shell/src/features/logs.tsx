import {Clipboard, openUrl, platform, Scroll, signal, Text, View} from 'nsh';
import {Logs} from 'lumtub-native';
import {pickSavePath} from 'nsh/desktop';
import {Share} from 'nsh-extra';
import {touchFirst} from '../app/form';
import {tr, trFileMessage} from '../app/l10n';
import {say} from '../app/say';
import {AlertDialog, Button, Chips, PageBar, space, type} from '../ui';

const LEVELS = ['ERROR', 'WARN', 'INFO', 'DEBUG'] as const;
type Shown = (typeof LEVELS)[number];

interface Entry {
  time: string;
  level: Shown;
  text: string;
}

/** The log's lines as entries: a line starting with a time begins one,
 * the lines after it (a panic's) belong to it (`_parseLog`). */
function entriesOf(raw: string): Entry[] {
  const out: Entry[] = [];
  for (const line of raw.split('\n')) {
    if (line === '') continue;
    const [time, level, ...rest] = line.split(' ');
    const at = Date.parse(time);
    const found = LEVELS.find(l => l === level);
    if (Number.isNaN(at) || !found) {
      const last = out.at(-1);
      if (last) last.text += `\n${line}`;
      continue;
    }
    out.push({
      time: new Date(at).toLocaleString(),
      level: found,
      text: rest.join(' ').trimStart(),
    });
  }
  return out;
}

/** 日志 (lib/ui/pages/settings_subpages.dart `_LogsPage`): Lumtub's log,
 * newest first, filtered by level, with copy, the folder and clear. */
export function LogsPage() {
  const text = signal<string | null>(null);
  const shown = signal<Shown>('DEBUG');
  const load = async () => text.set(await Logs.read());
  void load();
  const entries = () =>
    entriesOf(text() ?? '')
      .filter(e => LEVELS.indexOf(e.level) <= LEVELS.indexOf(shown()))
      .reverse();
  /** Saves the logs as a text file (`_export`): the share sheet on phones
   * (Save to Files and the rest), the save dialog on desktops, the
   * download folder where that cannot open. */
  const exportLog = async () => {
    try {
      if (platform.os === 'ios' || platform.os === 'android') {
        await Share.show({files: [await Logs.exportToShare()]});
        return;
      }
      const path = await pickSavePath({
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
  };
  const clear = async () => {
    const answer = await AlertDialog.show({
      title: tr('Clear logs?'),
      description: tr('Deletes Lumtub logs saved on this device.'),
      actions: [
        {id: 'cancel', label: tr('Cancel'), role: 'cancel'},
        {id: 'clear', label: tr('Clear all'), role: 'destructive'},
      ],
      closeOnEscape: true,
    });
    if (answer.action !== 'clear') return;
    Logs.clear();
    await load();
  };
  const tone = (level: Shown) =>
    level === 'ERROR'
      ? 'text-destructive'
      : level === 'WARN'
        ? 'text-primary'
        : level === 'DEBUG'
          ? 'text-muted-foreground'
          : 'text-foreground';
  return (
    <View style={{flex: 1}}>
      <PageBar
        title={tr('Logs')}
        trailing={
          <View style={{flexDirection: 'row', gap: space.xs}}>
            <Button
              label={tr('Copy log')}
              icon="copy"
              iconOnly
              variant="ghost"
              onPress={() => void Clipboard.writeText(text() ?? '')}
            />
            <Button
              label={tr('Export log')}
              icon="downloadSimple"
              iconOnly
              variant="ghost"
              onPress={() => void exportLog()}
            />
            <If when={!touchFirst && platform.os !== 'web'}>
              <Button
                label={tr('Open log folder')}
                icon="folderOpen"
                iconOnly
                variant="ghost"
                onPress={() => Logs.reveal()}
              />
            </If>
            <Button
              label={tr('Bug reports')}
              icon="bug"
              iconOnly
              variant="ghost"
              onPress={() =>
                void openUrl(
                  'https://github.com/0x696c757a696f/lumtub/issues/new/choose',
                )
              }
            />
            <Button
              label={tr('Clear logs')}
              icon="trash"
              iconOnly
              variant="ghost"
              onPress={() => void clear()}
            />
          </View>
        }
      />
      <View style={{paddingHorizontal: space.lg, paddingBottom: space.xs}}>
        <Chips
          items={['DEBUG', 'INFO', 'WARN', 'ERROR'] as Shown[]}
          label={level =>
            ({
              DEBUG: tr('All'),
              INFO: tr('Info and above'),
              WARN: tr('Warnings and above'),
              ERROR: tr('Errors only'),
            })[level]
          }
          selected={level => level === shown()}
          onPick={level => shown.set(level)}
        />
      </View>
      <If
        when={entries().length > 0}
        else={
          <Text
            class="text-muted-foreground"
            style={{padding: space.xl, textAlign: 'center'}}
          >
            {text() === null ? '' : tr('No logs yet')}
          </Text>
        }
      >
        <Scroll
          style={{flex: 1}}
          contentStyle={{
            paddingHorizontal: space.lg,
            paddingTop: space.sm,
            paddingBottom: 40,
          }}
        >
          <Each of={entries()}>
            {entry => (
              <View
                class="border-b border-border"
                style={{paddingVertical: space.sm, gap: 2}}
              >
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {entry().time}
                </Text>
                <Text class={tone(entry().level)} style={{fontSize: type.body}}>
                  {entry().text}
                </Text>
              </View>
            )}
          </Each>
        </Scroll>
      </If>
    </View>
  );
}
