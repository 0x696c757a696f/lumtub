// yt-dlp and Deno, kept current by the Rust side (lib/tool_manager.dart
// `checkUpdates`): checked a few seconds after the start once a day with
// "Check for component updates automatically"; without it only what is
// missing is installed. What Lumtub publishes between releases is looked for
// with it.
import {effect, lifecycle, platform, signal, untracked} from 'nsh';
import {
  Components,
  Diagnostics,
  Logs,
  Published,
  type ComponentStatus,
} from 'lumtub-native';
import {tr} from './l10n';
import {playing} from './nav';
import {autoCheckUpdates} from './preferences';
import {say} from './say';

/** How long after the start the first check runs. */
const FIRST_CHECK_MS = 8000;
/** Waits between the tries for a yt-dlp the first start could not get
 * (`missingYtDlpWaits`), each with up to a fifth of jitter. */
const MISSING_WAITS_MS = [0.5, 1, 2, 4, 8, 15, 15, 15].map(m => m * 60_000);
/** How often an app left open looks again. */
const CHECK_EVERY_MS = 12 * 60 * 60 * 1000;

export const componentStatus = signal<ComponentStatus>(Components.status());
/** Whether the first start still waits for yt-dlp (`_SetupView`). */
export const settingUp = signal(Components.firstRun());
/** What the last check said. */
export const componentsSaid = signal('');

let readySaid = false;

/** Logs once that yt-dlp is there to play with. */
function sayReady(): void {
  const {ytDlp} = Components.status();
  if (readySaid || ytDlp == null) return;
  readySaid = true;
  Logs.write('info', `Components ready · yt-dlp ${ytDlp}`);
}

/** Checks now with [force], else when due. */
export async function checkComponents(force: boolean): Promise<void> {
  componentStatus.set({...Components.status(), checking: true});
  try {
    const said = await Components.check(force, autoCheckUpdates());
    if (said) componentsSaid.set(said);
  } catch (error) {
    componentsSaid.set(error instanceof Error ? error.message : String(error));
  } finally {
    componentStatus.set(Components.status());
    sayReady();
    if (untracked(settingUp)) {
      if (!componentStatus().ytDlp)
        Logs.write('error', `Initialization failed: ${componentsSaid()}`);
      // Offline on the first start: the app opens anyway and yt-dlp is
      // fetched once the network is back.
      settingUp.set(false);
      if (!componentStatus().ytDlp) retryMissing(0);
    }
  }
}

function retryMissing(attempt: number): void {
  const wait = MISSING_WAITS_MS[attempt];
  if (wait == null) return;
  setTimeout(
    async () => {
      if (Components.status().ytDlp != null) return;
      await checkComponents(false);
      retryMissing(attempt + 1);
    },
    wait * (1 + Math.random() / 5),
  );
}

/** Starts the checks. */
export function startComponents(): void {
  sayReady();
  // Hidden with nothing playing, the memory freed goes back to the system,
  // once each time.
  effect(() => {
    if (lifecycle() !== 'background') return;
    untracked(() => {
      if (!playing()) void Diagnostics.releaseMemory();
    });
  });
  // Hidden with nothing playing, Lumtub runs in Windows' efficiency mode.
  effect(() => {
    if (platform.os !== 'windows') return;
    const on = lifecycle() === 'background' && !playing();
    untracked(() => Components.efficiency(on));
  });
  const look = () => {
    void checkComponents(false);
    void Published.check(autoCheckUpdates());
  };
  setTimeout(look, settingUp() ? 0 : FIRST_CHECK_MS);
  setInterval(look, CHECK_EVERY_MS);
}

/** Goes back to the libmpv that came with the app from the next start. */
export function rollBackLibmpv(): void {
  if (!Components.rollBackLibmpv()) return;
  componentStatus.set(Components.status());
  say(tr('Reverted to the built-in libmpv. Restart Lumtub to apply.'));
}

/** Stops using the newest yt-dlp from the next start. */
export function rollBackYtDlp(): void {
  if (!Components.rollBack()) return;
  componentStatus.set(Components.status());
  say(tr('Reverted to the previous yt-dlp. Restart Lumtub to apply.'));
}
