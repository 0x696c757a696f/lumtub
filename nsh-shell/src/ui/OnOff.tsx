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
  onChange: (on: boolean) => void;
}) {
  return (
    <If
      when={m3Look()}
      else={
        <Switch
          // The 40 by 24 track, pressable as far as a finger needs.
          hitSlop={fingers() ? slopFor(24) : undefined}
          checked={props.checked}
          disabled={props.disabled}
          accessibilityLabel={props.label}
          onChange={e => props.onChange(e.checked)}
          trackClass={`w-10 h-6 rounded-full bg-input checked:bg-primary justify-center px-0.5 ${moving('transition-colors')}`}
          thumbClass={`w-5 h-5 rounded-full bg-background checked:translate-x-4 ${moving('transition-transform')}`}
        />
      }
    >
      <M3Switch
        class={M3_RING}
        checked={props.checked}
        disabled={props.disabled}
        accessibilityLabel={props.label}
        onChange={e => props.onChange(e.checked)}
      />
    </If>
  );
}
