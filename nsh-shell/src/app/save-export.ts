// Where an export goes (lib/save_file.dart): the system's document picker on
// Android, the share sheet on iPhone and iPad, the save dialog on desktops,
// the download folder where that cannot open.
import {platform} from 'nsh';
import {FileDialog} from 'nsh/desktop';
import {LocalFiles} from 'lumtub-native';
import {Share} from 'nsh-extra';
import {touchFirst} from './form';

/** Hands out the export written at [made]; the path it was saved at (its
 * name on Android, whose picker gives no path), or nothing when it went to
 * the share sheet or the dialog was cancelled. */
export async function saveExport(made: string): Promise<string | undefined> {
  const name = made.split(/[\\/]/).pop() ?? made;
  if (platform.os === 'android') {
    try {
      return (await LocalFiles.saveDocument(made)) ? name : undefined;
    } catch {
      // No picker, as on many TVs: shared instead.
    }
  }
  if (touchFirst) {
    await Share.show({files: [made]});
    return undefined;
  }
  const extension = name.slice(name.lastIndexOf('.') + 1);
  const to = await FileDialog.saveFile({
    fileName: name,
    filters: [{name: extension.toUpperCase(), extensions: [extension]}],
  }).catch(() => '');
  return to === null ? undefined : LocalFiles.saveExport(made, to);
}
