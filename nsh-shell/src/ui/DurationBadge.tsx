import {Text, View} from 'nsh';
import {tint} from './colors';
import {shadowRoom} from './shadow-room';
import {skinSurface} from './Surface';
import {type} from './tokens';

/** The length on a thumbnail, or "Live now" (`DurationBadge`,
 * lib/ui/video_card.dart): the skin's `cards.durationBadge` under it, else
 * a dark box, or none over the views' shade (`onShade`). */
export function DurationBadge(props: {
  label: string;
  live?: boolean;
  onShade?: boolean;
  /** Stands out more: the recommended videos of Learning. */
  strong?: boolean;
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
        paddingHorizontal: bare() ? 0 : props.strong ? 6 : 4,
        paddingVertical: bare() ? 1 : 2,
        backgroundColor: props.live
          ? tint('live')
          : look.has() || bare()
            ? 'transparent'
            : tint('video', props.strong ? 0.8 : 0.72),
        ...look.style(),
      }}
    >
      {look.layer(4)}
      <Text
        class={`font-mono ${look.has() ? 'text-duration-foreground' : 'text-on-video'}`}
        style={{
          fontSize: type.caption,
          fontWeight: '600',
          fontVariant: ['tabular-nums'],
          textShadow: bare() ? `0px 1px 2px ${tint('video', 0.5)}` : 'none',
          ...shadowRoom(bare() ? 3 : 0),
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}
