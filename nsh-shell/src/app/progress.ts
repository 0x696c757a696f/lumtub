// Where each video stopped, as the Flutter app keeps it (lib/library_store.dart
// `WatchProgress`): seconds in and seconds long, for the last MAX_PROGRESS
// videos. A video watched to the credits is kept as finished and starts
// from the beginning. Written at most twice a minute, and when a video ends.
import {signal, Storage} from 'nsh';
import {incognito, recordProgress} from './preferences';

/** The most videos remembered (`_maxProgress`). */
const MAX_PROGRESS = 500;
const KEY = 'progress';
/** How long after a change the positions are written, in milliseconds. */
const WRITE_AFTER = 30_000;
/** Past this share of a video it counts as watched to the end. */
const FINISHED = 0.95;
/** Earlier than this, in seconds, a video starts from the beginning. */
const RESUME_FROM = 10;

/** Video id to [seconds in, seconds long], oldest first. */
export const progress = signal<Map<string, [number, number]>>(new Map());
let writing: ReturnType<typeof setTimeout> | undefined;

function write(): void {
  if (writing) return;
  writing = setTimeout(flush, WRITE_AFTER);
}

/** Writes the positions now. */
export function flush(): void {
  if (writing) clearTimeout(writing);
  writing = undefined;
  void Storage.setItem(KEY, JSON.stringify([...progress()]));
}

/** Reads the kept positions; entries of the wrong shape are dropped. */
export async function startProgress(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  try {
    const kept: unknown = raw ? JSON.parse(raw) : [];
    if (!Array.isArray(kept)) return;
    const valid = kept.filter(
      (e): e is [string, [number, number]] =>
        Array.isArray(e) &&
        typeof e[0] === 'string' &&
        Array.isArray(e[1]) &&
        Number.isFinite(e[1][0]) &&
        Number.isFinite(e[1][1]),
    );
    progress.set(new Map(valid.slice(-MAX_PROGRESS)));
  } catch {
    progress.set(new Map());
  }
}

/** The share of video [id] watched, 0 to 1; none when it was never played. */
export function watched(id: string): number | undefined {
  const entry = progress().get(id);
  return entry && entry[1] > 0 ? Math.min(1, entry[0] / entry[1]) : undefined;
}

/** Whether video [id] was watched to the end. */
export function finished(id: string): boolean {
  return (watched(id) ?? 0) >= FINISHED;
}

/** Where video [id] resumes, in seconds; 0 for the beginning. */
export function resumeAt(id: string): number {
  const entry = progress().get(id);
  if (!entry || entry[1] <= 0) return 0;
  return entry[0] >= RESUME_FROM && entry[0] / entry[1] < FINISHED
    ? entry[0]
    : 0;
}

let moment: [string, number] | undefined;

/** Opens video [id] at [seconds] the next time it starts playing, as a
 * saved word's moment does. */
export function playFrom(id: string, seconds: number): void {
  moment = [id, seconds];
}

/** Where [id] was asked to open at by `playFrom`, once. */
export function takeMoment(id: string): number | undefined {
  const at = moment?.[0] === id ? moment[1] : undefined;
  if (at !== undefined) moment = undefined;
  return at;
}

/** Remembers that video [id] of [duration] seconds is at [position];
 * nothing in incognito or with Save playback position off. */
export function record(id: string, position: number, duration: number): void {
  if (!id || duration <= 0 || incognito() || !recordProgress()) return;
  const next = new Map(progress());
  next.delete(id);
  const finished = position / duration >= FINISHED;
  next.set(id, [
    Math.round(finished ? duration : position),
    Math.round(duration),
  ]);
  for (const oldest of next.keys()) {
    if (next.size <= MAX_PROGRESS) break;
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
  flush();
}
