// Videos and channels marked "Not interested" on the home feed, kept on
// this device (lib/recommendations.dart `NotInterested`): the videos are
// never shown again and each mark ranks its channel lower.
import {tr} from './l10n';
import {reflow} from './reflow';
import {say} from './say';
import {signal, Storage} from 'nsh';
import type {VideoSummary} from 'lumtub-native';

const KEY = 'notInterested';
/** The most videos and channel marks kept, the oldest dropped first. */
const MAX_KEPT = 2000;

interface NotInterested {
  videos: string[];
  /** Channel keys (`channelId`, else `name:` and the name), once a mark. */
  channels: string[];
}

export const notInterested = signal<NotInterested>({videos: [], channels: []});

/** Reads the kept marks; a list of the wrong shape is dropped. */
export async function startNotInterested(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  try {
    const kept = (raw ? JSON.parse(raw) : {}) as Partial<NotInterested>;
    const strings = (list: unknown) =>
      Array.isArray(list)
        ? list
            .filter((e): e is string => typeof e === 'string')
            .slice(-MAX_KEPT)
        : [];
    notInterested.set({
      videos: strings(kept.videos),
      channels: strings(kept.channels),
    });
  } catch {
    notInterested.set({videos: [], channels: []});
  }
}

/** Marks [video] "Not interested". */
export function dismiss(video: VideoSummary): void {
  reflow();
  const now = notInterested();
  const channel = video.channelId || `name:${video.channel}`;
  notInterested.set({
    videos: [...now.videos, video.id].slice(-MAX_KEPT),
    channels: [...now.channels, channel].slice(-MAX_KEPT),
  });
  void Storage.setItem(KEY, JSON.stringify(notInterested()));
  say(tr("You'll see fewer recommendations like this"));
}

/** Clears every mark: the videos and channels show up again. */
export function clearNotInterested(): void {
  notInterested.set({videos: [], channels: []});
  void Storage.setItem(KEY, JSON.stringify(notInterested()));
}
