import {cleanup, computed, type JSX, signal, View, type ViewStyle} from 'nsh';
import {Select, type SelectItem, Slider} from 'nsh/base';
import {tip} from './Tip';
import {fingers, pressTarget, space} from './tokens';
import {tvControl} from '../app/tv';
import {createRipple} from './Ripple';
import {pickLook} from './menu-look';
import {tvPopup} from '../app/tv';

/** A list of one of the player's bar buttons is open. */
export const videoMenuOpen = signal(false);

/** A choice among [items] from the player's bar (quality, subtitles,
 * speed, chapters): its trigger is [children], a white label or icon on
 * the video, and its list opens above it; the caller's [style] sizes the
 * trigger. */
export function VideoSelect(props: {
  label: string;
  items: SelectItem[];
  value: string;
  onChange: (value: string) => void;
  style?: ViewStyle;
  /** As wide as its content asks, under a finger too (the player's bars). */
  tight?: boolean;
  /** Not usable yet: drawn at full strength, said to be unavailable. */
  disabled?: boolean;
  children: JSX.Element;
}) {
  const ripple = createRipple();
  const popup = tvPopup();
  let opened = false;
  const say = (open: boolean) => {
    popup(open);
    if (open !== opened) videoMenuOpen.set((opened = open));
  };
  cleanup(() => opened && videoMenuOpen.set(false));
  // Kept, since a list and a spread are made anew each time they are read.
  const pick = computed(() =>
    pickLook({
      items: props.items,
      label: props.label,
      sheet: true,
      kind: 'video',
    }),
  );
  return (
    <Select
      disabled={props.disabled}
      accessibilityLabel={props.label}
      tooltip={tip(props.label)}
      value={props.value}
      onChange={e =>
        e.value !== undefined && e.value !== null && props.onChange(e.value)
      }
      onOpenChange={e => say(e.open)}
      offset={6}
      placement="top"
      {...pick()}
      trigger={
        <View
          class="rounded-(--radius) hover:bg-on-video/15"
          onPressDown={ripple.down}
          onPressUp={ripple.up}
          onLayout={ripple.measure}
          style={{
            height: fingers() ? pressTarget : 36,
            alignItems: 'center',
            justifyContent: 'center',
            paddingHorizontal: space.sm,
            ...props.style,
            ...(fingers() && !props.tight ? {minWidth: pressTarget} : {}),
          }}
        >
          {ripple.layer(() => 'rounded-(--radius)')}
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
  disabled?: boolean;
  onChange: (value: number) => void;
}) {
  return (
    <Slider
      {...tvControl({arrows: 'upDown', off: () => props.disabled})}
      disabled={props.disabled}
      accessibilityLabel={props.label}
      value={props.value}
      min={0}
      max={props.max ?? 100}
      step={1}
      onChange={e =>
        props.onChange(Array.isArray(e.value) ? e.value[0] : e.value)
      }
      style={{height: fingers() ? pressTarget : 20}}
      trackClass={`${fingers() ? 'h-12' : 'h-5'} justify-center px-1.5`}
      indicatorClass="h-1 rounded-full bg-on-video/30"
      rangeClass="rounded-full bg-on-video"
      thumbClass="w-3 h-3 rounded-full bg-on-video focus-visible:outline-2 focus-visible:outline-on-video"
    />
  );
}
