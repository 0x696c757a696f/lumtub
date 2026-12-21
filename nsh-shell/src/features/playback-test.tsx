import {Clipboard, platform, signal, Text, View} from 'nsh';
import {appVersion} from '../app/updates';
import {Diagnostics, type PlaybackSample} from 'lumtub-native';
import {tr, trMessage} from '../app/l10n';
import {playing} from '../app/nav';
import {Button, confirm, Icon, Spinner, space, type} from '../ui';
import {SettingRow} from './settings';

/** How long each codec plays, in seconds. */
const SECONDS = 15;
/** The codecs tried, in order. */
const CODECS = ['h264', 'vp9', 'av1'];
const NAMES: Record<string, string> = {h264: 'H.264', vp9: 'VP9', av1: 'AV1'};

/** What a sample measured, as a line (`_report`'s). */
function measured(s: PlaybackSample): string {
  return [
    s.picture,
    trMessage(s.decoder),
    `CPU ${s.cpuPercent == null ? '?' : s.cpuPercent.toFixed(0)}%`,
    `${s.memoryMb ?? '?'} MB`,
    tr('{0} dropped', s.dropped ?? 0),
  ].join(' · ');
}

/** The playback test (`_DiagnosticsDialog._test`): the test video played as
 * H.264, VP9 and AV1 for a while on a player that shows and plays nothing,
 * with the processor, memory and dropped frames each time. */
export function PlaybackTestRow() {
  const open = signal(false);
  const testing = signal<string | undefined>(undefined);
  const samples = signal<PlaybackSample[]>([]);
  const start = async () => {
    const sure = await confirm(
      tr('Playback test'),
      tr(
        'The video playing now stops. A test video then plays muted as H.264, VP9 and AV1 for about 20 seconds each, kept out of your history.',
      ),
      tr('Start'),
      false,
    );
    if (!sure) return;
    playing.set(undefined);
    samples.set([]);
    testing.set('');
    try {
      for (const codec of CODECS) {
        testing.set(NAMES[codec]);
        const sample = await Diagnostics.playback(codec, SECONDS);
        samples.set([...samples(), sample]);
      }
    } finally {
      testing.set(undefined);
    }
  };
  const report = () =>
    [
      `Lumtub ${appVersion()} · ${platform.os}`,
      '',
      tr('Playback test'),
      ...samples().map(
        s => `${s.codec}: ${s.error === '' ? measured(s) : trMessage(s.error)}`,
      ),
    ].join('\n');
  return (
    <View>
      <SettingRow
        icon="speedometer"
        title={tr('Playback test')}
        subtitle={tr(
          'Plays a test video as H.264, VP9 and AV1 and measures processor use, memory, dropped frames and the decoder used',
        )}
        onPress={() => open.set(!open())}
      >
        <Icon
          name={open() ? 'caretUp' : 'caretDown'}
          size={16}
          tone="muted-foreground"
        />
      </SettingRow>
      <If when={open()}>
        <View
          style={{
            paddingHorizontal: space.lg,
            paddingBottom: space.md,
            gap: space.sm,
          }}
        >
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr(
              'Processor use counts Lumtub and libmpv together, as a share of one core.',
            )}
          </Text>
          <View style={{flexDirection: 'row', gap: space.sm}}>
            <Button
              label={
                testing() === undefined
                  ? tr('Start')
                  : tr('Testing {0}…', testing() ?? '')
              }
              disabled={testing() !== undefined}
              onPress={() => void start()}
            />
            <Button
              label={tr('Copy results')}
              icon="copy"
              disabled={samples().length === 0}
              onPress={() => void Clipboard.writeText(report())}
            />
          </View>
          <If when={testing() !== undefined}>
            <Spinner label={tr('Testing {0}…', testing() ?? '')} />
          </If>
          <Each of={samples()}>
            {s => (
              <View style={{flexDirection: 'row', gap: space.md}}>
                <Icon
                  name={s().error === '' ? 'checkCircle' : 'warningCircle'}
                  size={18}
                  tone={s().error === '' ? 'primary' : 'muted-foreground'}
                />
                <View style={{flexShrink: 1}}>
                  <Text class="text-foreground" style={{fontSize: type.body}}>
                    {s().codec}
                  </Text>
                  <Text
                    class="text-muted-foreground select-text"
                    style={{fontSize: type.caption}}
                  >
                    {s().error === '' ? measured(s()) : trMessage(s().error)}
                  </Text>
                </View>
              </View>
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}
