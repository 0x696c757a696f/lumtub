import {openUrl, Scroll, signal, Text, View} from 'nsh';
import type {PackInfo} from 'lumtub-native';
import {formatBytes} from '../app/local-data';
import {tr, trMessage} from '../app/l10n';
import {
  installPack,
  kindLabel,
  packList,
  readPacks,
  refreshPacks,
  removePack,
} from '../app/packs';
import {say} from '../app/say';
import {
  checkAppUpdate,
  dismissUpdateNotice,
  downloadUpdate,
  restartToUpdate,
  updateStatus,
} from '../app/updates';
import {confirm} from '../ui/confirm';
import {dismiss, Button, Icon, Modal, Spinner, space, type} from '../ui';
import {SettingRow} from './settings';

/** What the "Check for updates" row says (`_UpdateCheckRow._text`). */
function checkText(): {title: string; subtitle: string} {
  const u = updateStatus();
  const checkedAtStartup = tr(
    'Checked at startup and every 6 hours; you can also check now.',
  );
  if (u.readyVersion) {
    return {
      title: tr('Version {0} downloaded', u.readyVersion),
      subtitle: u.installError
        ? tr(
            "The installer didn't start: {0}. Click to try again",
            trMessage(u.installError),
          )
        : tr('Installs when Lumtub closes; click to restart and update now'),
    };
  }
  if (u.progress >= 0) {
    return {
      title: tr('Downloading version {0}…', u.downloading || u.available),
      subtitle: `${Math.round(u.progress * 100)}%`,
    };
  }
  if (u.checking) {
    return {title: tr('Checking for app updates…'), subtitle: checkedAtStartup};
  }
  if (u.available) {
    const title = tr('Update available: {0}', u.available);
    if (u.rejected) {
      return {
        title,
        subtitle: tr(
          'The installer failed its signature check and was not installed. Click to download it from GitHub Releases',
        ),
      };
    }
    if (!u.canInstall || !u.hasPackage) {
      return {
        title,
        subtitle: tr('Click to open the GitHub Release download.'),
      };
    }
    if (u.error) {
      return {
        title,
        subtitle: tr(
          'Download failed: {0}. Click to retry',
          trMessage(u.error),
        ),
      };
    }
    return {
      title,
      subtitle: tr('Click to download; it installs when Lumtub closes'),
    };
  }
  return {
    title: tr('Check for updates'),
    subtitle: u.error
      ? tr('Could not check for app updates: {0}', trMessage(u.error))
      : checkedAtStartup,
  };
}

/** The release page, or the check's answer (`_UpdateCheckRow._tapped`). */
async function checkTapped(): Promise<void> {
  const u = updateStatus();
  if (u.readyVersion) return restartToUpdate();
  if (u.progress >= 0 || u.checking) return;
  await checkAppUpdate();
  const found = updateStatus();
  if (found.available) {
    if (!found.canInstall || !found.hasPackage || found.rejected)
      await openUrl(found.page);
  } else if (!found.error) {
    say(tr('Lumtub is up to date'));
  }
}

/** Settings › About › Check for updates (`_UpdateCheckRow`). */
export function UpdateCheckRow() {
  return (
    <SettingRow
      icon="clockClockwise"
      title={checkText().title}
      subtitle={checkText().subtitle}
      onPress={() => void checkTapped()}
    />
  );
}

/** A notice above the home page while a new Lumtub is ready to install or
 * can be had; closing it hides it until there is news (`UpdateNotice`). */
export function UpdateNotice() {
  const u = () => updateStatus();
  const ready = () => u().readyVersion !== '';
  const version = () => (ready() ? u().readyVersion : u().available);
  const downloadsItself = () =>
    u().canInstall && u().hasPackage && !u().rejected;
  const text = () =>
    ready()
      ? u().installError
        ? tr(
            "The installer didn't start: {0}. Click to try again",
            trMessage(u().installError),
          )
        : tr('Version {0} downloaded', version())
      : downloadsItself() && u().error
        ? tr('Download failed: {0}. Click to retry', trMessage(u().error))
        : tr('Update available: {0}', version());
  const action = () =>
    ready()
      ? {label: tr('Restart now'), run: () => void restartToUpdate()}
      : downloadsItself()
        ? {label: tr('Start download'), run: () => void downloadUpdate()}
        : {label: tr('Open page'), run: () => void openUrl(u().page)};
  return (
    <If when={u().notice}>
      <View
        role="status"
        class="bg-accent border border-border rounded-(--radius-lg)"
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.md,
          marginHorizontal: space.lg,
          marginTop: space.sm,
          paddingVertical: space.xs,
          paddingLeft: space.md,
          paddingRight: space.xs,
        }}
      >
        <Icon name="arrowCircleDown" size={20} tone="primary" />
        <Text class="text-foreground" style={{flex: 1, fontSize: type.body}}>
          {text()}
        </Text>
        <Button label={action().label} variant="ghost" onPress={action().run} />
        <Button
          label={tr('Close')}
          icon="x"
          iconOnly
          variant="ghost"
          size="sm"
          onPress={dismissUpdateNotice}
        />
      </View>
    </If>
  );
}

/** What a pack is, said in lines (`PacksSection._details`). */
function details(pack: PackInfo): string {
  return [
    pack.description,
    tr('Version: {0}', pack.version),
    tr('Size: {0}', formatBytes(pack.size)),
    tr('License: {0}', pack.license),
    pack.source ? tr('Source: {0}', pack.source) : '',
    pack.notice,
  ]
    .filter(line => line !== '')
    .join('\n\n');
}

/** What a pack's row says under its title. */
const summary = (pack: PackInfo) =>
  `${kindLabel(pack.kind)} · ${pack.version} · ${formatBytes(pack.size)} · ${pack.license}`;

async function install(pack: PackInfo): Promise<void> {
  const ok = await confirm(
    tr('Download {0}?', pack.title),
    tr(
      '{0} will be downloaded from {1} and checked against the signed list. License: {2}',
      formatBytes(pack.size),
      pack.host,
      pack.license,
    ),
    tr('Download'),
    false,
  );
  if (ok) await installPack(pack);
}

async function remove(pack: PackInfo): Promise<void> {
  const ok = await confirm(
    tr('Delete {0}?', pack.title),
    tr('Frees {0}. You can download it again later.', formatBytes(pack.size)),
    tr('Delete'),
  );
  if (ok) await removePack(pack);
}

/** Settings › Components & data packs › Data packs: models, language data
 * and shaders downloaded only when wanted, with their size, license and a
 * delete button (`PacksSection`). */
export function PacksSection() {
  readPacks();
  const shown = signal<PackInfo | undefined>(undefined);
  const list = () => packList();
  return (
    <View>
      <Text
        class="text-muted-foreground"
        style={{
          fontSize: type.caption,
          fontWeight: '600',
          paddingHorizontal: space.lg,
          paddingTop: space.md,
        }}
      >
        {tr('Data packs')}
      </Text>
      <Each of={list().installed} key={(p: PackInfo) => p.id}>
        {p => (
          <SettingRow
            icon="archive"
            title={p().title}
            subtitle={summary(p())}
            onPress={() => shown.set(p())}
          >
            <Button
              label={tr('Delete')}
              icon="trash"
              iconOnly
              variant="ghost"
              disabled={list().busy}
              onPress={() => void remove(p())}
            />
          </SettingRow>
        )}
      </Each>
      <Each of={list().offered} key={(p: PackInfo) => p.id}>
        {p => (
          <SettingRow
            icon="archive"
            title={p().title}
            subtitle={[
              summary(p()),
              p().progress >= 0
                ? tr('Downloading… {0}%', Math.floor(p().progress * 100))
                : '',
              p().installed ? tr('Update available') : '',
            ]
              .filter(line => line !== '')
              .join('\n')}
            onPress={() => shown.set(p())}
          >
            <If
              when={p().progress >= 0}
              else={
                <Button
                  label={tr('Download')}
                  disabled={list().busy}
                  onPress={() => void install(p())}
                />
              }
            >
              <Spinner size={20} />
            </If>
          </SettingRow>
        )}
      </Each>
      <If when={list().installed.length === 0 && list().offered.length === 0}>
        <SettingRow
          icon="archive"
          title={tr('No data packs yet')}
          subtitle={tr(
            'Offline subtitles, summaries and upscaling will download their models here when you turn them on.',
          )}
        />
      </If>
      <SettingRow
        icon="arrowsClockwise"
        title={
          list().refreshing
            ? tr('Checking the data pack list…')
            : tr('Check the data pack list')
        }
        subtitle={
          list().error
            ? trMessage(list().error)
            : tr(
                "Nothing is downloaded until you choose. Every file is checked against a list signed like Lumtub's updates",
              )
        }
        disabled={list().refreshing}
        onPress={() => void refreshPacks()}
      />
      <Modal
        open={shown() !== undefined}
        title={shown()?.title ?? ''}
        onClose={() => shown.set(undefined)}
        actions={
          <Button
            label={tr('Close')}
            variant="ghost"
            onPress={() => dismiss(() => shown.set(undefined))}
          />
        }
      >
        <Scroll style={{flexShrink: 1}}>
          <Text
            class="text-foreground select-text"
            style={{fontSize: type.body}}
          >
            {shown() ? details(shown() as PackInfo) : ''}
          </Text>
        </Scroll>
      </Modal>
    </View>
  );
}
