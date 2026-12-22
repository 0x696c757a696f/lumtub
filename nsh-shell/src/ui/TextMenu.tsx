import {Text, View} from 'nsh';
import {Menu} from 'nsh/base';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {MenuItem} from './Menu';
import {createRipple} from './Ripple';
import {menuPopup, POPUP_MOTION} from './VideoMenu';
import {fingerMargin, slopFor, space, STATE_LAYER, type} from './tokens';

/** A choice shown as words after their icon, with no frame, which opens a
 * menu of the others (the Flutter app's `LengthMenu`, `SortMenu`). The
 * first item is the "any" one unless [plain]: another is tinted. */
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
  const ripple = createRipple();
  return (
    <Menu
      accessibilityLabel={props.label}
      placement="bottom"
      align="start"
      offset={4}
      popupClass={menuPopup('origin-top-left')}
      {...POPUP_MOTION}
      trigger={
        <View
          class={ripple.classes(`${STATE_LAYER} rounded-full`)}
          onPressDown={ripple.down}
          onPressUp={ripple.up}
          onLayout={ripple.measure}
          hitSlop={slopFor(32)}
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.xs,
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
          <MenuItem onSelect={() => props.onChange(item().value)}>
            <View style={{width: 16}}>
              <If when={item().value === props.value}>
                <Icon name="check" size={16} />
              </If>
            </View>
            <Text style={{fontSize: type.body}}>{item().title}</Text>
          </MenuItem>
        )}
      </Each>
    </Menu>
  );
}
