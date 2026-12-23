import {signal} from 'nsh';
import {Button} from './Button';
import {dismiss, Modal} from './Modal';
import {TextField} from './TextField';
import {tr} from '../app/l10n';

/** A dialog asking for one line of text (`promptText`, `TextEditDialog`):
 * [onDone] gets the text when confirmed, nothing when cancelled. [help]
 * and [error] say something under the field as it is typed; [digits] makes
 * it a PIN of at most so many. */
export function Prompt(props: {
  title: string;
  label: string;
  confirm: string;
  initial?: string;
  digits?: number;
  help?: (text: string) => string;
  error?: (text: string) => string;
  onDone: (text?: string) => void;
}) {
  const text = signal(props.initial ?? '');
  return (
    <Modal
      open
      title={props.title}
      onClose={() => props.onDone()}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(() => props.onDone())}
          />
          <Button
            label={props.confirm}
            variant="primary"
            onPress={() => dismiss(() => props.onDone(text()))}
          />
        </>
      }
    >
      <TextField
        label={props.label}
        value={text()}
        digits={props.digits}
        help={props.help?.(text())}
        error={props.error?.(text())}
        onChange={text.set}
        onSubmit={() => dismiss(() => props.onDone(text()))}
        autoFocus
      />
    </Modal>
  );
}
