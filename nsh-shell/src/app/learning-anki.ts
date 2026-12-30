// Words of the vocabulary book sent to Anki (lib/ui/learning/anki_send.dart
// `sendWordsToAnki`).
import {LearningExport} from 'lumtub-native';
import {tr, trMessage} from './l10n';
import {say} from './say';

/** What is said of [count] cards added to Anki. */
export const sentToAnki = (count: number) =>
  count === 0
    ? tr('Nothing new: these words are in the Lumtub deck already')
    : tr('{0} words added to the Lumtub deck in Anki', count);

/** Sends the cards [keys] to Anki, and says how it went. */
export async function sendToAnki(keys: string[]): Promise<void> {
  try {
    say(sentToAnki(await LearningExport.ankiSend(keys)));
  } catch (error) {
    // Long enough to read what to do about it.
    say(trMessage(error), undefined, 10_000);
  }
}
