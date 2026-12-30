// The speed and volume last chosen on each channel, as the Flutter app keeps
// them (lib/channel_playback.dart) for "Remember speed and volume per
// channel": the newest MAX_CHANNELS channels, by id (else "name:" and the
// channel's name). Written a few seconds after a change.
import {Storage} from 'nsh';
import {Preferences} from 'lumtub-native';
import {defaultSpeed, rememberChannelPlayback} from './preferences';

/** The most channels remembered (`_most`). */
const MAX_CHANNELS = 1000;
const KEY = 'channelPlayback';
/** How long after a change the choices are written, in milliseconds. */
const WRITE_AFTER = 3000;
/** The longest channel key taken. */
const MAX_KEY = 200;

/** What was chosen on one channel. */
export interface ChannelChoice {
  rate?: number;
  volume?: number;
}

/** Channel key to its choice, oldest first. */
const kept = new Map<string, ChannelChoice>();
let writing: ReturnType<typeof setTimeout> | undefined;

/** The key of a video's channel: its id, else its name; empty for none. */
export function channelKey(channelId: string, channel: string): string {
  const key = channelId ? channelId : channel ? `name:${channel}` : '';
  return key.length <= MAX_KEY ? key : '';
}

/** What was last chosen on channel [key], when remembering is on. */
export function channelChoice(key: string): ChannelChoice | undefined {
  return rememberChannelPlayback() && key ? kept.get(key) : undefined;
}

/** The volume last chosen while watching, for videos without their own. */
let session: number | undefined;

export function sessionVolume(): number | undefined {
  return session;
}

/** Remembers [change] for channel [key], when remembering is on. Silence is
 * never remembered, and the default speed is no choice of the channel's. */
export function rememberChannel(key: string, change: ChannelChoice): void {
  const {volume, rate} = change;
  if (volume !== undefined && volume <= 0) return;
  if (volume !== undefined) session = volume;
  if (!rememberChannelPlayback() || !key) return;
  const next = {...kept.get(key), ...change};
  if (rate !== undefined && rate === defaultSpeed()) delete next.rate;
  kept.delete(key);
  if (next.rate !== undefined || next.volume !== undefined) kept.set(key, next);
  while (kept.size > MAX_CHANNELS)
    kept.delete(kept.keys().next().value as string);
  write();
}

/** Forgets every channel's choice. */
export function forgetChannels(): void {
  kept.clear();
  if (writing) clearTimeout(writing);
  writing = undefined;
  void Storage.removeItem(KEY);
}

function write(): void {
  if (writing) return;
  writing = setTimeout(() => {
    writing = undefined;
    void Storage.setItem(KEY, JSON.stringify(Object.fromEntries(kept)));
  }, WRITE_AFTER);
}

/** Reads the kept choices; entries of the wrong shape are dropped. */
export async function startChannelPlayback(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  let data: unknown;
  try {
    data = raw ? JSON.parse(raw) : {};
  } catch {
    return;
  }
  if (typeof data !== 'object' || data === null || Array.isArray(data)) return;
  for (const [key, value] of Object.entries(
    data as Record<string, unknown>,
  ).slice(-MAX_CHANNELS)) {
    if (key.length > MAX_KEY || typeof value !== 'object' || value === null)
      continue;
    const {rate, volume} = value as Record<string, unknown>;
    const choice: ChannelChoice = {};
    if (typeof rate === 'number' && Preferences.usableSpeed(rate))
      choice.rate = rate;
    if (
      typeof volume === 'number' &&
      Number.isInteger(volume) &&
      volume >= 0 &&
      volume <= 1000
    )
      choice.volume = volume;
    if (choice.rate !== undefined || choice.volume !== undefined)
      kept.set(key, choice);
  }
}
