import {Switch} from 'nsh/base';
import {Switch as M3Switch} from 'nsh-m3';
import {M3_RING, m3Look} from './m3';
import {fingers, moving, slopFor} from './tokens';

/** A switch (Flutter's Switch), named [label] for screen readers; nsh-m3's
 * in the Legacy look, which drags its thumb with the pointer. */
export function OnOff(props: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  /** It stands in a row that turns it, and has the name and the focus
   * for it. */
  inRow?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <If
      when={m3Look()}
      else={
        <Switch
          focusable={!props.inRow}
          // Material's 52 by 32 track with a white thumb of one size (24),
          // pressable as far as a finger needs.
          hitSlop={fingers() ? slopFor(32) : undefined}
          checked={props.checked}
          disabled={props.disabled}
          accessibilityLabel={props.inRow ? undefined : props.label}
          onChange={e => props.onChange(e.checked)}
          trackClass={`w-13 h-8 rounded-full bg-foreground/12 checked:bg-primary justify-center px-1 disabled:opacity-40 ${moving('transition-colors')}`}
          thumbClass={`w-6 h-6 rounded-full bg-on-video checked:translate-x-5 ${moving('transition-transform')}`}
        />
      }
    >
      <M3Switch
        focusable={!props.inRow}
        class={M3_RING}
        checked={props.checked}
        disabled={props.disabled}
        accessibilityLabel={props.inRow ? undefined : props.label}
        onChange={e => props.onChange(e.checked)}
      />
    </If>
  );
}
