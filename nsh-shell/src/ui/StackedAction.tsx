import {type JSX, Text, View} from 'nsh';
import {Menu} from 'nsh/base';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {Pressable} from './Pressable';
import {createRipple} from './Ripple';
import {tip} from './Tip';
import {space, type} from './tokens';

/** The sheet at the bottom of the screen the menu is in. */
const SHEET =
  'bg-popover border border-border rounded-t-(--radius-lg) px-2 pt-2 pb-8 max-h-[70%]';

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
      onPressDown={props.children ? ripple.down : undefined}
      onPressUp={props.children ? ripple.up : undefined}
      onLayout={props.children ? ripple.measure : undefined}
      style={{
        alignItems: 'center',
        gap: space.xs + 2,
        minWidth: 56,
        paddingHorizontal: space.xs,
        paddingVertical: space.xs,
        opacity: props.disabled ? 0.38 : 1,
      }}
    >
      <If when={props.children}>
        {ripple.layer(() => 'rounded-(--radius-lg)')}
      </If>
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
      presentation="sheet"
      popupClass={SHEET}
      backdropClass="bg-scrim/40"
      trigger={face()}
    >
      {props.children}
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
