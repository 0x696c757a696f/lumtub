import {type JSX, Text, View, windowSize} from 'nsh';
import {Select} from 'nsh/base';
import {PHONE_BELOW, touchFirst} from '../app/form';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {control, space, type} from './tokens';
import {SELECT_LOOK} from './VideoMenu';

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
      {...SELECT_LOOK}
      popupStyle={touchFirst ? {} : {minWidth: 160, maxWidth: 360}}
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
      {...SELECT_LOOK}
      trigger={
        <View
          class="bg-card border border-input rounded-(--radius) hover:bg-accent disabled:opacity-50"
          style={{
            height: control.sm,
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
