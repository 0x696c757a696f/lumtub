import {Picker} from 'nsh';
import {saveExport} from '../app/save-export';
import {YouTube} from 'lumtub-native';
import {fillPictures, followAll, follows} from '../app/follows';
import {tr, trFileMessage} from '../app/l10n';

/** The largest file taken as a follow list export, as the core reads it. */
const MAX_FILE = 20 << 20;

/** Asks for a NewPipe, FreeTube or Google Takeout file, follows its
 * channels and says what happened (lib/ui/pages/subscription_import_dialog.dart
 * `importSubscriptionsFromFile`); none when the pick was cancelled. The file
 * is read here and goes nowhere else. */
export async function importFollows(): Promise<string | null> {
  let picked;
  try {
    picked = await Picker.pickFiles({
      filters: [
        {
          name: tr('Subscription export'),
          extensions: ['json', 'db', 'csv', 'opml', 'xml', 'txt'],
        },
      ],
      maxSize: MAX_FILE,
    });
  } catch {
    return tr('Could not open the file');
  }
  const file = picked[0];
  if (!file) return null;
  if (file.status === 'tooLarge' || !file.file)
    return tr(
      'That file is too large to be a subscription export (over {0} MB)',
      MAX_FILE >> 20,
    );
  let found;
  try {
    found = await YouTube.importFollows(
      new Uint8Array(await file.file.arrayBuffer()),
    );
  } catch {
    return tr('Could not open the file');
  }
  if (found.channels.length === 0) {
    return tr(
      'No YouTube channels were found in this file. Use a NewPipe, FreeTube or Google Takeout subscriptions export.',
    );
  }
  const outcome = followAll(found.channels);
  void fillPictures();
  return tr(
    'Imported: {0} added, {1} already followed, {2} skipped',
    outcome.added,
    outcome.already,
    found.skipped + found.channels.length - outcome.added - outcome.already,
  );
}

/** Saves the followed channels as a NewPipe file in the download folder
 * and says where, or why not. */
export async function exportFollows(): Promise<string> {
  const channels = follows();
  if (channels.length === 0) return tr('No followed channels to export');
  try {
    const path = await saveExport(
      await YouTube.exportFollows(
        channels.map(c => c.id),
        channels.map(c => c.name),
      ),
    );
    return path
      ? `${tr('Exported {0} channels', channels.length)}\n${path}`
      : '';
  } catch (e) {
    return tr('Export failed: {0}', trFileMessage(e));
  }
}
