import {AlertDialog} from 'nsh/base';
import {tr} from '../app/l10n';

/** Asks whether to go on, with Cancel and [action] (`AlertDialog` of
 * Flutter's `confirmDialog`); true when [action] is chosen. */
export async function confirm(
  title: string,
  description: string,
  action: string,
  destructive = true,
): Promise<boolean> {
  const answer = await AlertDialog.show({
    title,
    description,
    actions: [
      {id: 'cancel', label: tr('Cancel'), role: 'cancel'},
      {id: 'ok', label: action, role: destructive ? 'destructive' : 'default'},
    ],
    closeOnEscape: true,
  });
  return answer.action === 'ok';
}
