import {
  colorScheme,
  Image,
  type JSX,
  signal,
  Text,
  View,
  screenReaderEnabled,
} from 'nsh';
import {Slider} from 'nsh/base';
import {type ProgressStop, Skins} from 'lumtub-native';
import {skin, warmNow} from '../app/appearance';
import {clock} from '../app/clock';
import {tint} from './colors';
import {skinRevision} from './Surface';
import {fingers, moving, type} from './tokens';

/** The inset of the slider's rail in its track, in points: half its thumb. */
const INSET = 7;

/** The bar's height under a finger (`VideoProgressBar.touchHeight`). */
const TOUCH_HEIGHT = 40;

/** A stretch of the video drawn in its own colour on the rail
 * (`ProgressSegment`): what SponsorBlock marks, the A–B loop. */
export interface SeekSegment {
  start: number;
  end: number;
  color: string;
}

/** The dark line at either end of a stretch. */
const EDGE = {position: 'absolute', top: 0, bottom: 0, width: 1.5} as const;

/** The most stretches drawn; a video rarely has a dozen. */
const SEGMENTS_AT_MOST = 64;

/** Two small triangles above and below the spot a click would go to. */
const pointed = (color: string) =>
  `data:image/svg+xml;utf8,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="9" height="18"><path fill="${color}" d="M0 0h9L4.5 5zM0 18h9L4.5 13z"/></svg>`,
  )}`;

/** The picture shown over the pointer: [width] by [height] points, made by
 * [at] once, given the time under the pointer as it moves. */
export interface SeekPreview {
  width: number;
  height: number;
  at: (seconds: () => number) => JSX.Element;
}

let stopsKey = '';
let stopsNow: ProgressStop[] = [];

/** The skin's gradient of the played part, which runs along the whole
 * track, stretched to the part [played] of it that is drawn. Empty for a
 * bar of one colour. */
function gradient(played: number): string {
  const dark = colorScheme() === 'dark';
  const key = `${skin()}|${skinRevision()}|${dark}|${warmNow()}`;
  if (key !== stopsKey) {
    stopsKey = key;
    stopsNow = Skins.progress(skin(), dark);
  }
  if (!stopsNow.length || played <= 0) return '';
  const stops = stopsNow.map(
    s => `${s.color} ${((s.place / played) * 100).toFixed(2)}%`,
  );
  return `linear-gradient(to right, ${stops.join(', ')})`;
}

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
  /** Stretches in their own colours, darker where already played. */
  segments?: SeekSegment[];
  /** "Most replayed" as an SVG picture laid above the bar; empty for none. */
  heat?: string;
  /** What is said of a time under the pointer; its clock by default. */
  labelOf?: (seconds: number) => string;
  /** A picture of the video at the time under the pointer (storyboards). */
  preview?: SeekPreview;
  onSeek: (seconds: number) => void;
}) {
  const share = (value: number) =>
    props.length > 0 ? Math.min(1, Math.max(0, value / props.length)) : 0;
  const segments = () =>
    props.length > 0
      ? (props.segments ?? [])
          .filter(s => s.end > s.start && s.start < props.length)
          .slice(0, SEGMENTS_AT_MOST)
      : [];
  /** The bar's height: what is drawn sits round its middle. */
  const tall = () => (fingers() ? TOUCH_HEIGHT : 20);
  /** The pointer's place along the rail, 0 to 1; none while it is away. */
  const pointer = signal<{share: number} | undefined>(undefined);
  const width = signal(0);
  /** Where a finger or a held button is dragging to, in seconds: touch has
   * no hovering pointer to say so. */
  const dragged = signal<number | undefined>(undefined);
  /** What is drawn as played follows the drag, as the slider's range does. */
  const shownAt = () => dragged() ?? props.position;
  /** How much of [s] is played, 0 to 1. */
  const played = (s: SeekSegment) =>
    Math.min(1, Math.max(0, (shownAt() - s.start) / (s.end - s.start)));
  const spot = () => {
    const at = dragged();
    return at === undefined ? pointer() : {share: share(at)};
  };
  const column = () => (props.preview ? props.preview.width : 96);
  const left = () =>
    Math.min(
      Math.max(0, width() - column()),
      Math.max(
        0,
        INSET + (spot()?.share ?? 0) * (width() - INSET * 2) - column() / 2,
      ),
    );
  return (
    <View
      class="group"
      style={{
        height: tall(),
        justifyContent: 'center',
        // The rail takes the whole width; the thumb overhangs its ends.
        marginHorizontal: -INSET,
      }}
      onLayout={e => width.set(e.bounds.size.width)}
      onMouseMove={e =>
        pointer.set({
          share: Math.min(
            1,
            Math.max(
              0,
              (e.position.x - INSET) / Math.max(1, width() - INSET * 2),
            ),
          ),
        })
      }
      onMouseLeave={() => pointer.set(undefined)}
    >
      <If when={props.length > 0 ? spot() : undefined}>
        {at => (
          <View
            accessible={false}
            style={{
              position: 'absolute',
              left: left(),
              width: column(),
              bottom: tall() + 4 + (props.heat ? 16 : 0),
              alignItems: 'center',
              gap: 4,
              pointerEvents: 'none',
            }}
          >
            <If when={props.preview}>
              {preview => (
                <View
                  class="border border-on-video/70 bg-video"
                  style={{
                    width: preview().width,
                    height: preview().height,
                    borderRadius: 4,
                    overflow: 'hidden',
                  }}
                >
                  {preview().at(() => at().share * props.length)}
                </View>
              )}
            </If>
            <View
              class="bg-video/80"
              style={{
                maxWidth: '100%',
                borderRadius: 4,
                paddingHorizontal: 8,
                paddingVertical: 3,
              }}
            >
              <Text
                class="text-on-video font-mono"
                style={{fontSize: type.caption, numberOfLines: 1}}
              >
                {(props.labelOf ?? clock)(at().share * props.length)}
              </Text>
            </View>
          </View>
        )}
      </If>
      <If when={props.heat}>
        {svg => (
          <Image
            src={`data:image/svg+xml;utf8,${encodeURIComponent(svg())}`}
            accessible={false}
            style={{
              position: 'absolute',
              left: INSET,
              right: INSET,
              bottom: tall() / 2 + 3,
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
          height: 3.5,
          borderRadius: 1.75,
          overflow: 'hidden',
          pointerEvents: 'none',
        }}
      >
        <View
          class="bg-progress/40"
          style={{width: `${share(props.buffered) * 100}%`, height: '100%'}}
        />
      </View>
      <Slider
        accessibilityLabel={props.label}
        value={Math.min(props.position, props.length)}
        min={0}
        max={Math.max(props.length, 1)}
        // A screen reader moves 5 s a step (lib/widgets/video_progress_bar.dart).
        step={screenReaderEnabled() ? 5 : 1}
        disabled={props.length <= 0}
        onChange={e =>
          dragged.set(Array.isArray(e.value) ? e.value[0] : e.value)
        }
        onChangeEnd={e => {
          dragged.set(undefined);
          props.onSeek(Array.isArray(e.value) ? e.value[0] : e.value);
        }}
        style={{height: tall()}}
        trackClass={`${fingers() ? 'h-10' : 'h-5'} justify-center px-1.75`}
        indicatorClass={`h-[3.5px] rounded-full bg-on-video/20 group-hover:h-[5px] ${moving('transition-all')}`}
        rangeClass="rounded-full bg-progress"
        thumbClass={`w-3.5 h-3.5 rounded-full bg-progress scale-80 group-hover:scale-100 focus-visible:scale-100 focus-visible:outline-2 focus-visible:outline-on-video ${moving('transition-transform')}`}
      />
      <If when={gradient(share(shownAt()))}>
        {image => (
          <View
            accessible={false}
            class={`h-[3.5px] group-hover:h-[5px] ${moving('transition-all')}`}
            style={{
              position: 'absolute',
              left: INSET,
              right: INSET,
              pointerEvents: 'none',
            }}
          >
            <View
              testID="seek-gradient"
              class="rounded-full"
              style={{
                width: `${share(shownAt()) * 100}%`,
                height: '100%',
                backgroundImage: image(),
              }}
            />
          </View>
        )}
      </If>
      <If when={segments().length > 0}>
        <View
          accessible={false}
          class={`h-[3.5px] group-hover:h-[5px] rounded-full ${moving('transition-all')}`}
          style={{
            position: 'absolute',
            left: INSET,
            right: INSET,
            overflow: 'hidden',
            pointerEvents: 'none',
          }}
        >
          {segments().map(s => (
            <View
              testID="seek-segment"
              style={{
                position: 'absolute',
                left: `${share(s.start) * 100}%`,
                width: `${(share(s.end) - share(s.start)) * 100}%`,
                height: '100%',
                backgroundColor: s.color,
              }}
            >
              <View
                testID="seek-played"
                class="bg-video/35"
                style={{width: `${played(s) * 100}%`, height: '100%'}}
              />
              <View
                class="bg-video/80"
                style={{...EDGE, left: -EDGE.width / 2}}
              />
              <View
                class="bg-video/80"
                style={{...EDGE, right: -EDGE.width / 2}}
              />
            </View>
          ))}
        </View>
        <View
          accessible={false}
          style={{
            position: 'absolute',
            left: INSET,
            right: INSET,
            height: 14,
            pointerEvents: 'none',
          }}
        >
          <View
            class={`w-3.5 h-3.5 rounded-full bg-progress scale-80 group-hover:scale-100 ${moving('transition-transform')}`}
            style={{
              position: 'absolute',
              left: `${share(shownAt()) * 100}%`,
              marginLeft: -7,
            }}
          />
        </View>
      </If>
      <If when={props.length > 0 ? pointer() : undefined}>
        {at => (
          <Image
            src={pointed(tint('progress'))}
            accessible={false}
            style={{
              position: 'absolute',
              left: INSET + at().share * (width() - INSET * 2) - 4.5,
              top: tall() / 2 - 9,
              width: 9,
              height: 18,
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
          top: tall() / 2 - 3,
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
