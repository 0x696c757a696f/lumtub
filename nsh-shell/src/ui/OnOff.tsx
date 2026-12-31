import {Switch} from 'nsh/base';
import {Switch as M3Switch} from 'nsh-m3';
import {rtl} from '../app/l10n';
import {tv, tvControl} from '../app/tv';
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
  /** Drawn at four fifths, held at its end (a settings row's). */
  small?: boolean;
  onChange: (on: boolean) => void;
}) {
  const small = () =>
    props.small
      ? {transform: [{scale: 0.8}], transformOrigin: rtl() ? 'left' : 'right'}
      : undefined;
  return (
    <If
      when={m3Look() && !tv()}
      else={
        <Switch
          {...(props.inRow
            ? undefined
            : tvControl({off: () => props.disabled}))}
          focusable={!props.inRow}
          accessibilityElementsHidden={props.inRow}
          class="rounded-full focus-visible:ring-2 focus-visible:ring-ring"
          // Material's 52 by 32 track with a white thumb of one size (24),
          // pressable as far as a finger needs.
          hitSlop={fingers() && !props.disabled ? slopFor(32) : undefined}
          checked={props.checked}
          disabled={props.disabled}
          accessibilityLabel={props.inRow ? undefined : props.label}
          onChange={e => props.onChange(e.checked)}
          trackClass={`w-13 h-8 rounded-full bg-switch-off checked:bg-primary justify-center px-1 disabled:opacity-40 ${moving('transition-colors')}`}
          style={small()}
          thumbClass={`w-6 h-6 rounded-full bg-on-video checked:translate-x-5 ${moving('transition-transform')}`}
        />
      }
    >
      <M3Switch
        focusable={!props.inRow}
        accessibilityElementsHidden={props.inRow}
        class={M3_RING}
        style={small()}
        checked={props.checked}
        disabled={props.disabled}
        accessibilityLabel={props.inRow ? undefined : props.label}
        onChange={e => props.onChange(e.checked)}
      />
    </If>
  );
}
