import {openUrl, signal, Text, View} from 'nsh';
import {Scrobble, type ScrobbleStatus} from 'lumtub-native';
import {tr} from '../app/l10n';
import {say} from '../app/say';
import {dismiss, Button, Modal, space, TextField, type} from '../ui';
import {SettingRow, SplitSwitchRow} from './setting-tiles';

const SETTINGS_URL = 'https://listenbrainz.org/settings/';

/** What the row says about scrobbling (`_status`). */
function statusText(now: ScrobbleStatus): string {
  if (!now.connected)
    return tr(
      'Off. Songs you listen to can be added to your ListenBrainz listening history; other videos are never sent',
    );
  if (now.tokenRefused)
    return tr(
      'ListenBrainz no longer accepts the token. Tap to enter a new one',
    );
  if (now.paused)
    return tr(
      'Paused. {0} stays connected, but nothing is counted or sent until you turn it back on',
      now.user,
    );
  return now.waiting > 0
    ? tr(
        'Connected as {0} · {1} listens waiting to be sent',
        now.user,
        now.waiting,
      )
    : tr('Connected as {0}', now.user);
}

/** Asks for the user token and checks it (`_TokenDialog`). */
function TokenDialog(props: {onConnected: () => void; onClose: () => void}) {
  const token = signal('');
  const checking = signal(false);
  const error = signal('');
  const connect = async () => {
    if (!token().trim() || checking()) return;
    checking.set(true);
    error.set('');
    try {
      const user = await Scrobble.connect(token());
      props.onConnected();
      props.onClose();
      say(tr('Connected as {0}', user));
    } catch (failed) {
      checking.set(false);
      const reason = failed instanceof Error ? failed.message : String(failed);
      error.set(
        reason === 'token'
          ? tr('ListenBrainz did not accept this token')
          : reason === 'network'
            ? tr(
                "Couldn't reach ListenBrainz. Check your network and try again",
              )
            : tr("Couldn't save the token"),
      );
    }
  };
  return (
    <Modal
      open
      title={tr('Connect ListenBrainz')}
      width={560}
      onClose={props.onClose}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            disabled={checking()}
            onPress={() => dismiss(props.onClose)}
          />
          <Button
            label={checking() ? tr('Checking…') : tr('Connect')}
            variant="primary"
            disabled={checking()}
            onPress={() => void connect()}
          />
        </>
      }
    >
      <View style={{gap: space.xs, alignItems: 'flex-start'}}>
        <Text
          class="text-popover-foreground"
          style={{fontSize: type.body, lineHeight: 20}}
        >
          {tr(
            'Copy your user token from your ListenBrainz settings page and paste it here. It is stored encrypted on this device.',
          )}
        </Text>
        <Button
          label={tr('Open ListenBrainz settings')}
          icon="link"
          variant="ghost"
          onPress={() => openUrl(SETTINGS_URL)}
        />
        <View style={{alignSelf: 'stretch'}}>
          <TextField
            bare
            label={tr('User token')}
            placeholder={tr('User token')}
            value={token()}
            secret
            disabled={checking()}
            error={error()}
            onChange={token.set}
            onSubmit={() => void connect()}
            autoFocus
          />
        </View>
      </View>
    </Modal>
  );
}

/** The ListenBrainz row of Settings › Account (`ScrobbleSettings`): the
 * token to connect, a switch to pause it, and Disconnect. */
export function ScrobbleSettings() {
  const status = signal<ScrobbleStatus>(Scrobble.status());
  const dialog = signal<'' | 'token' | 'details'>('');
  const open = () => {
    const now = status();
    dialog.set(now.connected && !now.tokenRefused ? 'details' : 'token');
  };
  return (
    <>
      <If
        when={status().connected && !status().tokenRefused}
        else={
          <SettingRow
            icon="musicNotes"
            title={tr('Scrobble songs to ListenBrainz')}
            subtitle={statusText(status())}
            onPress={open}
          />
        }
      >
        <SplitSwitchRow
          icon="musicNotes"
          title={tr('Scrobble songs to ListenBrainz')}
          subtitle={statusText(status())}
          checked={!status().paused}
          onChange={on => status.set(Scrobble.setPaused(!on))}
          onPress={open}
        />
      </If>
      <If when={dialog() === 'token'}>
        <TokenDialog
          onConnected={() => status.set(Scrobble.status())}
          onClose={() => dialog.set('')}
        />
      </If>
      <Modal
        open={dialog() === 'details'}
        title="ListenBrainz"
        onClose={() => dialog.set('')}
        actions={
          <>
            <Button
              label={tr('Disconnect')}
              variant="ghost"
              onPress={() => {
                status.set(Scrobble.disconnect());
                dialog.set('');
              }}
            />
            <Button
              label={tr('Close')}
              variant="primary"
              onPress={() => dismiss(() => dialog.set(''))}
            />
          </>
        }
      >
        <Text class="text-popover-foreground" style={{fontSize: type.body}}>
          {tr(
            'Connected as {0}. A song counts once you have listened to half of it or four minutes, whichever comes first. Nothing is sent in incognito mode.',
            status().user,
          )}
        </Text>
      </Modal>
    </>
  );
}
