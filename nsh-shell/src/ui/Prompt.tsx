import {signal} from 'nsh';
import {Button} from './Button';
import {dismiss, Modal} from './Modal';
import {TextField} from './TextField';
import {tr} from '../app/l10n';

/** A dialog's width that asks for a name (Material's least), for something
 * with a line of help (`_PromptDialog`), and for an address or a list
 * (`TextEditDialog`). */
const NAME_WIDTH = 280;
const HELP_WIDTH = 468;
const EDIT_WIDTH = 568;

/** A dialog asking for a text: [onDone] gets it when confirmed, nothing when
 * cancelled. A name is asked in a field that shows its [label] while empty
 * (`promptText`), a setting in a wider one that shows [hint]
 * (`TextEditDialog`); [labelled] keeps the label on the field's outline.
 * [help] and [error] say something under it as it is typed; [digits] makes
 * it a PIN of at most so many. */
export function Prompt(props: {
  title: string;
  label: string;
  hint?: string;
  labelled?: boolean;
  confirm: string;
  initial?: string;
  digits?: number;
  /** Asks for a number that may have a fraction. */
  decimal?: boolean;
  lines?: number;
  code?: boolean;
  /** Confirms with a button of words alone, as a setting does. */
  plain?: boolean;
  help?: (text: string) => string;
  error?: (text: string) => string;
  onDone: (text?: string) => void;
}) {
  const text = signal(props.initial ?? '');
  const setting = props.hint !== undefined;
  return (
    <Modal
      open
      title={props.title}
      width={setting ? EDIT_WIDTH : props.help ? HELP_WIDTH : NAME_WIDTH}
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
            variant={props.plain || setting ? 'ghost' : 'primary'}
            onPress={() => dismiss(() => props.onDone(text()))}
          />
        </>
      }
    >
      <TextField
        label={props.label}
        placeholder={
          props.digits || props.labelled
            ? undefined
            : (props.hint ?? props.label)
        }
        bare={!props.digits && !props.labelled}
        value={text()}
        digits={props.digits}
        decimal={props.decimal}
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
