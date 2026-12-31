import {computed, type JSX, Text, View} from 'nsh';
import {
  ContextMenu,
  Menu,
  MenuItem as BaseMenuItem,
  type MenuItemProps,
  MenuSeparator as BaseMenuSeparator,
  Popover as BasePopover,
  type PopoverProps,
} from 'nsh/base';
import {knock} from '../app/haptics';
import {TV, tv, tvPopup, tvStop} from '../app/tv';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {createRipple} from './Ripple';
import {tip} from './Tip';
import {
  InSheet,
  LEAD_SLOT,
  menuLook,
  PickRow,
  POPUP_MOTION,
  popupGlass,
  popupSurface,
  rowClass,
  rowStyle,
  RowWords,
  SheetTitle,
} from './menu-look';
import {
  chipIcon,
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
function MenuItem(
  props: Omit<MenuItemProps, 'class' | 'classList'> & {
    /** As tall as the ones with a tick. */
    tall?: boolean;
  },
) {
  const sheet = InSheet();
  return (
    <BaseMenuItem
      {...props}
      class={`${rowClass(sheet)} ${sheet ? 'checked:bg-selected' : ''}`}
      style={rowStyle(sheet, props.tall || props.checked != null)}
    />
  );
}

/** The line between groups of a menu's items. */
export function MenuSeparator() {
  return (
    <BaseMenuSeparator
      class="bg-border h-px"
      style={{marginVertical: InSheet() ? 3.5 : 7.5}}
    />
  );
}

/** An item with an [icon] before its words, or words alone. */
export function LineMenuItem(props: {
  icon?: IconName;
  iconSize?: number;
  fill?: boolean;
  label: string;
  /** It stands among ones with a tick. */
  tall?: boolean;
  disabled?: boolean;
  onSelect?: () => void;
}) {
  return (
    <MenuItem
      onSelect={props.onSelect}
      disabled={props.disabled}
      tall={props.tall}
    >
      <If when={props.icon}>
        {icon => (
          <View style={LEAD_SLOT}>
            <Icon
              name={icon()}
              size={props.iconSize ?? LEAD_SLOT.width}
              fill={props.fill}
              tone="muted-foreground"
            />
          </View>
        )}
      </If>
      <RowWords text={props.label} dense={!!props.icon} />
    </MenuItem>
  );
}

/** One choice among a menu's items, the one [on] ticked. */
export function TickMenuItem(props: {
  label: string;
  on: boolean;
  onSelect: () => void;
}) {
  return (
    <MenuItem role="menuitemradio" checked={props.on} onSelect={props.onSelect}>
      <PickRow title={props.label} kind={InSheet() ? 'sheet' : 'menu'} />
    </MenuItem>
  );
}

/** What a menu holds: its items, laid out for a [sheet] under its [title],
 * or for a popup. */
export function MenuBody(props: {
  sheet: boolean;
  title?: string;
  children: JSX.Element;
}) {
  return (
    <InSheet.Provider value={props.sheet}>
      <If when={props.sheet ? props.title : undefined}>
        {title => <SheetTitle title={title()} />}
      </If>
      {props.children}
    </InSheet.Provider>
  );
}

/** [children] with a menu of [items] at the pointer (a right click, a held
 * finger, the Menu key). */
export function LineMenu(props: {
  items: () => JSX.Element;
  children: JSX.Element;
}) {
  const popup = tvPopup();
  const look = computed(() => menuLook(tv(), 'origin-top-left'));
  return (
    <ContextMenu
      trigger={props.children}
      style={{flex: 1}}
      {...look()}
      onOpenChange={e => {
        // A firmer knock as a held finger opens it (`Haptics.menu`).
        if (e.open) knock();
        popup(e.open);
      }}
    >
      <MenuBody sheet={tv()}>{props.items()}</MenuBody>
    </ContextMenu>
  );
}

/** Words over a menu's items, which nothing happens to. */
export function MenuHeading(props: {text: string}) {
  return (
    <View style={{...rowStyle(InSheet()), justifyContent: 'center'}}>
      <RowWords text={props.text} />
    </View>
  );
}

/** A button's menu of [children] (`PopupMenuButton`): over its [trigger],
 * which is [height] tall, or a sheet on a TV. */
export function ButtonMenu(props: {
  label: string;
  height: number;
  align?: 'start' | 'end';
  trigger: JSX.Element;
  children: JSX.Element;
}) {
  const popup = tvPopup();
  const align = () => props.align ?? 'end';
  const look = computed(() =>
    menuLook(tv(), align() === 'end' ? 'origin-top-right' : 'origin-top-left'),
  );
  return (
    <Menu
      onOpenChange={e => popup(e.open)}
      tooltip={tip(props.label)}
      placement="bottom"
      align={align()}
      offset={-props.height}
      {...look()}
      trigger={props.trigger}
    >
      <MenuBody sheet={tv()} title={props.label}>
        {props.children}
      </MenuBody>
    </Menu>
  );
}

/** A chip with [icon] and [label] that opens a menu of [children] under
 * its end (Save under a video); on a TV a stop of the remote. */
export function ChipMenu(props: {
  label: string;
  icon: IconName;
  /** Shows the icon alone, as a toolbar's buttons (`label` is read out). */
  iconOnly?: boolean;
  /** It stands in a page's bar and takes its ink. */
  onBar?: boolean;
  children: JSX.Element;
}) {
  const ripple = createRipple();
  const stop = tv() ? tvStop({}) : null;
  const lit = () => !!stop?.focused();
  const tall = stop ? TV.focusMin : props.iconOnly ? control.md : control.chip;
  const look = () =>
    lit()
      ? 'rounded-full bg-tv-focus'
      : `${props.iconOnly ? 'rounded-full' : 'rounded-(--radius) bg-chip border border-chip-border'} ${STATE_LAYER}`;
  return (
    <ButtonMenu
      label={props.label}
      height={tall}
      trigger={
        <View
          {...stop?.props}
          role="button"
          accessibilityLabel={props.label}
          class={ripple.classes(look())}
          onPressDown={ripple.down}
          onPressUp={ripple.up}
          onLayout={ripple.measure}
          hitSlop={slopFor(tall)}
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            justifyContent: 'center',
            gap: chipIcon.gap,
            paddingStart: props.iconOnly ? 0 : chipIcon.start,
            paddingEnd: props.iconOnly ? 0 : space.md,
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
                : props.onBar
                  ? 'topbar-foreground'
                  : props.iconOnly
                    ? 'foreground'
                    : 'primary'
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
    </ButtonMenu>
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
      popupStyle={[props.popupStyle, popupGlass()]}
    />
  );
}
