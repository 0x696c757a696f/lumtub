// A checkbox (Flutter's Checkbox / CheckboxListTile): the box alone, or a
// row whose whole width ticks it when it has children.
import {type JSX, View} from 'nsh';
import {Checkbox as M3Checkbox} from 'nsh-m3';
import {Icon} from './Icon';
import {RippleButton} from './Ripple';
import {M3_RING, m3Look} from './m3';
import {BUTTON_LAYER, fingerSize, space} from './tokens';

export function Tick(props: {
  checked: boolean;
  label: string;
  disabled?: boolean;
  /** The box after the words, as a `CheckboxListTile`'s. */
  trailing?: boolean;
  onChange: (checked: boolean) => void;
  children?: JSX.Element;
}) {
  const box = () => (
    <View
      class={`w-4.5 h-4.5 rounded-sm border-[1.5px] items-center justify-center ${props.checked ? 'bg-foreground border-foreground' : 'border-muted-foreground'}`}
    >
      <If when={props.checked}>
        <Icon name="check" size={14} tone="background" />
      </If>
    </View>
  );
  return (
    <If
      when={m3Look() && !props.trailing}
      else={
        <RippleButton
          role="checkbox"
          accessibilityState={{checked: props.checked}}
          disabled={props.disabled}
          accessibilityLabel={props.label}
          onPress={() => props.onChange(!props.checked)}
          class={`rounded-(--radius-lg) ${BUTTON_LAYER} ${fingerSize()} focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-38`}
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.md,
            paddingVertical: space.xs,
            paddingHorizontal: space.sm,
            flexShrink: 1,
          }}
        >
          <If when={!props.trailing}>{box()}</If>
          {props.children}
          <If when={props.trailing}>{box()}</If>
        </RippleButton>
      }
    >
      <M3Checkbox
        class={`${M3_RING} ${fingerSize()}`}
        checked={props.checked}
        disabled={props.disabled}
        accessibilityLabel={props.label}
        onChange={e => props.onChange(e.checked)}
      >
        {props.children}
      </M3Checkbox>
    </If>
  );
}
