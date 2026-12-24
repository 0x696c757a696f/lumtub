import {Text, View} from 'nsh';
import {Input} from 'nsh/base';
import {tvControl} from '../app/tv';
import {control, display, space, type} from './tokens';

/** A labelled text field of a dialog (Flutter's `TextField` with a
 * `labelText`, helper and error text): one line, or several for a code,
 * its characters hidden for a password. */
export function TextField(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  onSubmit?: () => void;
  help?: string;
  error?: string;
  placeholder?: string;
  secret?: boolean;
  lines?: number;
  disabled?: boolean;
  autoFocus?: boolean;
  /** At most so many digits, in large type wide apart: a PIN. */
  digits?: number;
  /** No [label] above the field: its placeholder says what it is for. */
  bare?: boolean;
  /** In the system's monospace face. */
  code?: boolean;
}) {
  return (
    <View style={{gap: space.xs}}>
      <If when={!props.bare}>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {props.label}
        </Text>
      </If>
      <Input
        {...tvControl({
          arrows: (props.lines ?? 1) > 1 ? 'none' : 'upDown',
          off: () => props.disabled,
        })}
        value={props.value}
        placeholder={props.placeholder}
        accessibilityLabel={props.label}
        masked={props.secret}
        multiline={(props.lines ?? 1) > 1}
        disabled={props.disabled}
        autoFocus={props.autoFocus}
        autoCorrect={false}
        keyboardType={props.digits ? 'number-pad' : undefined}
        maxLength={props.digits}
        onChange={e => props.onChange(e.value)}
        onSubmit={() => props.onSubmit?.()}
        class={`bg-field border rounded-(--radius) text-foreground placeholder:text-muted-foreground focus:border-ring ${props.error ? 'border-destructive' : 'border-input'}`}
        style={{
          height: control.field + 24 * ((props.lines ?? 1) - 1),
          paddingHorizontal: space.md,
          paddingVertical: (props.lines ?? 1) > 1 ? space.sm : undefined,
          fontSize: props.digits ? display.sm : type.title,
          letterSpacing: props.digits ? space.sm : undefined,
          fontFamily: props.code ? 'monospace' : undefined,
        }}
      />
      <If when={props.help}>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {props.help}
        </Text>
      </If>
      <If when={props.error}>
        <Text
          role="alert"
          class="text-destructive"
          style={{fontSize: type.caption}}
        >
          {props.error}
        </Text>
      </If>
    </View>
  );
}
