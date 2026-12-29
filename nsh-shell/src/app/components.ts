// yt-dlp and Deno, kept current by the Rust side (lib/tool_manager.dart
// `checkUpdates`): checked a few seconds after the start once a day with
// "Check for component updates automatically", and always when one is
// missing. What Lumtub publishes between releases is looked for with it.
import {signal, untracked} from 'nsh';
import {Components, Logs, Published, type ComponentStatus} from 'lumtub-native';
import {tr} from './l10n';
import {autoCheckUpdates} from './preferences';
import {say} from './say';

/** How long after the start the first check runs. */
const FIRST_CHECK_MS = 8000;
/** How often an app left open looks again. */
const CHECK_EVERY_MS = 12 * 60 * 60 * 1000;

export const componentStatus = signal<ComponentStatus>(Components.status());
/** Whether the first start still waits for yt-dlp (`_SetupView`). */
export const settingUp = signal(Components.firstRun());
/** What went wrong installing the components for the first time, a
 * message; empty while nothing did. */
export const setupError = signal('');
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
  const now = Components.status();
  if (!force && !autoCheckUpdates() && now.ytDlp != null && now.deno != null)
    return;
  componentStatus.set({...now, checking: true});
  try {
    const said = await Components.check(force);
    if (said) componentsSaid.set(said);
  } catch (error) {
    componentsSaid.set(error instanceof Error ? error.message : String(error));
  } finally {
    componentStatus.set(Components.status());
    sayReady();
    if (untracked(settingUp)) {
      if (!componentStatus().ytDlp)
        Logs.write('error', `Initialization failed: ${componentsSaid()}`);
      setupError.set(componentStatus().ytDlp ? '' : componentsSaid());
      settingUp.set(!componentStatus().ytDlp);
    }
  }
}

/** Starts the checks. */
export function startComponents(): void {
  sayReady();
  const look = () => {
    void checkComponents(false);
    void Published.check(autoCheckUpdates());
  };
  setTimeout(look, settingUp() ? 0 : FIRST_CHECK_MS);
  setInterval(look, CHECK_EVERY_MS);
}

/** Tries the first installation again. */
export function retrySetup(): void {
  setupError.set('');
  void checkComponents(true);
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
