// Settings › Components & data packs (`openComponents`, `PacksSection`):
// libmpv, yt-dlp and Deno in use, and the models, language data and shaders
// downloaded only when wanted.
import {resource, signal, Text} from 'nsh';
import {Components, type PackInfo} from 'lumtub-native';
import {
  checkComponents,
  componentsSaid,
  componentStatus,
  rollBackLibmpv,
  rollBackYtDlp,
} from '../app/components';
import {tr, trMessage} from '../app/l10n';
import {formatBytes} from '../app/local-data';
import {
  installPack,
  kindLabel,
  packList,
  readPacks,
  refreshPacks,
  removePack,
} from '../app/packs';
import {confirm} from '../ui/confirm';
import {Button, dismiss, Modal, Spinner, type} from '../ui';
import {type Entry, headerEntry, tipEntry} from './setting-section';
import {SettingRow} from './setting-tiles';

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

/** What the row that opens the page says. */
export const componentSummary = () =>
  `${componentStatus().libmpv ?? 'libmpv'} · yt-dlp ${componentStatus().ytDlp ?? tr('Not installed')}`;

/** libmpv in use; it is asked for its own name where the package does not
 * tell it. The page's first row, so the packs are read again with it. */
function LibmpvRow() {
  // Once the page is built: its rows are made from the list.
  queueMicrotask(readPacks);
  const status = () => componentStatus();
  const own = resource(() => Components.libmpv().catch(() => ''));
  return (
    <SettingRow
      icon="filmSlate"
      title="libmpv"
      subtitle={[
        tr(
          '{0}: {1}',
          status().libmpvDownloaded ? tr('Updated') : tr('Built-in'),
          status().libmpv ??
            (own.loading() ? '…' : own() || tr('Unknown version')),
        ),
        ...(status().libmpvNext
          ? [tr('Uses {0} after restart', status().libmpvNext!)]
          : []),
      ].join('\n')}
    >
      <If when={status().libmpvDownloaded || status().libmpvNext}>
        <Button
          label={tr('Revert to built-in')}
          variant="ghost"
          onPress={rollBackLibmpv}
        />
      </If>
    </SettingRow>
  );
}

/** A data pack: its size and license, a press for the rest, and the button
 * that downloads or deletes it. */
function PackRow(props: {id: string; offered: boolean}) {
  const open = signal(false);
  const found = () =>
    (props.offered ? packList().offered : packList().installed).find(
      p => p.id === props.id,
    );
  return (
    <If when={found()}>
      {pack => (
        <>
          <SettingRow
            icon="archive"
            title={pack().title}
            subtitle={[
              summary(pack()),
              ...(props.offered && pack().progress >= 0
                ? [tr('Downloading… {0}%', Math.floor(pack().progress * 100))]
                : []),
              ...(props.offered && pack().installed
                ? [tr('Update available')]
                : []),
            ].join('\n')}
            onPress={() => open.set(true)}
          >
            <If
              when={props.offered}
              else={
                <Button
                  label={tr('Delete')}
                  icon="trash"
                  iconOnly
                  variant="ghost"
                  disabled={packList().busy}
                  onPress={() => void remove(pack())}
                />
              }
            >
              <If
                when={pack().progress >= 0}
                else={
                  <Button
                    label={tr('Download')}
                    variant="ghost"
                    disabled={packList().busy}
                    onPress={() => void install(pack())}
                  />
                }
              >
                <Spinner size={20} />
              </If>
            </If>
          </SettingRow>
          <Modal
            open={open()}
            title={pack().title}
            onClose={() => open.set(false)}
            actions={
              <Button
                label={tr('Close')}
                variant="ghost"
                onPress={() => dismiss(() => open.set(false))}
              />
            }
          >
            <Text
              class="text-foreground select-text"
              style={{fontSize: type.body}}
            >
              {details(pack())}
            </Text>
          </Modal>
        </>
      )}
    </If>
  );
}

export function componentEntries(): Entry[] {
  const status = () => componentStatus();
  const packs = packList();
  const packRow =
    (offered: boolean) =>
    (pack: PackInfo): Entry => ({
      title: pack.title,
      id: `${offered ? 'offered' : 'installed'} ${pack.id}`,
      row: () => <PackRow id={pack.id} offered={offered} />,
    });
  return [
    {title: 'libmpv', row: () => <LibmpvRow />},
    {
      title: 'yt-dlp',
      row: () => (
        <SettingRow
          icon="terminal"
          title="yt-dlp"
          subtitle={status().ytDlp ?? tr('Not installed')}
        >
          <If when={status().canRollBack}>
            <Button
              label={tr('Roll back to previous version')}
              variant="ghost"
              onPress={rollBackYtDlp}
            />
          </If>
        </SettingRow>
      ),
    },
    {
      title: 'Deno',
      row: () => (
        <SettingRow
          icon="code"
          title="Deno"
          subtitle={status().deno ?? tr('Not installed')}
        />
      ),
    },
    {
      title: tr('Check for updates now'),
      row: () => (
        <SettingRow
          icon="arrowLineDown"
          title={
            status().checking
              ? tr('Checking for updates…')
              : tr('Check for updates now')
          }
          subtitle={
            componentsSaid() ||
            tr(
              'Downloads only from the official GitHub Release and verifies SHA-256. Takes effect after restart',
            )
          }
          disabled={status().checking}
          onPress={() => void checkComponents(true)}
        />
      ),
    },
    tipEntry(() =>
      tr(
        "New libmpv falls back to the built-in version automatically if it fails. If videos won't play after a yt-dlp update, you can roll back to the previous version.",
      ),
    ),
    headerEntry(tr('Data packs')),
    ...packs.installed.map(packRow(false)),
    ...packs.offered.map(packRow(true)),
    ...(packs.installed.length === 0 && packs.offered.length === 0
      ? [
          {
            title: tr('No data packs yet'),
            row: () => (
              <SettingRow
                icon="archive"
                title={tr('No data packs yet')}
                subtitle={tr(
                  'Offline subtitles, summaries and upscaling will download their models here when you turn them on.',
                )}
              />
            ),
          },
        ]
      : []),
    {
      title: tr('Check the data pack list'),
      row: () => (
        <SettingRow
          icon="arrowsClockwise"
          title={
            packList().refreshing
              ? tr('Checking the data pack list…')
              : tr('Check the data pack list')
          }
          subtitle={
            packList().error
              ? trMessage(packList().error)
              : tr(
                  "Nothing is downloaded until you choose. Every file is checked against a list signed like Lumtub's updates",
                )
          }
          disabled={packList().refreshing}
          onPress={() => void refreshPacks()}
        />
      ),
    },
  ];
}
