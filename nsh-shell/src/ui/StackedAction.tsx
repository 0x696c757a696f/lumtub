import {type JSX, Text, View} from 'nsh';
import {Menu} from 'nsh/base';
import {FillIcon} from './FillIcon';
import type {IconName} from './icons';
import {MenuBody} from './Menu';
import {menuLook} from './menu-look';
import {Pressable} from './Pressable';
import {createRipple} from './Ripple';
import {tip} from './Tip';
import {space, type} from './tokens';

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
  const ripple = createRipple();
  const face = () => (
    <View
      role={props.children ? 'button' : undefined}
      accessibilityLabel={props.children ? props.label : undefined}
      onPressDown={props.children ? ripple.down : undefined}
      onPressUp={props.children ? ripple.up : undefined}
      onLayout={props.children ? ripple.measure : undefined}
      style={{
        alignItems: 'center',
        gap: space.xs,
        paddingVertical: 6,
        opacity: props.disabled ? 0.38 : 1,
      }}
    >
      <If when={props.children}>
        {ripple.layer(() => 'rounded-(--radius-lg)')}
      </If>
      <FillIcon
        name={props.icon}
        size={24}
        selected={props.fill && props.selected}
        tone={props.selected ? 'primary' : 'muted-foreground'}
      />
      <Text
        class={props.selected ? 'text-primary' : 'text-muted-foreground'}
        style={{
          fontSize: type.caption,
          lineHeight: 17,
          textAlign: 'center',
          numberOfLines: 2,
        }}
      >
        {props.label}
      </Text>
    </View>
  );
  return props.children ? (
    <Menu accessibilityLabel={props.label} {...menuLook(true)} trigger={face()}>
      <MenuBody sheet>{props.children}</MenuBody>
    </Menu>
  ) : (
    <Pressable
      look="tile"
      accessibilityLabel={props.tooltip ?? props.label}
      tooltip={tip(props.tooltip)}
      disabled={props.disabled}
      onPress={props.onPress}
    >
      {face()}
    </Pressable>
  );
}
