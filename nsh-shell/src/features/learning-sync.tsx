// Sync across devices (lib/ui/pages/learning_sync_settings.dart): the row in the
// settings that sets up sync with a WebDAV folder of the learner's own, and
// what it shows and offers once it is on.
import {cleanup, effect, Scroll, signal, Text} from 'nsh';
import {LearningSync, type SyncView} from 'lumtub-native';
import {language, tr, trMessage} from '../app/l10n';
import {unseen} from '../app/page-away';
import {say} from '../app/say';
import {connectCloud, connectSync, syncNow} from '../app/sync';
import {
  smoothWheel,
  dismiss,
  Button,
  Icon,
  Modal,
  space,
  TextField,
  type,
} from '../ui';
import {SettingRow} from './setting-tiles';

/** A service the sync folder can be on: its id, whether it is signed in to
 * on its own page, the address it is at when fixed, a hint for the address,
 * whether the address is a server's and a line of help. */
interface Service {
  id: string;
  name: () => string;
  signIn?: boolean;
  url?: string;
  hint?: string;
  server?: boolean;
  help?: () => string;
}

const SERVICES: Service[] = [
  {id: 'googledrive', name: () => 'Google Drive', signIn: true},
  {id: 'onedrive', name: () => 'OneDrive', signIn: true},
  {id: 'dropbox', name: () => 'Dropbox', signIn: true},
  {
    id: 'jianguoyun',
    name: () => tr('Jianguoyun'),
    url: 'https://dav.jianguoyun.com/dav/',
    help: () =>
      tr('For Jianguoyun, an app password made in its security settings'),
  },
  {
    id: 'nextcloud',
    name: () => 'Nextcloud',
    server: true,
    hint: 'cloud.example.com',
    help: () =>
      tr('An app password made in Nextcloud under Settings › Security'),
  },
  {
    id: 'koofr',
    name: () => 'Koofr',
    url: 'https://app.koofr.net/dav/Koofr/',
    help: () =>
      tr("An app password made in Koofr's preferences, under Password"),
  },
  {
    id: 'pcloud',
    name: () => 'pCloud',
    url: 'https://webdav.pcloud.com/',
    help: () => tr('Accounts kept in the EU use https://ewebdav.pcloud.com/'),
  },
  {
    id: 'yandex',
    name: () => 'Yandex Disk',
    url: 'https://webdav.yandex.ru/',
    help: () => tr('An app password made in Yandex ID for Files (WebDAV)'),
  },
  {
    id: 'infinicloud',
    name: () => 'InfiniCLOUD',
    hint: 'https://xxx.teracloud.jp/dav/',
    help: () =>
      tr('The address and app password shown in My Page › Apps Connection'),
  },
  {
    id: 'nas',
    name: () => tr('NAS (Synology, QNAP…)'),
    hint: 'https://192.168.1.10:5006/',
    help: () =>
      tr(
        'Turn on WebDAV on the NAS first; http:// works only on your home network',
      ),
  },
  {
    id: 'webdav',
    name: () => tr('Other WebDAV'),
    hint: 'https://example.com/dav/',
  },
];

/** Where the folder is, as the status says it. */
function where(v: SyncView): string {
  const service = SERVICES.find(s => s.id === (v.service || v.storage));
  if (
    v.storage === 'webdav' &&
    (!service || service.id === 'webdav' || service.id === 'nas')
  ) {
    try {
      return new URL(v.url).hostname;
    } catch {
      return v.url;
    }
  }
  return service?.name() ?? v.storage;
}

/** The status line (`_status`). */
function status(v: SyncView): string {
  if (!v.on)
    return tr(
      'Off. Keeps subscriptions, favorites, playlists, settings and what you learn the same on all your devices, encrypted in storage of your own; Lumtub never sees it',
    );
  if (v.syncing) return tr('Syncing with {0}…', where(v));
  if (v.problem) return trMessage(v.problem);
  return v.last === 0
    ? tr('On, with {0}', where(v))
    : tr(
        'On, with {0} · last synced {1}',
        where(v),
        new Date(v.last).toLocaleTimeString(language(), {
          hour: '2-digit',
          minute: '2-digit',
        }),
      );
}

/** The address a service's folder is at (`_address`). */
function address(service: Service, typed: string, user: string): string {
  const text = typed.trim();
  if (!service.server) return text;
  let host = text.replace(/^https?:\/\//, '').replace(/\/+$/, '');
  if (!host) return '';
  const scheme = text.startsWith('http://') ? 'http' : 'https';
  host = host.replace(/\/remote\.php\/.*$/, '');
  return `${scheme}://${host}/remote.php/dav/files/${encodeURIComponent(user.trim())}/`;
}

/** The services to pick from under [title]; nothing when there are none. */
function Services(props: {
  title: string;
  of: Service[];
  onPick: (service: Service) => void;
}) {
  return (
    <If when={props.of.length > 0}>
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {props.title}
      </Text>
      <Each of={props.of}>
        {s => (
          <Button
            label={s().name()}
            icon={s().id === 'nas' ? 'hardDrives' : 'cloud'}
            variant="ghost"
            onPress={() => props.onPick(s())}
          />
        )}
      </Each>
    </If>
  );
}

/** Sets sync up: picks where the folder is, then its sign-in and the sync password. */
function SetUp(props: {onClose: () => void}) {
  const service = signal<Service | undefined>(undefined);
  const url = signal('');
  const user = signal('');
  const davPassword = signal('');
  const password = signal('');
  const working = signal(false);
  const error = signal('');
  const clouds = LearningSync.clouds();
  const pick = (s: Service | undefined) => (
    service.set(s),
    error.set(''),
    url.set(s?.url ?? '')
  );
  const connect = async () => {
    const s = service();
    if (working() || !s) return;
    if (password().length < 8)
      return error.set(tr('Use a sync password of at least 8 characters'));
    working.set(true);
    error.set('');
    try {
      if (s.signIn) await connectCloud(s.id, password());
      else
        await connectSync(
          s.id,
          address(s, url(), user()),
          user(),
          davPassword(),
          password(),
        );
      props.onClose();
      say(tr('Sync is on'));
    } catch (e) {
      working.set(false);
      error.set(trMessage(e));
    }
  };
  return (
    <Modal
      open
      title={service()?.name() ?? tr('Sync across devices')}
      width={488}
      onClose={props.onClose}
      actions={
        <>
          <If when={service()}>
            <Button
              label={tr('Back')}
              variant="ghost"
              disabled={working()}
              onPress={() => pick(undefined)}
            />
          </If>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            disabled={working() && !service()?.signIn}
            onPress={() => (
              LearningSync.cancelSignIn(),
              dismiss(props.onClose)
            )}
          />
          <If when={service()}>
            <Button
              label={tr('Turn on sync')}
              variant="primary"
              busy={working()}
              onPress={() => void connect()}
            />
          </If>
        </>
      }
    >
      <If
        when={service()}
        else={
          <Scroll
            smoothWheel={smoothWheel()}
            style={{maxHeight: 420}}
            contentStyle={{gap: space.xs}}
          >
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.body, paddingBottom: space.sm}}
            >
              {tr(
                'Subscriptions, favorites, playlists, settings and what you learn are kept the same on all your devices, in storage of your own. Pick where.',
              )}
            </Text>
            <Services
              title={tr('Sign in')}
              of={SERVICES.filter(s => clouds.includes(s.id))}
              onPick={pick}
            />
            <Services
              title="WebDAV"
              of={SERVICES.filter(s => !s.signIn)}
              onPick={pick}
            />
          </Scroll>
        }
      >
        {s => (
          <Scroll
            smoothWheel={smoothWheel()}
            style={{maxHeight: 420}}
            contentStyle={{gap: space.md}}
          >
            <If
              when={s().signIn}
              else={
                <>
                  <TextField
                    label={
                      s().server ? tr('Server address') : tr('WebDAV address')
                    }
                    placeholder={s().hint}
                    value={url()}
                    url
                    disabled={working()}
                    onChange={t => url.set(t)}
                  />
                  <TextField
                    label={tr('User name')}
                    value={user()}
                    disabled={working()}
                    onChange={t => user.set(t)}
                  />
                  <TextField
                    label={tr('Password')}
                    help={s().help?.()}
                    value={davPassword()}
                    secret
                    disabled={working()}
                    onChange={t => davPassword.set(t)}
                  />
                </>
              }
            >
              <Text class="text-muted-foreground" style={{fontSize: type.body}}>
                {tr(
                  'Lumtub opens the {0} sign-in page and asks only for a folder of its own there.',
                  s().name(),
                )}
              </Text>
            </If>
            <TextField
              label={tr('Sync password')}
              help={tr(
                'Use the same one on all your devices. It encrypts your data before it leaves this device; if it is forgotten, nobody can open the synced copy, Lumtub included.',
              )}
              error={error()}
              value={password()}
              secret
              disabled={working()}
              onChange={t => password.set(t)}
              onSubmit={() => void connect()}
            />
          </Scroll>
        )}
      </If>
    </Modal>
  );
}

/** What is offered once sync is on: sync now, stop here, delete the copy (`_manage`). */
function Manage(props: {onClose: () => void}) {
  const sure = signal(false);
  const everywhere = async () => {
    try {
      await LearningSync.disconnect(true);
    } catch (e) {
      say(trMessage(e));
    }
    props.onClose();
  };
  return (
    <If
      when={sure()}
      else={
        <Modal
          open
          title={tr('Sync across devices')}
          width={460}
          onClose={props.onClose}
          actions={
            <>
              <Button
                label={tr('Delete the synced copy')}
                variant="ghost"
                onPress={() => sure.set(true)}
              />
              <Button
                label={tr('Stop on this device')}
                variant="ghost"
                onPress={() => (
                  void LearningSync.disconnect(false),
                  props.onClose()
                )}
              />
              <Button
                label={tr('Sync now')}
                variant="primary"
                onPress={() => (void syncNow(), props.onClose())}
              />
            </>
          }
        >
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, lineHeight: 21}}
          >
            {tr(
              'Subscriptions and their groups, favorites, Watch later, your playlists, settings and what you learn sync by themselves: soon after Lumtub starts, half a minute after a change, every ten minutes and when Lumtub closes. Everything is encrypted with your sync password before it leaves this device. Settings that belong to one device, such as the decoder, proxy or window, stay on it.',
            )}
          </Text>
        </Modal>
      }
    >
      <Modal
        open
        title={tr('Delete the synced copy?')}
        width={420}
        onClose={props.onClose}
        actions={
          <>
            <Button
              label={tr('Cancel')}
              variant="ghost"
              onPress={() => dismiss(props.onClose)}
            />
            <Button
              label={tr('Delete')}
              variant="primary"
              onPress={() => void everywhere()}
            />
          </>
        }
      >
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, lineHeight: 21}}
        >
          {tr(
            'The encrypted copy in your storage is deleted and sync stops on every device. What each device has stays on it.',
          )}
        </Text>
      </Modal>
    </If>
  );
}

/** Sync across devices in the settings (`LearningSyncSettings`). */
export function SyncRow() {
  const view = signal(LearningSync.view());
  const dialog = signal<'set' | 'manage' | undefined>(undefined);
  const hidden = unseen();
  // Not while it is out of sight; it catches up on return.
  effect(() => {
    if (hidden()) return;
    view.set(LearningSync.view());
    const timer = setInterval(() => view.set(LearningSync.view()), 1000);
    cleanup(() => clearInterval(timer));
  });
  return (
    <>
      <SettingRow
        icon="arrowsClockwise"
        title={tr('Sync across devices')}
        subtitle={status(view())}
        onPress={() => dialog.set(view().on ? 'manage' : 'set')}
      >
        <Icon name="caretRight" size={16} tone="muted-foreground" />
      </SettingRow>
      <If when={dialog()}>
        {d =>
          d() === 'set' ? (
            <SetUp
              onClose={() => (
                dialog.set(undefined),
                view.set(LearningSync.view())
              )}
            />
          ) : (
            <Manage
              onClose={() => (
                dialog.set(undefined),
                view.set(LearningSync.view())
              )}
            />
          )
        }
      </If>
    </>
  );
}
