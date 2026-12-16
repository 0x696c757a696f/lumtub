// A checkbox (Flutter's Checkbox / CheckboxListTile): the box alone, or a
// row whose whole width ticks it when it has children.
import type {JSX} from 'nsh';
import {Checkbox} from 'nsh/base';
import {Icon} from './Icon';
import {space} from './tokens';

export function Tick(props: {
  checked: boolean;
  label: string;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
  children?: JSX.Element;
}) {
  return (
    <Checkbox
      checked={props.checked}
      disabled={props.disabled}
      accessibilityLabel={props.label}
      onChange={e => props.onChange(e.checked)}
      class="rounded-(--radius-lg) hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50"
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.md,
        paddingVertical: space.xs,
        paddingHorizontal: space.sm,
        flexShrink: 1,
      }}
      indicatorClass="w-[18px] h-[18px] rounded-sm border-2 border-muted-foreground checked:bg-primary checked:border-primary items-center justify-center"
      indicator={
        <If when={props.checked}>
          <Icon name="check" size={14} tone="primary-foreground" />
        </If>
      }
    >
      {props.children}
    </Checkbox>
  );
}
