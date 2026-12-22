// The diagnostics dialog (lib/ui/diagnostics_dialog.dart): each kind of
// request tried on its own, and the playback test. The rows Network check
// and Playback test open it.
import {Clipboard, platform, Scroll, signal, Text, View} from 'nsh';
import {
  Diagnostics,
  type NetworkCheck,
  type PlaybackSample,
} from 'lumtub-native';
import {appVersion} from '../app/updates';
import {tr, trMessage} from '../app/l10n';
import {playing} from '../app/nav';
import {
  Button,
  confirm,
  dismiss,
  Icon,
  type IconName,
  Modal,
  space,
  type,
  ProgressBar,
} from '../ui';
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

/** Addresses with their last part hidden, for what is copied. */
const masked = (text: string) =>
  text.replace(
    /\b\d{1,3}(\.\d{1,3}){3}\b|\b[0-9a-f]{1,4}(:[0-9a-f]{0,4}){4,7}\b/gi,
    ip =>
      ip.includes('.')
        ? ip.replace(/\.\d+$/, '.x')
        : `${ip.split(':').slice(0, 4).join(':')}:…`,
  );

const state = (c: NetworkCheck) =>
  c.skipped ? '–' : c.ok ? 'OK' : tr('Failed');

/** One result: its mark, its name and what it says. */
function Result(props: {
  icon: IconName;
  tone: 'primary' | 'destructive' | 'muted-foreground';
  title: string;
  detail: string;
}) {
  return (
    <View style={{flexDirection: 'row', gap: space.md}}>
      <Icon name={props.icon} size={18} tone={props.tone} />
      <View style={{flexShrink: 1}}>
        <Text class="text-foreground" style={{fontSize: type.body}}>
          {props.title}
        </Text>
        <Text
          class="text-muted-foreground select-text"
          style={{fontSize: type.caption}}
        >
          {props.detail}
        </Text>
      </View>
    </View>
  );
}

/** A part of the dialog: its name, the button that runs it and its note. */
function Part(props: {
  title: string;
  action: string;
  busy: boolean;
  note: string;
  onRun: () => void;
}) {
  return (
    <View style={{gap: space.xs}}>
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        <Text
          role="header"
          class="text-foreground"
          style={{flex: 1, fontSize: type.body, fontWeight: '600'}}
        >
          {props.title}
        </Text>
        <Button
          label={props.action}
          variant="ghost"
          disabled={props.busy}
          onPress={props.onRun}
        />
      </View>
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {props.note}
      </Text>
    </View>
  );
}

/** `showDiagnostics`: opened for the playback test ([playback]), the
 * network is not checked until asked. */
function DiagnosticsDialog(props: {playback: boolean; onClose: () => void}) {
  const checking = signal(false);
  const checks = signal<NetworkCheck[]>([]);
  const testing = signal<string | undefined>(undefined);
  const samples = signal<PlaybackSample[]>([]);
  const check = async () => {
    if (checking()) return;
    checking.set(true);
    checks.set([]);
    try {
      checks.set(await Diagnostics.network());
    } finally {
      checking.set(false);
    }
  };
  if (!props.playback) void check();
  const test = async () => {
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
  const report = () => {
    const lines = [`Lumtub ${appVersion()} · ${platform.os}`];
    if (checks().length > 0)
      lines.push(
        '',
        tr('Network'),
        ...checks().map(
          c =>
            `${trMessage(c.name)}: ${state(c)}${c.ms == null ? '' : ` · ${c.ms} ms`}${c.route === '' ? '' : ` · ${trMessage(c.route)}`}${c.detail === '' ? '' : ` · ${masked(trMessage(c.detail))}`}`,
        ),
      );
    if (samples().length > 0)
      lines.push(
        '',
        tr('Playback test'),
        ...samples().map(
          s =>
            `${s.codec}: ${s.error === '' ? measured(s) : trMessage(s.error)}`,
        ),
      );
    return lines.join('\n');
  };
  return (
    <Modal
      open
      title={tr('Diagnostics')}
      width={560}
      onClose={props.onClose}
      actions={
        <>
          <Button
            label={tr('Copy results')}
            icon="copy"
            variant="ghost"
            onPress={() => void Clipboard.writeText(report())}
          />
          <Button
            label={tr('Close')}
            variant="ghost"
            onPress={() => dismiss(props.onClose)}
          />
        </>
      }
    >
      <Scroll style={{flexShrink: 1}} contentStyle={{gap: space.sm}}>
        <Part
          title={tr('Network')}
          action={checking() ? tr('Checking…') : tr('Check again')}
          busy={checking()}
          note={tr(
            'Each kind of request is tried on its own. The exit address is asked from Cloudflare; copied results hide its last part.',
          )}
          onRun={() => void check()}
        />
        <Each of={checks()}>
          {c => (
            <Result
              icon={
                c().skipped ? 'minus' : c().ok ? 'checkCircle' : 'warningCircle'
              }
              tone={
                c().skipped
                  ? 'muted-foreground'
                  : c().ok
                    ? 'primary'
                    : 'destructive'
              }
              title={`${trMessage(c().name)}${c().ms == null ? '' : `  ·  ${c().ms} ms`}`}
              detail={[c().route, c().detail]
                .filter(t => t !== '')
                .map(trMessage)
                .join('\n')}
            />
          )}
        </Each>
        <Part
          title={tr('Playback test')}
          action={
            testing() === undefined
              ? tr('Start')
              : tr('Testing {0}…', testing() ?? '')
          }
          busy={testing() !== undefined}
          note={tr(
            'Processor use counts Lumtub and libmpv together, as a share of one core.',
          )}
          onRun={() => void test()}
        />
        <If when={testing() !== undefined}>
          <ProgressBar
            value={0}
            indeterminate
            label={tr('Testing {0}…', testing() ?? '')}
          />
        </If>
        <Each of={samples()}>
          {s => (
            <Result
              icon={s().error === '' ? 'checkCircle' : 'warningCircle'}
              tone={s().error === '' ? 'primary' : 'muted-foreground'}
              title={s().codec}
              detail={s().error === '' ? measured(s()) : trMessage(s().error)}
            />
          )}
        </Each>
      </Scroll>
    </Modal>
  );
}

function DiagnosticsRow(props: {
  icon: IconName;
  title: string;
  subtitle: string;
  playback: boolean;
}) {
  const open = signal(false);
  return (
    <>
      <SettingRow
        icon={props.icon}
        title={props.title}
        subtitle={props.subtitle}
        onPress={() => open.set(true)}
      />
      <If when={open()}>
        <DiagnosticsDialog
          playback={props.playback}
          onClose={() => open.set(false)}
        />
      </If>
    </>
  );
}

export function PlaybackTestRow() {
  return (
    <DiagnosticsRow
      icon="speedometer"
      title={tr('Playback test')}
      subtitle={tr(
        'Plays a test video as H.264, VP9 and AV1 and measures processor use, memory, dropped frames and the decoder used',
      )}
      playback
    />
  );
}

export function NetworkCheckRow() {
  return (
    <DiagnosticsRow
      icon="globe"
      title={tr('Network check')}
      subtitle={tr(
        'Tries the YouTube API, stream extraction, video servers, subtitles and thumbnails one by one, and shows whether each went through the proxy and where it came out',
      )}
      playback={false}
    />
  );
}
