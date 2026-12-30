// Lumtub's own updates (lib/app_updater.dart), kept by the Rust side: checked
// a few seconds after the start and every six hours, downloaded in the
// background with "Update Lumtub automatically", installed when Lumtub
// closes or at once from a click.
import {appInfo, platform, signal} from 'nsh';
import {Application} from 'nsh/desktop';
import {Updater, type UpdateStatus} from 'lumtub-native';
import {autoCheckUpdates, autoUpdateApp} from './preferences';

/** How long after the start the first check runs (`_afterStart`). */
const FIRST_CHECK_MS = 8000;
/** How often Lumtub looks for a new version (`AppUpdater.start`). */
const EVERY_MS = 6 * 60 * 60 * 1000;
/** How often the status is read while a check or download runs. */
const FOLLOW_MS = 500;

export const updateStatus = signal<UpdateStatus>(Updater.status());

/** This build's version, such as `0.2.95-1a2b3c4`, as CI made it; the
 * package's own for builds made outside CI. */
export function appVersion(): string {
  return updateStatus().current || (appInfo().version ?? '');
}

let following: ReturnType<typeof setInterval> | undefined;

/** Reads the status again until nothing runs. */
function follow(): void {
  if (following) return;
  following = setInterval(() => {
    const now = Updater.status();
    updateStatus.set(now);
    if (now.checking || now.progress >= 0) return;
    clearInterval(following);
    following = undefined;
  }, FOLLOW_MS);
}

/** Checks now, downloading what it finds when [download]; an [automatic]
 * check does not download over mobile data. */
export async function checkUpdates(
  download: boolean,
  automatic = false,
): Promise<void> {
  const done = Updater.check(download, automatic);
  updateStatus.set(Updater.status());
  follow();
  await done;
  updateStatus.set(Updater.status());
}

/** Checks now for the settings page: a package this build installs itself
 * is downloaded (`checkAppUpdate`). */
export function checkAppUpdate(): Promise<void> {
  return checkUpdates(Updater.status().canInstall);
}

/** Downloads the release found, as the home page's "Start download". */
export async function downloadUpdate(): Promise<void> {
  const done = Updater.download();
  updateStatus.set(Updater.status());
  follow();
  await done;
  updateStatus.set(Updater.status());
}

/** Closes Lumtub, installs the downloaded update and starts it again
 * (`restartToUpdate`). The installer starts first and waits for Lumtub to
 * end, so a failure leaves Lumtub running as it was. On Android the system's
 * installer asks the user and replaces the running app itself: Lumtub stays
 * open until then, and the package stays for a later launch if they say no. */
export async function restartToUpdate(): Promise<void> {
  const started = await Updater.install(true);
  updateStatus.set(Updater.status());
  if (started && platform.os !== 'android') Application.quit();
}

/** A downloaded package waits for Lumtub to quit; Android's own installer
 * takes its from a click. */
export const installsOnQuit = () =>
  platform.os !== 'android' && updateStatus().readyVersion !== '';

let installing: Promise<unknown> | undefined;

/** The longest a quit waits for the installer to start, in ms. */
const INSTALL_WAIT = 30_000;

/** Starts the installer, once, before Lumtub quits; it waits for the end and
 * does not start Lumtub again. */
export async function installOnQuit(): Promise<void> {
  if (platform.os === 'android' || !Updater.status().readyVersion) return;
  installing ??= Updater.install(false).catch(() => false);
  await Promise.race([
    installing,
    new Promise(done => setTimeout(done, INSTALL_WAIT)),
  ]);
}

/** Closes the home page's notice until there is news. */
export function dismissUpdateNotice(): void {
  Updater.dismiss();
  updateStatus.set(Updater.status());
}

/** Starts the checks: once soon after the start and then every six hours,
 * when either update setting is on. */
export function startUpdates(): void {
  Updater.start();
  updateStatus.set(Updater.status());
  const run = () => {
    if (autoCheckUpdates() || autoUpdateApp())
      void checkUpdates(autoUpdateApp(), true);
  };
  setTimeout(() => (run(), setInterval(run, EVERY_MS)), FIRST_CHECK_MS);
}
