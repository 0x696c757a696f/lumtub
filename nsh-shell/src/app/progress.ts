// Where each video stopped, as the Flutter app keeps it (lib/library_store.dart
// `WatchProgress`); what is kept and where a video resumes is worked out in
// Rust (`WatchProgress`). Written at most twice a minute, and when a video
// ends.
import {signal, Storage} from 'nsh';
import {WatchProgress} from 'lumtub-native';
import {incognito, recordProgress} from './preferences';

const KEY = 'progress';
/** How long after a change the positions are written, in milliseconds. */
const WRITE_AFTER = 30_000;

/** Video id to [seconds in, seconds long], oldest first. */
export const progress = signal<Map<string, [number, number]>>(new Map());
let writing: ReturnType<typeof setTimeout> | undefined;

function write(): void {
  if (writing) return;
  writing = setTimeout(flush, WRITE_AFTER);
}

/** Writes the positions now. */
export function flush(): Promise<void> {
  if (writing) clearTimeout(writing);
  writing = undefined;
  return Storage.setItem(KEY, JSON.stringify([...progress()]));
}

/** Reads the kept positions. */
export async function startProgress(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  progress.set(
    new Map(
      WatchProgress.parse(raw ?? '').map(s => [s.id, [s.at, s.long]] as const),
    ),
  );
}

/** The share of video [id] watched, 0 to 1; none when it was never played. */
export function watched(id: string): number | undefined {
  const entry = progress().get(id);
  return entry && (WatchProgress.share(...entry) ?? undefined);
}

/** Whether video [id] was watched to the end. */
export function finished(id: string): boolean {
  const entry = progress().get(id);
  return entry !== undefined && WatchProgress.finished(...entry);
}

/** Where video [id] resumes, in seconds; 0 for the beginning. */
export function resumeAt(id: string): number {
  const entry = progress().get(id);
  return entry ? WatchProgress.resumeAt(...entry) : 0;
}

/** Opens video [id] at [seconds] the next time it starts playing, as a
 * saved word's moment does. */
export function playFrom(id: string, seconds: number): void {
  WatchProgress.playFrom(id, seconds);
}

/** Where [id] was asked to open at by `playFrom`, once. */
export function takeMoment(id: string): number | undefined {
  return WatchProgress.takeMoment(id) ?? undefined;
}

/** Remembers that video [id] of [duration] seconds is at [position];
 * nothing in incognito or with Save playback position off. */
export function record(id: string, position: number, duration: number): void {
  if (!id || duration <= 0 || incognito() || !recordProgress()) return;
  const next = new Map(progress());
  next.delete(id);
  const {at, long, drop} = WatchProgress.stopped(position, duration, next.size);
  next.set(id, [at, long]);
  let over = drop;
  for (const oldest of next.keys()) {
    if (over-- <= 0) break;
    next.delete(oldest);
  }
  progress.set(next);
  write();
}

/** Takes video [id] off Continue watching. */
export function forget(id: string): void {
  if (!progress().has(id)) return;
  const next = new Map(progress());
  next.delete(id);
  progress.set(next);
  write();
}

export function forgetAllProgress(): void {
  progress.set(new Map());
  void flush();
}
