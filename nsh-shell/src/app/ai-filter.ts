// Videos YouTube labels as made with AI, hidden as their answers come in
// (lib/ai_filter.dart). Lists read from the Rust side already leave out
// the videos known; the rest are asked about once as they show.
import {signal} from 'nsh';
import {AiFilter, type VideoSummary} from 'lumtub-native';
import {aiFilter} from './preferences';
import {isFollowing} from './follows';

/** Videos found labeled since the start. */
const hidden = signal<ReadonlySet<string>>(new Set());
/** Videos asked about already, or being asked about. */
const asked = new Set<string>();

function isVideo(item: {id: string}): item is VideoSummary {
  return (item as Partial<VideoSummary>).kind === 'video';
}

/** [items] without the videos found labeled as AI; the videos among them
 * not asked about yet are asked about. Followed channels are left alone. */
export function withoutAi<T extends {id: string}>(items: T[]): T[] {
  if (aiFilter() === 'off') return items;
  const fresh = items
    .filter(v => isVideo(v) && !asked.has(v.id) && !isFollowing(v.channelId))
    .map(v => v.id);
  if (fresh.length > 0) {
    for (const id of fresh) asked.add(id);
    void AiFilter.check(fresh).then(
      (found: string[]) => {
        if (found.length > 0) hidden.set(new Set([...hidden(), ...found]));
      },
      () => undefined,
    );
  }
  const now = hidden();
  return now.size === 0
    ? items
    : items.filter(
        v => !now.has(v.id) || (isVideo(v) && isFollowing(v.channelId)),
      );
}
