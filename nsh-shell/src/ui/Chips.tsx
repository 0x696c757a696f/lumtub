import {type JSX, Text, token, View, type ViewStyle} from 'nsh';
import {tick} from '../app/haptics';
import {Button} from './Button';
import {Icon, type IconTone} from './Icon';
import type {IconName} from './icons';
import {
  control,
  fingerMargin,
  BUTTON_LAYER,
  pressMotion,
  slopFor,
  space,
  tvCorner,
  type,
} from './tokens';
import {tv, tvStop, TV} from '../app/tv';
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
  /** The lines as close as a finger can still tell apart
   * (`VisualDensity.compact`). */
  compact?: boolean;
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
        columnGap: space.sm,
        rowGap: props.compact && fingerMargin(control.sm) > 0 ? 0 : space.sm,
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
        marginVertical: fingerMargin(tv() ? TV.focusMin : control.sm),
        ...(tv() ? {borderRadius: tvCorner()} : undefined),
      }}
    >
      <Each of={props.items}>
        {(item, index) => (
          <Segment
            label={props.label(item())}
            icon={props.icon?.(item())}
            selected={props.selected(item())}
            disabled={props.disabled?.(item())}
            first={index() === 0}
            last={index() === props.items.length - 1}
            onPress={() => pick(item())}
          />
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

/** A segment's words in the colour of its icon. */
const SEGMENT_TEXT: Partial<Record<IconTone, string>> = {
  'tv-focus-foreground': 'text-tv-focus-foreground',
  foreground: 'text-foreground',
  'selected-foreground': 'text-selected-foreground',
  'muted-foreground': 'text-muted-foreground',
};

/** One part of a joined control. On a TV a stop of the remote with the
 * TV's states: the one that is on takes the accent's tint, the one under
 * the remote the fill (docs/TV.md section 2). */
function Segment(props: {
  label: string;
  icon?: IconName;
  selected: boolean;
  disabled?: boolean;
  first: boolean;
  last: boolean;
  onPress: () => void;
}) {
  const stop = tv() ? tvStop({}) : null;
  const lit = () => !!stop?.focused();
  const tall = stop ? TV.focusMin : control.sm;
  /** The first and last segments' own corners follow the outline's. */
  const corners = (): ViewStyle => {
    const radius = stop ? tvCorner() : parseFloat(String(token('radius')));
    const first = props.first ? radius : 0;
    const last = props.last ? radius : 0;
    return {
      borderTopStartRadius: first,
      borderBottomStartRadius: first,
      borderTopEndRadius: last,
      borderBottomEndRadius: last,
    };
  };
  const ground = () => {
    if (lit()) return 'bg-tv-focus active:bg-tv-focus-pressed';
    if (props.selected) return stop ? 'bg-tv-chosen' : 'bg-selected';
    return BUTTON_LAYER;
  };
  const tone = (): IconTone => {
    if (lit()) return 'tv-focus-foreground';
    if (props.selected) return stop ? 'foreground' : 'selected-foreground';
    return 'muted-foreground';
  };
  return (
    <RippleButton
      {...stop?.props}
      accessibilityLabel={props.label}
      accessibilityState={{selected: props.selected}}
      disabled={props.disabled}
      hitSlop={{top: slopFor(tall), bottom: slopFor(tall)}}
      onPress={props.onPress}
      class={`${ground()} ${props.first ? '' : 'border-l border-border'} ${pressMotion()} disabled:opacity-38 ${stop ? '' : 'focus-visible:ring-2 focus-visible:ring-ring'}`}
      style={{
        ...corners(),
        height: tall,
        flexShrink: 1,
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        paddingHorizontal: stop ? TV.chipPadding : space.md,
      }}
    >
      <If when={props.icon}>
        {name => (
          <Icon name={name() as IconName} size={stop ? 20 : 16} tone={tone()} />
        )}
      </If>
      <Text
        class={SEGMENT_TEXT[tone()]}
        style={{
          fontSize: stop ? TV.buttonType : type.body,
          fontWeight: '600',
          numberOfLines: 1,
        }}
      >
        {props.label}
      </Text>
    </RippleButton>
  );
}
