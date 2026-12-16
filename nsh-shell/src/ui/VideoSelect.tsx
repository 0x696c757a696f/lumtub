import {type JSX, View, type ViewStyle} from 'nsh';
import {Select, type SelectItem, Slider} from 'nsh/base';
import {space} from './tokens';

/** The popup of a menu over the video, as the app's other menus. */
const POPUP = 'bg-popover border border-border rounded-(--radius-lg)';
const ITEM =
  'text-popover-foreground rounded-(--radius) hover:bg-accent aria-selected:bg-selected aria-selected:text-selected-foreground';

/** A choice among [items] from the player's bar (quality, subtitles,
 * speed, chapters): its trigger is [children], a white label or icon on
 * the video, and its list opens above it. [tall] keeps a long list (the
 * subtitles) to a scrolling height; the caller's [style] sizes the
 * trigger. */
export function VideoSelect(props: {
  label: string;
  items: SelectItem[];
  value: string;
  onChange: (value: string) => void;
  tall?: boolean;
  style?: ViewStyle;
  children: JSX.Element;
}) {
  return (
    <Select
      accessibilityLabel={props.label}
      tooltip={props.label}
      items={props.items}
      value={props.value}
      onChange={e =>
        e.value !== undefined && e.value !== null && props.onChange(e.value)
      }
      offset={6}
      placement="top"
      popupClass={props.tall ? `${POPUP} max-h-130` : POPUP}
      itemClass={ITEM}
      trigger={
        <View
          class="rounded-(--radius) hover:bg-on-video/15"
          style={{
            height: 36,
            alignItems: 'center',
            justifyContent: 'center',
            paddingHorizontal: space.sm,
            ...props.style,
          }}
        >
          {props.children}
        </View>
      }
    />
  );
}

/** A slider on the video (volume, brightness): white on the picture. */
export function VideoSlider(props: {
  label: string;
  value: number;
  max?: number;
  onChange: (value: number) => void;
}) {
  return (
    <Slider
      accessibilityLabel={props.label}
      value={props.value}
      min={0}
      max={props.max ?? 100}
      step={1}
      onChange={e =>
        props.onChange(Array.isArray(e.value) ? e.value[0] : e.value)
      }
      style={{height: 20}}
      trackClass="h-5 justify-center px-1.5"
      indicatorClass="h-1 rounded-full bg-on-video/30"
      rangeClass="rounded-full bg-on-video"
      thumbClass="w-3 h-3 rounded-full bg-on-video focus-visible:outline-2 focus-visible:outline-on-video"
    />
  );
}
