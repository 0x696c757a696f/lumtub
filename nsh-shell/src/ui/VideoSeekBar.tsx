import {Image, View} from 'nsh';
import {Slider} from 'nsh/base';
import {moving} from './tokens';

/** The inset of the slider's rail in its track, in points: half its thumb. */
const INSET = 7;

/** The progress bar over a video (lib/ui/player_controls.dart
 * `_ProgressSection`): a faint rail, what is buffered lighter, what is
 * played in the skin's accent; dragging seeks when let go. */
export function VideoSeekBar(props: {
  label: string;
  position: number;
  buffered: number;
  length: number;
  /** Seconds where chapters start, drawn as gaps in the rail. */
  marks?: number[];
  /** "Most replayed" as an SVG picture laid above the bar; empty for none. */
  heat?: string;
  onSeek: (seconds: number) => void;
}) {
  const share = (value: number) =>
    props.length > 0 ? Math.min(1, Math.max(0, value / props.length)) : 0;
  return (
    <View class="group" style={{height: 20, justifyContent: 'center'}}>
      <If when={props.heat}>
        {svg => (
          <Image
            src={`data:image/svg+xml;utf8,${encodeURIComponent(svg())}`}
            accessible={false}
            style={{
              position: 'absolute',
              left: INSET,
              right: INSET,
              bottom: 13,
              height: 16,
              objectFit: 'fill',
              pointerEvents: 'none',
            }}
          />
        )}
      </If>
      <View
        accessible={false}
        style={{
          position: 'absolute',
          left: INSET,
          right: INSET,
          height: 4,
          borderRadius: 2,
          overflow: 'hidden',
          pointerEvents: 'none',
        }}
      >
        <View
          class="bg-on-video/45"
          style={{width: `${share(props.buffered) * 100}%`, height: '100%'}}
        />
      </View>
      <Slider
        accessibilityLabel={props.label}
        value={Math.min(props.position, props.length)}
        min={0}
        max={Math.max(props.length, 1)}
        step={1}
        disabled={props.length <= 0}
        onChangeEnd={e =>
          props.onSeek(Array.isArray(e.value) ? e.value[0] : e.value)
        }
        style={{height: 20}}
        trackClass="h-5 justify-center px-1.75"
        indicatorClass={`h-1 rounded-full bg-on-video/25 group-hover:h-1.5 ${moving('transition-all')}`}
        rangeClass="rounded-full bg-primary"
        thumbClass={`w-3.5 h-3.5 rounded-full bg-primary scale-0 group-hover:scale-100 focus-visible:scale-100 focus-visible:outline-2 focus-visible:outline-on-video ${moving('transition-transform')}`}
      />
      <View
        accessible={false}
        style={{
          position: 'absolute',
          left: INSET,
          right: INSET,
          top: 7,
          height: 6,
          pointerEvents: 'none',
        }}
      >
        {(props.marks ?? [])
          .filter(m => m > 0 && m < props.length)
          .map(m => (
            <View
              class="bg-video/80"
              style={{
                position: 'absolute',
                left: `${share(m) * 100}%`,
                marginLeft: -1,
                width: 2,
                height: '100%',
              }}
            />
          ))}
      </View>
    </View>
  );
}
