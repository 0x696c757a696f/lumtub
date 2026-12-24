// A checkbox (Flutter's Checkbox): the box alone, or a row whose whole
// width ticks it when it has children; and the marks of a row that is one
// itself.
import {type JSX, View} from 'nsh';
import {Checkbox as M3Checkbox} from 'nsh-m3';
import {tv} from '../app/tv';
import {Icon} from './Icon';
import {RippleButton} from './Ripple';
import {M3_RING, m3Look} from './m3';
import {BUTTON_LAYER, fingerSize, space} from './tokens';

/** The ring of a choice of one, full when it is the one (Material's
 * `Radio`), in a row that says itself which is chosen. */
export function RadioMark(props: {on: boolean}) {
  const ink = () => (m3Look() ? 'primary' : 'foreground');
  return (
    <View
      class={`rounded-full border-2 ${props.on ? `border-${ink()}` : 'border-muted-foreground'}`}
      style={{
        width: 20,
        height: 20,
        alignItems: 'center',
        justifyContent: 'center',
      }}
    >
      <If when={props.on}>
        <View
          class={`bg-${ink()} rounded-full`}
          style={{width: 10, height: 10}}
        />
      </If>
    </View>
  );
}

/** The box alone, in a row that says itself what is ticked. */
export function TickBox(props: {checked: boolean; disabled?: boolean}) {
  const ink = () => (m3Look() ? 'primary' : 'foreground');
  return (
    <View
      class={`w-4.5 h-4.5 rounded-sm border-[1.5px] items-center justify-center ${props.checked ? `bg-${ink()} border-${ink()}` : 'border-muted-foreground'} ${props.disabled ? 'opacity-38' : ''}`}
    >
      <If when={props.checked}>
        <Icon
          name="check"
          size={14}
          tone={m3Look() ? 'primary-foreground' : 'background'}
        />
      </If>
    </View>
  );
}

export function Tick(props: {
  checked: boolean;
  label: string;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
  children?: JSX.Element;
}) {
  return (
    <If
      when={m3Look() && !tv()}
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
          <TickBox checked={props.checked} />
          {props.children}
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
