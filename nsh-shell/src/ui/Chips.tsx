import {type JSX, Text, token, View, type ViewStyle} from 'nsh';
import {tick} from '../app/haptics';
import {Button} from './Button';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {
  control,
  fingerMargin,
  BUTTON_LAYER,
  pressMotion,
  slopFor,
  space,
  type,
} from './tokens';
import {RippleButton} from './Ripple';

/** A wrapping row of choice chips, the chosen one filled (the Flutter app's
 * `ChoiceChip` rows), with [trailing] after them; [segmented] joins them
 * into one control (its `SegmentedButton`). */
export function Chips<T>(props: {
  items: T[];
  label: (item: T) => string;
  selected: (item: T) => boolean;
  onPick: (item: T) => void;
  icon?: (item: T) => IconName | undefined;
  /** Chips that cannot be picked now. */
  disabled?: (item: T) => boolean;
  trailing?: JSX.Element;
  segmented?: boolean;
}) {
  // Felt when the pick changes, as the Flutter app's chips and segments.
  const pick = (item: T) => {
    if (!props.selected(item)) tick();
    props.onPick(item);
  };
  const chips = () => (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        gap: space.sm,
        alignItems: 'center',
        maxWidth: '100%',
      }}
    >
      <Each of={props.items}>
        {item => (
          <Button
            label={props.label(item())}
            icon={props.icon?.(item())}
            size="sm"
            variant={props.selected(item()) ? 'chosen' : 'chip'}
            active={props.selected(item())}
            disabled={props.disabled?.(item())}
            onPress={() => pick(item())}
          />
        )}
      </Each>
      {props.trailing}
    </View>
  );
  /** The first and last segments' own corners follow the outline's. */
  const corners = (index: number): ViewStyle => {
    const radius = parseFloat(String(token('radius')));
    const first = index === 0 ? radius : 0;
    const last = index === props.items.length - 1 ? radius : 0;
    return {
      borderTopStartRadius: first,
      borderBottomStartRadius: first,
      borderTopEndRadius: last,
      borderBottomEndRadius: last,
    };
  };
  const segments = () => (
    <View
      class="border border-border rounded-(--radius)"
      style={{
        flexDirection: 'row',
        alignSelf: 'flex-start',
        maxWidth: '100%',
        marginVertical: fingerMargin(control.sm),
      }}
    >
      <Each of={props.items}>
        {(item, index) => (
          <RippleButton
            accessibilityLabel={props.label(item())}
            accessibilityState={{selected: props.selected(item())}}
            disabled={props.disabled?.(item())}
            hitSlop={{top: slopFor(control.sm), bottom: slopFor(control.sm)}}
            onPress={() => pick(item())}
            class={`${props.selected(item()) ? 'bg-selected' : BUTTON_LAYER} ${index() > 0 ? 'border-l border-border' : ''} ${pressMotion()} disabled:opacity-38 focus-visible:ring-2 focus-visible:ring-ring`}
            style={{
              ...corners(index()),
              height: control.sm,
              flexShrink: 1,
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.sm,
              paddingHorizontal: space.md,
            }}
          >
            <If when={props.icon?.(item())}>
              {name => (
                <Icon
                  name={name() as IconName}
                  size={16}
                  tone={
                    props.selected(item())
                      ? 'selected-foreground'
                      : 'muted-foreground'
                  }
                />
              )}
            </If>
            <Text
              class={
                props.selected(item())
                  ? 'text-selected-foreground'
                  : 'text-muted-foreground'
              }
              style={{fontSize: type.body, fontWeight: '600', numberOfLines: 1}}
            >
              {props.label(item())}
            </Text>
          </RippleButton>
        )}
      </Each>
    </View>
  );
  return (
    <If when={props.segmented} else={chips()}>
      {segments()}
    </If>
  );
}
