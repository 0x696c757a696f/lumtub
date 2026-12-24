// Which video codecs are never picked (`pickDisabledCodecs`).

import {Formats} from 'lumtub-native';
import {tr} from './l10n';
import {formatStatus, useFormats} from './preferences';
import {say} from './say';

/** Said where H.264 cannot be disabled (`h264NeededNote`). */
export const H264_NEEDED =
  'VP9 and AV1 are not decoded in hardware here, so H.264 cannot be disabled, or every video would be decoded on the CPU';

/** Turns off [codecs] and no others, or says why they cannot all be; true
 * when it did. */
export function disableCodecs(codecs: string[]): boolean {
  const why = Formats.refusal(formatStatus().disabled, codecs);
  if (why === '') {
    useFormats({disabled: codecs});
    return true;
  }
  say(
    why === 'h264'
      ? tr(H264_NEEDED)
      : tr('Keep at least one of H.264, VP9 and AV1, or no video can play'),
  );
  return false;
}
