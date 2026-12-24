import {Text, View} from 'nsh';
import {tv} from '../app/tv';
import {Choice} from './Choice';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {ButtonMenu, TickMenuItem} from './Menu';
import {createRipple} from './Ripple';
import {fingerMargin, slopFor, space, STATE_LAYER, type} from './tokens';

/** A choice shown as words after their icon, with no frame, which opens a
 * menu of the others (the Flutter app's `LengthMenu`, `SortMenu`). The
 * first item is the "any" one unless [plain]: another is tinted. A TV's is
 * a stop of the remote like its page's other filters. */
export function TextMenu(props: {
  label: string;
  icon: IconName;
  items: {value: string; title: string}[];
  value: string;
  plain?: boolean;
  onChange: (value: string) => void;
}) {
  const title = () =>
    props.items.find(item => item.value === props.value)?.title ?? props.label;
  const on = () => !props.plain && props.value !== props.items[0]?.value;
  if (tv())
    return (
      <Choice
        label={props.label}
        lead={props.icon}
        items={props.items}
        value={props.value}
        changed={on()}
        onChange={props.onChange}
      />
    );
  const ripple = createRipple();
  return (
    <ButtonMenu
      label={props.label}
      height={32}
      align="start"
      trigger={
        <View
          role="button"
          accessibilityLabel={`${props.label}, ${title()}`}
          class={ripple.classes(`${STATE_LAYER} rounded-full`)}
          onPressDown={ripple.down}
          onPressUp={ripple.up}
          onLayout={ripple.measure}
          hitSlop={slopFor(32)}
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: 6,
            paddingHorizontal: space.sm,
            height: 32,
            marginVertical: fingerMargin(32),
          }}
        >
          {ripple.layer(() => `${STATE_LAYER} rounded-full`)}
          <Icon
            name={props.icon}
            size={18}
            tone={on() ? 'primary' : 'foreground'}
          />
          <Text
            class={on() ? 'text-primary' : 'text-foreground'}
            style={{fontSize: type.body, fontWeight: '600', numberOfLines: 1}}
          >
            {title()}
          </Text>
        </View>
      }
    >
      <Each of={props.items}>
        {item => (
          <TickMenuItem
            label={item().title}
            on={item().value === props.value}
            onSelect={() => props.onChange(item().value)}
          />
        )}
      </Each>
    </ButtonMenu>
  );
}
