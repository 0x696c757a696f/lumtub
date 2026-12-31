// Watch history on this device, as the Flutter app keeps it
// (lib/video_repository.dart): the videos opened, newest first, each once,
// at most HISTORY_LIMIT. Written a moment after a change, not on each one.
import {signal, Storage} from 'nsh';
import {VideoFacts, type VideoSummary, type WatchDetails} from 'lumtub-native';
import {incognito, recordHistory} from './preferences';

/** The most entries kept (`historyLimit`). */
export const HISTORY_LIMIT = 5000;
const KEY = 'history';
/** How long after a change the history is written, in milliseconds. */
const WRITE_AFTER = 1000;
/** The streams asked at a time whether they still run, and how long until
 * the next time, in milliseconds. */
const LOOKS = 20;
const LOOK_EVERY = 10 * 60_000;

export interface Watched {
  video: VideoSummary;
  /** When it was opened, in milliseconds since 1970. */
  at: number;
  /** It was live or yet to start when it was watched, whatever it is now. */
  stream?: boolean;
}

/** Whether [entry] was watched as a livestream. */
export function wasStream(entry: Watched): boolean {
  return (
    entry.stream === true || entry.video.live || entry.video.starts != null
  );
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

let looked = 0;

/** Asks which of the streams kept as live or upcoming still are, since a
 * video stays as it was when it was watched (`checkHistoryLive`). */
export async function lookAtStreams(): Promise<void> {
  if (Date.now() - looked < LOOK_EVERY) return;
  const marked = history()
    .filter(e => e.video.live || e.video.starts != null)
    .slice(0, LOOKS)
    .map(e => e.video.id);
  if (marked.length === 0) return;
  looked = Date.now();
  const now = await VideoFacts.live(marked);
  const live = new Set(now.live);
  const over = new Set(now.over);
  if (!history().some(e => changes(e.video, live, over))) return;
  history.set(
    history().map(e =>
      changes(e.video, live, over)
        ? {
            ...e,
            stream: true,
            // The count was of the people watching it then.
            video: {
              ...e.video,
              live: live.has(e.video.id),
              starts: null,
              views: null,
              count: '',
            },
          }
        : e,
    ),
  );
  write();
}

function changes(
  video: VideoSummary,
  live: ReadonlySet<string>,
  over: ReadonlySet<string>,
): boolean {
  if (live.has(video.id)) return !video.live || video.starts != null;
  return over.has(video.id) && (video.live || video.starts != null);
}

/** Puts [video] first, opened now. */
export function remember(video: VideoSummary): void {
  // Incognito mode, or Settings' "Save watch history" off.
  if (incognito() || !recordHistory()) return;
  const before = history().find(e => e.video.id === video.id);
  const rest = history().filter(e => e !== before);
  const entry: Watched = {video, at: Date.now()};
  if (wasStream(entry) || (before && wasStream(before))) entry.stream = true;
  history.set([entry, ...rest].slice(0, HISTORY_LIMIT));
  write();
}

/** Completes the entry of video [id] with what its watch page's [details]
 * say and its card did not, [seconds] its length when the player knows it;
 * the completed video, or none when that adds nothing. */
export function fillFromDetails(
  id: string,
  details: WatchDetails,
  seconds?: number,
): VideoSummary | undefined {
  const entry = history().find(e => e.video.id === id);
  if (!entry) return undefined;
  const video = VideoFacts.fromDetails(
    entry.video,
    details.title,
    details.channel ?? null,
    details.views,
    details.published ?? null,
    seconds ?? null,
  );
  if (!video) return undefined;
  history.set(history().map(e => (e === entry ? {...e, video} : e)));
  write();
  return video;
}

let naming = false;

/** Names the entries kept without a title or channel, such as videos opened
 * from a link, once a session (`_nameLinkedVideos`). */
export async function nameLinked(): Promise<void> {
  if (naming) return;
  naming = true;
  const named = await VideoFacts.nameLinked(history().map(e => e.video));
  if (named.length === 0) return;
  const byId = new Map(named.map(v => [v.id, v]));
  history.set(
    history().map(e => ({...e, video: byId.get(e.video.id) ?? e.video})),
  );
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
