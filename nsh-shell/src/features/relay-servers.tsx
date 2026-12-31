// Piped servers / Invidious instances (lib/ui/pages/relay_servers_page.dart):
// the fastest server automatically or one of them, each server's last speed,
// and the public list downloaded again.
import {signal, Text, untracked} from 'nsh';
import {type RelayList, Relays} from 'lumtub-native';
import {isPhone} from '../app/form';
import {tr} from '../app/l10n';
import {navigate} from '../app/nav';
import {
  invidiousServer,
  pipedServer,
  playbackSource,
  useRelay,
} from '../app/preferences';
import {Button, Icon, ProgressBar, tint, type} from '../ui';
import {Prompt} from '../ui/Prompt';
import {type Entry, headerEntry, tipEntry} from './setting-section';
import {PlainRow, SettingRow} from './setting-tiles';

type Kind = 'piped' | 'invidious';
type Server = RelayList['servers'][number];

/** The servers of the network last looked at, and what is being done with
 * them. */
const lists: Record<Kind, ReturnType<typeof signal<RelayList | undefined>>> = {
  piped: signal<RelayList | undefined>(undefined),
  invidious: signal<RelayList | undefined>(undefined),
};
const busy = signal('');
const asking = signal<Kind | ''>('');

const title = (kind: Kind) =>
  kind === 'piped' ? tr('Piped servers') : tr('Invidious instance');
const kept = (kind: Kind) =>
  kind === 'piped' ? pipedServer() : invidiousServer();
/** The server named by hand or picked from the list, empty for none. */
const custom = (kind: Kind) =>
  playbackSource() === `${kind}Custom` ? kept(kind) : '';

/** Measures every server of [kind], after [update]ing the list. */
async function run(kind: Kind, update: boolean): Promise<void> {
  if (busy() !== '') return;
  busy.set(
    update ? tr('Updating list and testing speed…') : tr('Testing speed…'),
  );
  try {
    lists[kind].set(await Relays.measure(kind, update));
  } finally {
    busy.set('');
  }
}

/** The row that opens the page. */
export function RelayRow(props: {kind: Kind}) {
  return (
    <SettingRow
      icon="gauge"
      title={title(props.kind)}
      subtitle={
        custom(props.kind)
          ? tr('Current: {0}', custom(props.kind))
          : props.kind === 'piped'
            ? tr(
                'Current: automatically picks the fastest server. You can run a speed test or choose manually; the list updates daily',
              )
            : tr(
                'Current: automatically selects the fastest instance. You can run speed tests or choose manually; the list updates daily.',
              )
      }
      opens
      onPress={() => {
        const {kind} = props;
        navigate({name: 'settings', category: 'network', sub: kind});
      }}
    />
  );
}

/** Speed test and Update list, in the page's bar. The page opens with the
 * servers' speeds asked once. */
export function RelayActions(props: {kind: Kind}) {
  untracked(() => {
    const list = Relays.servers(props.kind);
    lists[props.kind].set(list);
    if (!list.servers.some(server => server.tried)) void run(props.kind, false);
  });
  return (
    <>
      <Button
        label={tr('Speed test')}
        icon="gauge"
        iconOnly
        variant="bar"
        disabled={busy() !== ''}
        onPress={() => void run(props.kind, false)}
      />
      <Button
        label={tr('Update list')}
        icon="arrowsClockwise"
        iconOnly
        variant="bar"
        disabled={busy() !== ''}
        onPress={() => void run(props.kind, true)}
      />
    </>
  );
}

/** How fast a server answered (`_Timing`). */
function Timing(props: {server: Server}) {
  const ms = () => props.server.ms;
  return (
    <Text
      class={
        ms() == null
          ? props.server.tried
            ? 'text-destructive'
            : 'text-muted-foreground'
          : (ms() ?? 0) < 1000
            ? 'text-foreground'
            : 'text-destructive'
      }
      style={{
        fontSize: type.caption,
        // Green when quick, amber when slower, as the Flutter app.
        ...((ms() ?? 1000) < 1000
          ? {color: tint((ms() ?? 0) < 300 ? 'ink-learning' : 'ink-hard')}
          : {}),
      }}
    >
      {ms() == null
        ? props.server.tried
          ? tr("Couldn't connect")
          : tr('Not tested')
        : `${ms()} ms`}
    </Text>
  );
}

/** One server or way to pick one; on a phone its speed stands under its
 * address, which needs the room beside it. */
function Option(props: {
  selected: boolean;
  title: string;
  subtitle?: string;
  server?: Server;
  onPress: () => void;
}) {
  return (
    <PlainRow
      faint
      role="radio"
      checked={props.selected}
      leading={
        <Icon
          name={props.selected ? 'radioButton' : 'circle'}
          size={24}
          tone={props.selected ? 'primary' : 'muted-foreground'}
        />
      }
      title={props.title}
      subtitle={props.subtitle}
      under={
        <If when={isPhone() ? props.server : undefined}>
          {server => <Timing server={server()} />}
        </If>
      }
      onPress={props.onPress}
    >
      <If when={isPhone() ? undefined : props.server}>
        {server => <Timing server={server()} />}
      </If>
    </PlainRow>
  );
}

/** Types an address in, checked by the Rust side as it is typed
 * (`editRelayServer`). */
function TypedServer(props: {kind: Kind}) {
  const piped = props.kind === 'piped';
  return (
    <>
      <Option
        selected={false}
        title={tr('Enter address manually…')}
        onPress={() => asking.set(props.kind)}
      />
      <If when={asking() === props.kind}>
        <Prompt
          title={title(props.kind)}
          label={title(props.kind)}
          hint={
            piped
              ? tr('e.g. https://pipedapi.kavin.rocks')
              : tr('For example https://yewtu.be')
          }
          confirm={tr('Save')}
          initial={kept(props.kind)}
          help={text => {
            const server = Relays.normalize(text);
            return server == null ? '' : tr('Will use {0}', server);
          }}
          error={text =>
            Relays.normalize(text) != null
              ? ''
              : piped
                ? tr('Enter the Piped API address (https://…)')
                : tr('Enter the Invidious instance address (https://…)')
          }
          onDone={text => {
            asking.set('');
            if (text !== undefined) useRelay(props.kind, text);
          }}
        />
      </If>
    </>
  );
}

/** When the list was read, as the heading over it ends. */
function updated(list: RelayList | undefined): string {
  if (list?.updated == null) return '';
  const at = new Date(list.updated);
  const pad = (n: number) => String(n).padStart(2, '0');
  return tr(
    ' · list updated {0}/{1} at {2}',
    at.getMonth() + 1,
    at.getDate(),
    `${pad(at.getHours())}:${pad(at.getMinutes())}`,
  );
}

export function relayEntries(kind: Kind): Entry[] {
  const list = lists[kind]();
  const servers = list?.servers ?? [];
  const typed = custom(kind);
  const pick = (server?: string) => () => useRelay(kind, server);
  return [
    {
      title: tr('Pick the fastest server automatically'),
      row: () => (
        <Option
          selected={playbackSource() === `${kind}Auto`}
          title={tr('Pick the fastest server automatically')}
          subtitle={tr(
            'Retest speed every 3 hours and switch to the next server on failure',
          )}
          onPress={pick()}
        />
      ),
    },
    ...(typed && !servers.some(server => server.address === typed)
      ? [
          {
            title: typed,
            row: () => (
              <Option
                selected
                title={typed.replace(/^https?:\/\/|\/.*$/g, '')}
                subtitle={tr('Manually entered address')}
                onPress={() => undefined}
              />
            ),
          },
        ]
      : []),
    {
      title: tr('Enter address manually…'),
      row: () => <TypedServer kind={kind} />,
    },
    headerEntry(
      (busy() ||
        tr(
          '{0} in all, {1} reachable',
          servers.length,
          servers.filter(server => server.ms != null).length,
        )) + updated(list),
    ),
    ...(busy()
      ? [
          {
            title: busy(),
            row: () => <ProgressBar value={0} indeterminate label={busy()} />,
          },
        ]
      : []),
    ...servers.map(({address, host}) => ({
      title: address,
      row: () => (
        <Option
          selected={custom(kind) === address}
          title={host}
          subtitle={address}
          server={lists[kind]()?.servers.find(s => s.address === address)}
          onPress={pick(address)}
        />
      ),
    })),
    tipEntry(() =>
      kind === 'piped'
        ? tr(
            "The list updates daily from the official Piped docs (public-instances) and piped-instances.kavin.rocks. Speed tests only hit each server's /healthcheck; connecting doesn't guarantee playback. YouTube often blocks public servers, in which case Lumtub falls back to connecting to YouTube directly.",
          )
        : tr(
            'The list is updated daily from api.invidious.io and keeps only https instances with the API enabled. Speed tests have the instance resolve a public short video; an instance counts as connectable only if it resolves. YouTube often blocks public instances, so on failure it automatically switches to direct YouTube connection.',
          ),
    ),
  ];
}
