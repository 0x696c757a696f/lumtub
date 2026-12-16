import {Text, View} from 'nsh';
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
  target: string | null;
  hwdec: string | null;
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
  target: null,
  hwdec: null,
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
    f.target === null
      ? tr('Not confirmed')
      : HDR_TRANSFERS.includes(f.target)
        ? 'HDR'
        : tr('HDR mapped to standard range');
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
 * refreshed every second by the watch page; they take no presses. */
export function PlayerStats(props: {
  figures: PlayerFigures | null;
  top: number;
}) {
  return (
    <View
      accessible={false}
      style={{
        position: 'absolute',
        left: space.md,
        top: props.top,
        padding: space.sm,
        borderRadius: 8,
        backgroundColor: tint('video', 0.68),
        pointerEvents: 'none',
      }}
    >
      {statsRows(props.figures ?? UNKNOWN).map(([label, value]) => (
        <View style={{flexDirection: 'row'}}>
          <Text
            style={{
              width: 64,
              color: tint('on-video', 0.7),
              fontSize: type.caption,
              lineHeight: 17,
            }}
          >
            {label}
          </Text>
          <Text
            style={{
              color: tint('on-video'),
              fontSize: type.caption,
              lineHeight: 17,
              fontVariant: ['tabular-nums'],
            }}
          >
            {value}
          </Text>
        </View>
      ))}
    </View>
  );
}
