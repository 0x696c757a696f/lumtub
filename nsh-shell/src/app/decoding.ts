// What the player last said about decoding the video playing, for
// Settings' decoding status (lib/app/picture_health.dart
// `inspectCurrentDecoder`): read half a second after a video starts, and
// again when Detect is pressed.

import {signal} from 'nsh';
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
