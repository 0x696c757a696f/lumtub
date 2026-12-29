// Asks now and then whether to support Lumtub, and once for a star on
// GitHub (lib/ui/app_shell.dart `_askForSupport`, lib/ui/pages/support_page.dart
// `askForSupport`, `askForStar`); the timing is kept by `Reminder`.
import {cleanup, effect, lifecycle, openUrl, untracked} from 'nsh';
import {Reminder} from 'lumtub-native';
import {tr} from './l10n';
import {navigate, page, playing} from './nav';
import {AlertDialog} from '../ui';
import {dialogOpen} from '../ui/Modal';

const REPOSITORY = 'https://github.com/0x696c757a696f/lumtub';
/** How often it is looked at whether to ask. */
const CHECK_EVERY = 3 * 60_000;

/** The local day as `YYYY-M-D`. */
function today(now: Date): string {
  return `${now.getFullYear()}-${now.getMonth() + 1}-${now.getDate()}`;
}

/** Asks for support or a star when it is due, and only while nothing
 * plays; answering in any way counts as asked. */
export async function askForSupport(): Promise<void> {
  const now = new Date();
  Reminder.used(now.getTime(), today(now));
  if (playing()) return;
  // Nor over a dialog or a page opened from another, nor in a window not
  // being looked at.
  const at = untracked(page);
  if (untracked(dialogOpen) || untracked(lifecycle) !== 'active') return;
  if (at.name === 'support' || (at.name === 'settings' && (at.sub || at.own)))
    return;
  const kind = Reminder.due(now.getTime());
  if (!kind) return;
  Reminder.asked(kind, now.getTime());
  if (kind === 'star') {
    const answer = await AlertDialog.show({
      title: tr('Enjoying Lumtub?'),
      description: tr(
        'A star on GitHub costs nothing and helps more people find Lumtub. This is the only time it asks.',
      ),
      actions: [
        {id: 'close', label: tr('Close'), role: 'cancel'},
        {id: 'star', label: tr('Star it on GitHub'), role: 'default'},
      ],
      closeOnEscape: true,
    });
    if (answer.action === 'star') void openUrl(REPOSITORY);
    return;
  }
  const answer = await AlertDialog.show({
    title: tr('Enjoying Lumtub?'),
    description: tr(
      'Lumtub is free and open source, with no ads and no tracking. If it is useful to you, a donation helps keep it maintained and keep up with changes on YouTube. This comes up at most once every two months.',
    ),
    actions: [
      {id: 'off', label: tr("Don't ask again"), role: 'cancel'},
      {id: 'later', label: tr('Later'), role: 'cancel'},
      {id: 'support', label: tr('Support'), role: 'default'},
    ],
    closeOnEscape: true,
  });
  if (answer.action === 'off') Reminder.setEnabled(false);
  if (answer.action === 'support') navigate({name: 'support'});
}

/** Counts today as a day of use and looks every few minutes whether to ask. */
export function startSupportReminder(): void {
  effect(() => {
    // Nobody is asked while the app is out of sight.
    if (lifecycle() === 'background') return;
    const now = new Date();
    Reminder.used(now.getTime(), today(now));
    const timer = setInterval(() => void askForSupport(), CHECK_EVERY);
    cleanup(() => clearInterval(timer));
  });
}
