// The system's share sheet (lib/system_env.dart `shareText`), where the
// phone has one: Android's chooser, iOS's activity sheet.
import {Clipboard} from 'nsh';
import {Share} from 'nsh-extra';
import {tr} from './l10n';
import {say} from './say';

/** Hands [url] to the share sheet, or copies it where there is none or it
 * could not open (`shareText`, then the copy `player_controls.dart` makes). */
export async function shareLink(url: string): Promise<void> {
  try {
    if (await Share.available()) {
      await Share.show({url});
      return;
    }
  } catch {
    // Not opened: the link is copied instead.
  }
  await Clipboard.writeText(url);
  say(tr('Link copied'));
}
