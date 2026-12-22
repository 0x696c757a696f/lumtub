import {type JSX, Text, View, windowSize} from 'nsh';
import {Select} from 'nsh/base';
import {PHONE_BELOW} from '../app/form';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {createRipple} from './Ripple';
import {
  control,
  space,
  STATE_LAYER,
  type,
  fingerMargin,
  slopFor,
} from './tokens';
import {POPOVER_LOOK} from './VideoMenu';

export interface PickerItem {
  value: string;
  title: string;
}

/** [children] as the trigger of a list of [items], the way a settings row
 * opens its choices (the Flutter app's `PopupItem`); a long list has a search
 * field. */
export function PickMenu(props: {
  label: string;
  searchLabel: string;
  items: PickerItem[];
  value: string;
  disabled?: boolean;
  onChange: (value: string) => void;
  children: JSX.Element;
}) {
  return (
    <Select
      accessibilityLabel={props.label}
      items={props.items}
      value={props.value}
      disabled={props.disabled}
      searchable={props.items.length > 12}
      searchPlaceholder={props.searchLabel}
      onChange={e => e.value && props.onChange(e.value)}
      align="start"
      {...POPOVER_LOOK}
      trigger={props.children}
    />
  );
}

/** A choice of one among many, with a search field: what it is called,
 * its icon, and the items by title. */
export function Picker(props: {
  label: string;
  searchLabel: string;
  icon: IconName;
  items: PickerItem[];
  value: string;
  disabled?: boolean;
  onChange: (value: string) => void;
}) {
  const title = () =>
    props.items.find(item => item.value === props.value)?.title ?? props.value;
  const ripple = createRipple();
  return (
    <Select
      accessibilityLabel={props.label}
      items={props.items}
      value={props.value}
      disabled={props.disabled}
      searchable
      searchPlaceholder={props.searchLabel}
      onChange={e => e.value && props.onChange(e.value)}
      offset={4}
      {...POPOVER_LOOK}
      trigger={
        <View
          hitSlop={{top: slopFor(control.sm), bottom: slopFor(control.sm)}}
          class={ripple.classes(
            `bg-card border border-input rounded-(--radius) ${STATE_LAYER} disabled:opacity-38`,
          )}
          onPressDown={ripple.down}
          onPressUp={ripple.up}
          onLayout={ripple.measure}
          style={{
            height: control.sm,
            marginVertical: fingerMargin(control.sm),
            // A phone's row keeps room for the setting's name.
            ...(windowSize().width < PHONE_BELOW
              ? {width: 150}
              : {minWidth: 180}),
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.xs,
            paddingLeft: space.sm,
            paddingRight: space.xs,
          }}
        >
          {ripple.layer(
            () =>
              `bg-card border border-input rounded-(--radius) ${STATE_LAYER} disabled:opacity-38`,
          )}
          <Icon name={props.icon} size={16} tone="muted-foreground" />
          <Text
            class="text-foreground"
            style={{flex: 1, fontSize: type.body, numberOfLines: 1}}
          >
            {title()}
          </Text>
          <Icon name="caretDown" size={16} tone="muted-foreground" />
        </View>
      }
    />
  );
}
