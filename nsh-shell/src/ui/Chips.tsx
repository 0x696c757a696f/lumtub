import {type JSX, Text, View} from 'nsh';
import {Button as BaseButton} from 'nsh/base';
import {tick} from '../app/haptics';
import {Button} from './Button';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {
  control,
  fingerMargin,
  moving,
  slopFor,
  space,
  STATE_LAYER,
  type,
} from './tokens';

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
  const pick = (item: T) => {
    tick();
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
          <BaseButton
            accessibilityLabel={props.label(item())}
            accessibilityState={{selected: props.selected(item())}}
            disabled={props.disabled?.(item())}
            hitSlop={{top: slopFor(control.sm), bottom: slopFor(control.sm)}}
            onPress={() => pick(item())}
            class={`${props.selected(item()) ? 'bg-selected' : STATE_LAYER} ${index() > 0 ? 'border-l border-border' : ''} ${moving('transition-colors')} disabled:opacity-38 focus-visible:ring-2 focus-visible:ring-ring`}
            style={{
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
          </BaseButton>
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
