// A checkbox (Flutter's Checkbox / CheckboxListTile): the box alone, or a
// row whose whole width ticks it when it has children.
import type {JSX} from 'nsh';
import {Checkbox} from 'nsh/base';
import {Checkbox as M3Checkbox} from 'nsh-m3';
import {Icon} from './Icon';
import {M3_RING, m3Look} from './m3';
import {BUTTON_LAYER, fingerSize, space} from './tokens';

export function Tick(props: {
  checked: boolean;
  label: string;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
  children?: JSX.Element;
}) {
  return (
    <If
      when={m3Look()}
      else={
        <Checkbox
          checked={props.checked}
          disabled={props.disabled}
          accessibilityLabel={props.label}
          onChange={e => props.onChange(e.checked)}
          class={`rounded-(--radius-lg) ${BUTTON_LAYER} ${fingerSize()} focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-38`}
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.md,
            paddingVertical: space.xs,
            paddingHorizontal: space.sm,
            flexShrink: 1,
          }}
          indicatorClass="w-4.5 h-4.5 rounded-sm border-[1.5px] border-muted-foreground checked:bg-foreground checked:border-foreground items-center justify-center"
          indicator={
            <If when={props.checked}>
              <Icon name="check" size={14} tone="background" />
            </If>
          }
        >
          {props.children}
        </Checkbox>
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
