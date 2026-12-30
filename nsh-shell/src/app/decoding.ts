// What the player last said about decoding the video playing, for
// Settings' decoding status (lib/app/picture_health.dart
// `inspectCurrentDecoder`): read half a second after a video starts, and
// again when Detect is pressed.

import {signal, Storage} from 'nsh';
import {Formats} from 'lumtub-native';
import {tr} from './l10n';
import {queueSay, say} from './say';
import type {PlayerFigures} from '../features/player-stats';

/** How long the long note stays, in milliseconds. */
const LONG_NOTE = 15_000;

export const decoding = signal<PlayerFigures | null>(null);

let asker: (() => void) | undefined;

/** Has the player playing now answer [decoding] when [inspect] asks;
 * undefined when it goes away. */
export function askDecodingWith(ask: (() => void) | undefined): void {
  asker = ask;
}

/** Asks the player playing now for its figures; false with none. */
export function inspect(): boolean {
  asker?.();
  return asker !== undefined;
}

/** "Decoding: av1 · vaapi" for the video playing, empty before the player
 * has answered. */
export function decodingLine(): string {
  const now = decoding();
  if (now === null) return '';
  const hwdec = now.hwdec?.trim() ?? '';
  return tr(
    'Decoding: {0} · {1}',
    now.codec?.toLowerCase() ?? tr('Not verified yet'),
    hwdec === '' || hwdec === 'no' || hwdec === 'none'
      ? tr('Software decoding verified')
      : hwdec,
  );
}

/** Warns of quality [height], just chosen, when nothing here decodes it
 * well; that no codec left reaches it only when chosen [asDefault]
 * (`setMaxHeight`). */
export function warnOfQuality(height: number, asDefault = false): void {
  const warning = Formats.qualityWarning(height);
  if (warning === 'software')
    say(
      tr(
        'This PC cannot decode VP9 or AV1 in hardware, so 1440p and 4K are decoded on the CPU and use a lot of it',
      ),
    );
  else if (warning === 'disabled' && asDefault)
    say(tr('VP9 and AV1 are both disabled, and H.264 stops at 1080p'));
}

const TOLD_KEY = 'softwareQualityTold';

/** Once ever, why automatic quality keeps to 1080p on a device that decodes
 * neither VP9 nor AV1 in hardware (`softwareQualityNotes`). */
export async function noteSoftwareQuality(): Promise<void> {
  if ((await Storage.getItem(TOLD_KEY)) === 'true') return;
  await Storage.setItem(TOLD_KEY, 'true');
  queueSay(
    tr(
      "Automatic quality stays at 1080p: this device can't decode VP9 or AV1 in hardware, and YouTube has nothing else above 1080p. You can still pick a higher quality or Quality first; it is then decoded in software, which uses more battery and gets warmer.",
    ),
    undefined,
    LONG_NOTE,
  );
}
