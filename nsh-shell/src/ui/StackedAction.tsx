import {type JSX, Text, View} from 'nsh';
import {Menu} from 'nsh/base';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {Pressable} from './Pressable';
import {space, type} from './tokens';
import {MENU_POPUP} from './VideoMenu';

/** An icon over a short label, as a phone's row of actions has them
 * (lib/ui/pages/watch_page.dart `_StackedAction`). With [fill] the icon
 * fills in while [selected]. With [children] it opens them as a menu
 * instead of pressing. */
export function StackedAction(props: {
  icon: IconName;
  label: string;
  onPress?: () => void;
  fill?: boolean;
  selected?: boolean;
  disabled?: boolean;
  tooltip?: string;
  children?: JSX.Element;
}) {
  const face = (
    <View
      style={{
        alignItems: 'center',
        gap: space.xs,
        minWidth: 64,
        paddingHorizontal: space.sm,
        paddingVertical: space.xs,
        opacity: props.disabled ? 0.5 : 1,
      }}
    >
      <Icon
        name={props.icon}
        size={22}
        fill={props.fill && props.selected}
        tone={props.selected ? 'primary' : 'foreground'}
      />
      <Text
        class={props.selected ? 'text-primary' : 'text-muted-foreground'}
        style={{fontSize: type.caption, numberOfLines: 1}}
      >
        {props.label}
      </Text>
    </View>
  );
  return props.children ? (
    <Menu
      accessibilityLabel={props.label}
      placement="top"
      align="end"
      offset={6}
      popupClass={MENU_POPUP}
      trigger={face}
    >
      {props.children}
    </Menu>
  ) : (
    <Pressable
      look="tile"
      accessibilityLabel={props.tooltip ?? props.label}
      disabled={props.disabled}
      onPress={props.onPress}
    >
      {face}
    </Pressable>
  );
}
