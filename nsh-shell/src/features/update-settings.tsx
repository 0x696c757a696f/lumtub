import {effect, openUrl, platform, Text, untracked, View} from 'nsh';
import {EASE_POINTS, EXPAND} from '../app/motion';
import {expanding, Reveal} from '../ui/Reveal';
import type {} from 'lumtub-native';
import {tr, trMessage} from '../app/l10n';
import {say} from '../app/say';
import {
  checkAppUpdate,
  dismissUpdateNotice,
  downloadUpdate,
  restartToUpdate,
  updateStatus,
} from '../app/updates';
import {Button, Icon, space, type} from '../ui';
import {SettingRow} from './setting-tiles';

/** Android's own installer takes over, with Lumtub open. */
const ANDROID = platform.os === 'android';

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
        : ANDROID
          ? tr('Tap to install it')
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
      subtitle: ANDROID
        ? tr('Tap to download and install')
        : tr('Click to download; it installs when Lumtub closes'),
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
  // The page makes room for it (`AnimatedSize`).
  let there = untracked(u).notice;
  effect(() => {
    const now = u().notice;
    if (now && !there) expanding(EXPAND.tile, EASE_POINTS);
    there = now;
  });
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
      ? {
          label: ANDROID ? tr('Install') : tr('Restart now'),
          run: () => void restartToUpdate(),
        }
      : downloadsItself()
        ? {label: tr('Start download'), run: () => void downloadUpdate()}
        : {label: tr('Open page'), run: () => void openUrl(u().page)};
  return (
    <If when={u().notice}>
      <Reveal>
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
          <Button
            label={action().label}
            variant="ghost"
            onPress={action().run}
          />
          <Button
            label={tr('Close')}
            icon="x"
            iconOnly
            variant="ghost"
            size="sm"
            onPress={() => {
              // It folds away instead of going at once (`AnimatedSize`).
              expanding(EXPAND.tile, EASE_POINTS, true);
              dismissUpdateNotice();
            }}
          />
        </View>
      </Reveal>
    </If>
  );
}
