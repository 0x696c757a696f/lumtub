import {Text, View, signal, untracked} from 'nsh';
import {Diagnostics} from 'lumtub-native';
import {tr} from '../app/l10n';
import {space, tint, type} from '../ui';

/** The player's `stats` event (ext/lumtub-native/src/stats.rs): mpv's
 * figures, each null while it has none. */
export interface PlayerFigures {
  codec: string | null;
  width: number | null;
  height: number | null;
  transfer: string | null;
  primaries: string | null;
  /** What is seen of the picture (`dynamic_range::Output`). */
  range: string | null;
  /** The way it takes (`dynamic_range::path`). */
  path: string | null;
  screenHdr: boolean | null;
  /** Android: the kinds of HDR its screen shows. */
  screenKinds?: string[] | null;
  /** Whether the phone saves power, which turns its screen's HDR off. */
  savingPower: boolean;
  hwdec: string | null;
  /** The pixel format of the frames shown, such as `nv12`. */
  pixelFormat: string | null;
  fps: number | null;
  sourceFps: number | null;
  dropped: number | null;
  decoderDropped: number | null;
  delayed: number | null;
  avsync: number | null;
  displayFps: number | null;
  videoBitrate: number | null;
  audioBitrate: number | null;
  audioCodec: string | null;
  cache: number | null;
  speed: number | null;
}

const NONE = '—';
/** The figures before the player has answered. */
const UNKNOWN: PlayerFigures = {
  codec: null,
  width: null,
  height: null,
  transfer: null,
  primaries: null,
  range: null,
  path: null,
  screenHdr: null,
  savingPower: false,
  hwdec: null,
  pixelFormat: null,
  fps: null,
  sourceFps: null,
  dropped: null,
  decoderDropped: null,
  delayed: null,
  avsync: null,
  displayFps: null,
  videoBitrate: null,
  audioBitrate: null,
  audioCodec: null,
  cache: null,
  speed: null,
};
const HDR_TRANSFERS = ['pq', 'hlg'];

const fixed = (n: number | null, digits = 2) =>
  n === null ? NONE : n.toFixed(digits);
const count = (n: number | null) => (n === null ? NONE : String(Math.round(n)));
const kbps = (bits: number | null) =>
  bits === null || bits <= 0 ? NONE : `${Math.round(bits / 1000)} kbps`;
const speed = (bytes: number | null) =>
  bytes === null
    ? NONE
    : bytes >= 1 << 20
      ? `${(bytes / (1 << 20)).toFixed(1)} MB/s`
      : `${Math.round(bytes / 1024)} KB/s`;

/** How the picture's range is labelled (lib/dynamic_range.dart
 * `videoLabel`). */
function rangeOf(transfer: string, primaries: string | null): string {
  const kind =
    transfer === 'pq'
      ? 'HDR10 (PQ)'
      : transfer === 'hlg'
        ? 'HLG'
        : tr('Standard range');
  return primaries ? `${kind} · ${primaries.toUpperCase()}` : kind;
}

/** The rows the overlay shows, labelled (`statsRows`); an HDR picture
 * says what the renderer draws it as. */
export function statsRows(f: PlayerFigures): [string, string][] {
  const hdr = f.transfer !== null && HDR_TRANSFERS.includes(f.transfer);
  const output =
    f.range === 'hdr'
      ? 'HDR'
      : f.range === 'mapped'
        ? tr('HDR mapped to standard range')
        : f.range === 'sdr'
          ? tr('Standard range')
          : tr('Not confirmed');
  return [
    [tr('Videos'), f.codec ?? NONE],
    [
      tr('Resolution'),
      f.width === null || f.height === null ? NONE : `${f.width}x${f.height}`,
    ],
    [
      tr('Dynamic range'),
      f.transfer === null
        ? NONE
        : hdr
          ? `${rangeOf(f.transfer, f.primaries)} → ${output}`
          : rangeOf(f.transfer, f.primaries),
    ],
    [
      tr('Decoding'),
      f.hwdec === null || f.hwdec === 'no'
        ? tr('Software decoding')
        : tr('Hardware {0}', f.hwdec),
    ],
    [
      tr('Frame rate'),
      tr('{0} / source {1}', fixed(f.fps), fixed(f.sourceFps, 3)),
    ],
    [
      tr('Dropped frames'),
      tr(
        'Output {0} · Decode {1} · Delay {2}',
        count(f.dropped),
        count(f.decoderDropped),
        count(f.delayed),
      ),
    ],
    [
      tr('A/V offset'),
      f.avsync === null
        ? NONE
        : tr(
            '{0} ms · display {1} Hz',
            String(Math.round(f.avsync * 1000)),
            fixed(f.displayFps, 0),
          ),
    ],
    [
      tr('Bitrate'),
      tr('Video {0} · Audio {1}', kbps(f.videoBitrate), kbps(f.audioBitrate)),
    ],
    [tr('Audio'), f.audioCodec ?? NONE],
    [tr('Buffering'), f.cache === null ? NONE : tr('{0} s', fixed(f.cache, 1))],
    [tr('Download speed'), speed(f.speed)],
  ];
}

/** Live decoder and network figures over the picture (`PlayerStats`),
 * refreshed every second by the watch page; they take no presses. Where the
 * picture is too small for them they are drawn smaller, inside it
 * (`FittedBox.scaleDown`). */
export function PlayerStats(props: {
  figures: PlayerFigures | null;
  top: number;
}) {
  const room = signal({width: 0, height: 0});
  const scale = signal(1);
  let card = {width: 0, height: 0};
  /** Fits the card into the room; either may be laid out first. */
  const fit = () => {
    const {width, height} = untracked(room);
    scale.set(
      Diagnostics.statsScale(
        width,
        height,
        card.width,
        card.height,
        untracked(scale),
      ),
    );
  };
  const text = () => ({
    fontSize: type.caption * scale(),
    lineHeight: 17 * scale(),
    numberOfLines: 1,
  });
  return (
    <View
      accessible={false}
      onLayout={e => (room.set(e.bounds.size), fit())}
      style={{
        position: 'absolute',
        left: space.md,
        right: space.md,
        top: props.top,
        bottom: space.sm,
        alignItems: 'flex-start',
        pointerEvents: 'none',
      }}
    >
      <View
        testID="player-stats"
        onLayout={e => ((card = e.bounds.size), fit())}
        style={{
          padding: space.sm * scale(),
          borderRadius: 8,
          backgroundColor: tint('video', 0.68),
        }}
      >
        <Each
          of={statsRows(props.figures ?? UNKNOWN)}
          key={([label]: [string, string]) => label}
        >
          {row => (
            <View style={{flexDirection: 'row'}}>
              <Text
                style={{
                  ...text(),
                  width: 64 * scale(),
                  color: tint('on-video', 0.7),
                }}
              >
                {row()[0]}
              </Text>
              <Text
                style={{
                  ...text(),
                  color: tint('on-video'),
                  fontVariant: ['tabular-nums'],
                }}
              >
                {row()[1]}
              </Text>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}
