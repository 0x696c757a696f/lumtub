import {signal} from 'nsh';
import {Button} from './Button';
import {dismiss, Modal} from './Modal';
import {TextField} from './TextField';
import {tr} from '../app/l10n';

/** A dialog's width with room for an address or a list
 * (`TextEditDialog`). */
const EDIT_WIDTH = 568;

/** A dialog asking for a text (`promptText`, `TextEditDialog`): [onDone]
 * gets it when confirmed, nothing when cancelled. The empty field shows
 * [hint], or its [label]. [help] and [error] say something under it as it
 * is typed; [digits] makes it a PIN of at most so many. */
export function Prompt(props: {
  title: string;
  label: string;
  hint?: string;
  confirm: string;
  initial?: string;
  digits?: number;
  lines?: number;
  code?: boolean;
  help?: (text: string) => string;
  error?: (text: string) => string;
  onDone: (text?: string) => void;
}) {
  const text = signal(props.initial ?? '');
  return (
    <Modal
      open
      title={props.title}
      width={props.hint === undefined ? undefined : EDIT_WIDTH}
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
        placeholder={props.digits ? undefined : (props.hint ?? props.label)}
        bare={!props.digits}
        value={text()}
        digits={props.digits}
        lines={props.lines}
        code={props.code}
        help={props.help?.(text())}
        error={props.error?.(text())}
        onChange={text.set}
        onSubmit={() =>
          props.lines ? undefined : dismiss(() => props.onDone(text()))
        }
        autoFocus
      />
    </Modal>
  );
}
