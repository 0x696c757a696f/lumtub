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
import {pickLook} from './VideoMenu';
import {tv, tvPopup, tvStop, TV} from '../app/tv';

export interface PickerItem {
  value: string;
  title: string;
  /** What choosing it means, under it in a dialog. */
  detail?: string;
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
  const popup = tvPopup();
  return (
    <Select
      onOpenChange={e => popup(e.open)}
      accessibilityLabel={props.label}
      items={props.items}
      value={props.value}
      disabled={props.disabled}
      searchable={props.items.length > 12}
      searchPlaceholder={props.searchLabel}
      onChange={e => e.value && props.onChange(e.value)}
      align="start"
      {...pickLook()}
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
  const stop = tv() ? tvStop({off: () => props.disabled}) : null;
  const popup = tvPopup();
  const tall = stop ? TV.focusMin : control.sm;
  return (
    <Select
      onOpenChange={e => popup(e.open)}
      accessibilityLabel={props.label}
      items={props.items}
      value={props.value}
      disabled={props.disabled}
      searchable
      searchPlaceholder={props.searchLabel}
      onChange={e => e.value && props.onChange(e.value)}
      offset={4}
      {...pickLook()}
      trigger={
        <View
          {...stop?.props}
          hitSlop={{top: slopFor(tall), bottom: slopFor(tall)}}
          class={ripple.classes(
            `bg-field border border-input rounded-(--radius) ${STATE_LAYER} disabled:opacity-38 ${stop ? 'focus:bg-foreground/20' : ''}`,
          )}
          onPressDown={ripple.down}
          onPressUp={ripple.up}
          onLayout={ripple.measure}
          style={{
            height: tall,
            marginVertical: fingerMargin(tall),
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
              `bg-field border border-input rounded-(--radius) ${STATE_LAYER} disabled:opacity-38`,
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
