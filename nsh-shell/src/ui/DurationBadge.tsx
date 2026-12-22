import {Text, View} from 'nsh';
import {tint} from './colors';
import {skinSurface} from './Surface';
import {type} from './tokens';

/** The length on a thumbnail, or "Live now" (`DurationBadge`,
 * lib/ui/video_card.dart): the skin's `cards.durationBadge` under it, else
 * a dark box, or none over the views' shade (`onShade`). */
export function DurationBadge(props: {
  label: string;
  live?: boolean;
  onShade?: boolean;
  right?: number;
  bottom?: number;
}) {
  const look = skinSurface(() => (props.live ? '' : 'durationBadge'));
  const bare = () => !!props.onShade && !props.live && !look.has();
  return (
    <View
      onLayout={e => look.measure(e.bounds.size.width, e.bounds.size.height)}
      style={{
        position: 'absolute',
        right: props.right ?? 8,
        // Over the shade, level with the views'.
        bottom: (props.bottom ?? 6) + (bare() ? 2 : 0),
        borderRadius: 4,
        paddingHorizontal: bare() ? 0 : 4,
        paddingVertical: bare() ? 1 : 2,
        backgroundColor: props.live
          ? tint('live')
          : look.has() || bare()
            ? 'transparent'
            : tint('video', 0.72),
        ...look.style(),
      }}
    >
      {look.layer(4)}
      <Text
        class={`font-mono ${look.has() ? 'text-duration-foreground' : 'text-on-video'}`}
        style={{
          fontSize: type.caption,
          fontWeight: bare() ? '600' : '500',
          fontVariant: ['tabular-nums'],
          textShadow: bare() ? `0px 1px 2px ${tint('video', 0.5)}` : 'none',
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}
