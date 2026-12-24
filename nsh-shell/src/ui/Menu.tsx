import {type JSX, split, Text, View} from 'nsh';
import {
  ContextMenu,
  Menu,
  MenuItem as BaseMenuItem,
  type MenuItemProps,
  MenuSeparator as BaseMenuSeparator,
  Popover as BasePopover,
  type PopoverProps,
} from 'nsh/base';
import {touchFirst} from '../app/form';
import {knock} from '../app/haptics';
import {TV, tv, tvPopup, tvStop} from '../app/tv';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {createRipple} from './Ripple';
import {menuItem, menuPopup, POPUP_MOTION, popupSurface} from './VideoMenu';
import {
  control,
  fingerMargin,
  fingers,
  pressTarget,
  slopFor,
  space,
  STATE_LAYER,
  type,
} from './tokens';

/** An item of one of the app's menus, in their look; its children are its
 * icon and words. */
export function MenuItem(props: Omit<MenuItemProps, 'class' | 'classList'>) {
  const [own, rest] = split(props, ['children']);
  return (
    <BaseMenuItem {...rest} class={menuItem()}>
      {own.children}
    </BaseMenuItem>
  );
}

/** The line between groups of a menu's items. */
export function MenuSeparator() {
  return <BaseMenuSeparator class="bg-border h-px my-1" />;
}

/** An item with an [icon] before its words. */
export function LineMenuItem(props: {
  icon: IconName;
  label: string;
  onSelect: () => void;
}) {
  return (
    <MenuItem onSelect={props.onSelect}>
      <Icon name={props.icon} size={18} />
      <Text style={{fontSize: type.body}}>{props.label}</Text>
    </MenuItem>
  );
}

/** [children] with a menu of [items] at the pointer (a right click, a held
 * finger, the Menu key). */
export function LineMenu(props: {
  items: () => JSX.Element;
  children: JSX.Element;
}) {
  const popup = tvPopup();
  return (
    <ContextMenu
      trigger={props.children}
      style={{flex: 1}}
      popupClass={menuPopup('origin-top-left')}
      {...POPUP_MOTION}
      onOpenChange={e => {
        // A firmer knock as a held finger opens it (`Haptics.menu`).
        if (e.open) knock();
        popup(e.open);
      }}
    >
      {props.items()}
    </ContextMenu>
  );
}

/** A chip with [icon] and [label] that opens a menu of [children] under
 * its end (Save under a video); on a TV a stop of the remote. */
export function ChipMenu(props: {
  label: string;
  icon: IconName;
  /** Shows the icon alone, as a toolbar's buttons (`label` is read out). */
  iconOnly?: boolean;
  children: JSX.Element;
}) {
  const ripple = createRipple();
  const stop = tv() ? tvStop({}) : null;
  const popup = tvPopup();
  const lit = () => !!stop?.focused();
  const tall = stop ? TV.focusMin : props.iconOnly ? control.md : 32;
  const look = () =>
    lit()
      ? 'rounded-full bg-tv-focus'
      : `${props.iconOnly ? 'rounded-full' : 'rounded-(--radius) bg-chip border border-chip-border'} ${STATE_LAYER}`;
  return (
    <Menu
      onOpenChange={e => popup(e.open)}
      accessibilityLabel={props.label}
      placement="bottom"
      align="end"
      offset={6}
      popupClass={menuPopup()}
      {...POPUP_MOTION}
      trigger={
        <View
          {...stop?.props}
          class={ripple.classes(look())}
          onPressDown={ripple.down}
          onPressUp={ripple.up}
          onLayout={ripple.measure}
          hitSlop={slopFor(tall)}
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            justifyContent: 'center',
            // A Material chip's: its picture at 8, its words 8 from it
            // and 16 from the end.
            gap: space.sm,
            paddingLeft: props.iconOnly ? 0 : touchFirst ? space.sm : 15,
            paddingRight: props.iconOnly ? 0 : touchFirst ? space.lg : space.md,
            width: props.iconOnly
              ? fingers()
                ? pressTarget
                : tall
              : undefined,
            height: tall,
            marginVertical: fingerMargin(tall),
          }}
        >
          {ripple.layer(look)}
          <Icon
            name={props.icon}
            size={props.iconOnly ? 24 : 18}
            tone={
              lit()
                ? 'tv-focus-foreground'
                : props.iconOnly
                  ? 'foreground'
                  : 'chip-foreground'
            }
          />
          <If when={!props.iconOnly}>
            <Text
              class={
                lit() ? 'text-tv-focus-foreground' : 'text-chip-foreground'
              }
              style={{fontSize: type.body}}
            >
              {props.label}
            </Text>
          </If>
        </View>
      }
    >
      {props.children}
    </Menu>
  );
}

/** A popup anchored to a view (recent searches under the search box, the
 * account's menu), on the app's popup surface. */
export function Popover(props: Omit<PopoverProps, 'popupClass'>) {
  return (
    <BasePopover
      {...props}
      {...POPUP_MOTION}
      popupClass={popupSurface('p-1 origin-top')}
    />
  );
}
