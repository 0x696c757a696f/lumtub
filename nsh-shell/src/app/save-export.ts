// Where an export goes (lib/save_file.dart): the share sheet on phones, the
// save dialog on desktops, the download folder where that cannot open.
import {FileDialog} from 'nsh/desktop';
import {LocalFiles} from 'lumtub-native';
import {Share} from 'nsh-extra';
import {touchFirst} from './form';

/** Hands out the export written at [made]; the path it was saved at, or
 * nothing when it went to the share sheet or the dialog was cancelled. */
export async function saveExport(made: string): Promise<string | undefined> {
  if (touchFirst) {
    await Share.show({files: [made]});
    return undefined;
  }
  const name = made.split(/[\\/]/).pop() ?? made;
  const extension = name.slice(name.lastIndexOf('.') + 1);
  const to = await FileDialog.saveFile({
    fileName: name,
    filters: [{name: extension.toUpperCase(), extensions: [extension]}],
  }).catch(() => '');
  return to === null ? undefined : LocalFiles.saveExport(made, to);
}
