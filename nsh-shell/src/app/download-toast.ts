// "Downloaded: {title}" with "Show in folder" when a download ends
// (lib/ui/app_shell.dart `finishedDownloads`). The Rust side keeps what
// ended since the last look; this looks every few seconds while a
// download is queued or running, and stops when none is.
import {effect, lifecycle, signal} from 'nsh';
import {Downloads} from 'lumtub-native';
import {touchFirst} from './form';
import {tr} from './l10n';
import {queueSay} from './say';

/** How often the downloads are looked at while some run, in milliseconds. */
const EVERY_MS = 2500;

const watching = signal(false);
let started = false;

/** Whether a download is queued or running, as far as the last look saw. */
export const downloadsRunning = (): boolean => watching();

/** Says each download that ended since the last look, and whether any is
 * still queued or running. */
function look(): boolean {
  const running = Downloads.list().items.some(
    i => i.status === 'queued' || i.status === 'downloading',
  );
  // Asked after the list: one that ends in between is still told.
  for (const done of Downloads.takeFinished()) {
    queueSay(
      tr('Downloaded: {0}', done.title),
      // Phones have no folder to show it in.
      touchFirst
        ? undefined
        : {label: tr('Show in folder'), run: () => Downloads.reveal(done.file)},
    );
  }
  return running;
}

/** Starts watching the downloads, after one is added, resumed or left
 * running from the last start. It looks again after the window was hidden,
 * and not while it is. */
export function watchDownloads(): void {
  if (watching() || !look()) return;
  watching.set(true);
  if (started) return;
  started = true;
  effect(() => {
    if (!watching() || lifecycle() === 'background') return;
    look();
    const timer = setInterval(() => {
      if (look()) return;
      watching.set(false);
      clearInterval(timer);
    }, EVERY_MS);
    return () => clearInterval(timer);
  });
}
