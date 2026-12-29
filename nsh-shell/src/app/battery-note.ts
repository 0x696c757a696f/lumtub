// Once ever, when the app was left while a video was open on Android: a
// note that some phones close apps playing in the background, with Allow
// (lib/app/app_controller.dart `_noteBackgroundPlay`).
import {effect, lifecycle, platform, signal, Storage, untracked} from 'nsh';
import {Power} from 'lumtub-native';
import {tv} from './tv';
import {tr} from './l10n';
import {queueSay} from './say';

const KEY = 'batteryAsked';

/** A video plays now, not only is open; kept by the watch page. */
export const videoRunning = signal(false);

/** Starts watching for the app being left while a video is open. */
export function startBatteryNote(): void {
  if (platform.os !== 'android' || tv()) return;
  let pending = false;
  let asked = false;
  void Storage.getItem(KEY).then(kept => {
    asked = kept === 'true';
  });
  effect(() => {
    const now = lifecycle();
    if (asked) return;
    if (now === 'background') {
      pending = untracked(videoRunning);
      return;
    }
    if (!pending) return;
    pending = false;
    asked = true;
    void Storage.setItem(KEY, 'true');
    if (Power.unrestricted()) return;
    queueSay(
      tr(
        'Some phones close apps playing in the background to save battery. Let Lumtub run without battery limits so playback is not cut off.',
      ),
      {label: tr('Allow'), run: () => void Power.askUnrestricted()},
    );
  });
}
