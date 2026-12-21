// What the player last said about decoding the video playing, for
// Settings' decoding status (lib/app/picture_health.dart
// `inspectCurrentDecoder`): read half a second after a video starts, and
// again when Detect is pressed.

import {signal} from 'nsh';
import {tr} from './l10n';
import type {PlayerFigures} from '../features/player-stats';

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
