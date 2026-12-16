import {type JSX, split, Text, View} from 'nsh';
import {
  Menu,
  MenuItem as BaseMenuItem,
  type MenuItemProps,
  MenuSeparator as BaseMenuSeparator,
  Popover as BasePopover,
  type PopoverProps,
} from 'nsh/base';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {MENU_ITEM, MENU_POPUP} from './VideoMenu';
import {space, type} from './tokens';

/** An item of one of the app's menus, in their look; its children are its
 * icon and words. */
export function MenuItem(props: Omit<MenuItemProps, 'class' | 'classList'>) {
  const [own, rest] = split(props, ['children']);
  return (
    <BaseMenuItem {...rest} class={MENU_ITEM}>
      {own.children}
    </BaseMenuItem>
  );
}

/** The line between groups of a menu's items. */
export function MenuSeparator() {
  return <BaseMenuSeparator class="bg-border h-px my-1" />;
}

/** A chip with [icon] and [label] that opens a menu of [children] under
 * its end (Save under a video). */
export function ChipMenu(props: {
  label: string;
  icon: IconName;
  children: JSX.Element;
}) {
  return (
    <Menu
      accessibilityLabel={props.label}
      placement="bottom"
      align="end"
      offset={6}
      popupClass={MENU_POPUP}
      trigger={
        <View
          class="bg-muted hover:bg-accent rounded-full"
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.xs,
            paddingHorizontal: space.md,
            height: 32,
          }}
        >
          <Icon name={props.icon} size={16} />
          <Text class="text-foreground" style={{fontSize: type.body}}>
            {props.label}
          </Text>
        </View>
      }
    >
      {props.children}
    </Menu>
  );
}

/** The app's popup surface, as its menus have it. */
const POPOVER = 'bg-popover border border-border rounded-(--radius-lg) p-1';

/** A popup anchored to a view (recent searches under the search box, the
 * account's menu), on the app's popup surface. */
export function Popover(props: Omit<PopoverProps, 'popupClass'>) {
  return <BasePopover {...props} popupClass={POPOVER} />;
}
