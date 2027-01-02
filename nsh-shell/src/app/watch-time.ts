// 观看统计: the time videos play, counted a minute at a time into the
// Rust side's `data/watch_time.json` (lib/app/playback_events.dart
// `_countWatchTime`); nothing in incognito mode or with history off.
import {WatchTime} from 'lumtub-native';
import {incognito, recordHistory} from './preferences';

/** A longer gap between two reports is a sleep or a stall, not watching. */
const LONGEST_GAP = 5000;
/** How much is counted before it is written. */
const WRITE_EVERY = 60_000;

let last: number | undefined;
let counted = 0;
let channel = {key: '', name: ''};

/** Today in local time, as `YYYY-MM-DD` (`WatchTime.dayOf`). */
function today(): string {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
}

/** Hears that a video of channel [key] (named [name]) is playing now. */
export function countWatching(key: string, name: string): void {
  if (key !== channel.key) {
    restWatching();
    channel = {key, name};
  }
  const now = Date.now();
  if (last !== undefined && now - last > 0 && now - last < LONGEST_GAP)
    counted += now - last;
  last = now;
  if (counted >= WRITE_EVERY) void flushWatchTime();
}

/** Hears that nothing plays now: a pause is not watched, however short. */
export function restWatching(): void {
  if (last === undefined) return;
  last = undefined;
  void flushWatchTime();
}

/** Writes the time counted so far, as before the statistics are shown. */
export async function flushWatchTime(): Promise<void> {
  const seconds = Math.floor(counted / 1000);
  if (seconds < 1) return;
  counted -= seconds * 1000;
  if (!channel.key || !recordHistory() || incognito()) return;
  try {
    await WatchTime.add(channel.key, channel.name, seconds, today());
  } catch (error) {
    console.warn(`the watch time was not saved: ${String(error)}`);
  }
}
