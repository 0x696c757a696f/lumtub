// Watch history on this device, as the Flutter app keeps it
// (lib/video_repository.dart): the videos opened, newest first, each once,
// at most HISTORY_LIMIT. Written a moment after a change, not on each one.
import {signal, Storage} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {incognito, recordHistory} from './preferences';

/** The most entries kept (`historyLimit`). */
export const HISTORY_LIMIT = 5000;
const KEY = 'history';
/** How long after a change the history is written, in milliseconds. */
const WRITE_AFTER = 1000;

export interface Watched {
  video: VideoSummary;
  /** When it was opened, in milliseconds since 1970. */
  at: number;
}

export const history = signal<Watched[]>([]);
let writing: ReturnType<typeof setTimeout> | undefined;

function write(): void {
  if (writing) clearTimeout(writing);
  writing = setTimeout(() => {
    writing = undefined;
    void Storage.setItem(KEY, JSON.stringify(history()));
  }, WRITE_AFTER);
}

function valid(entry: unknown): entry is Watched {
  const e = entry as Watched;
  return (
    typeof e?.at === 'number' &&
    typeof e.video?.id === 'string' &&
    typeof e.video.title === 'string'
  );
}

/** [video] as kept before videos had a kind (all were videos) or said
 * whether only members can watch them. */
export function stored(video: VideoSummary): VideoSummary {
  return {
    ...video,
    kind: video.kind || 'video',
    members: video.members === true,
  };
}

/** Reads the kept history; entries of the wrong shape are dropped. */
export async function startHistory(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  try {
    const kept: unknown = raw ? JSON.parse(raw) : [];
    if (Array.isArray(kept)) {
      history.set(
        kept
          .filter(valid)
          .slice(0, HISTORY_LIMIT)
          .map(e => ({...e, video: stored(e.video)})),
      );
    }
  } catch {
    history.set([]);
  }
}

/** Puts [video] first, opened now. */
export function remember(video: VideoSummary): void {
  // Incognito mode, or Settings' "Save watch history" off.
  if (incognito() || !recordHistory()) return;
  const rest = history().filter(e => e.video.id !== video.id);
  history.set([{video, at: Date.now()}, ...rest].slice(0, HISTORY_LIMIT));
  write();
}

export function forget(id: string): void {
  history.set(history().filter(e => e.video.id !== id));
  write();
}

export function forgetAll(): void {
  history.set([]);
  write();
}
