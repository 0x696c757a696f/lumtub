// What another app shares to Lumtub, or a YouTube link opened with it
// (Android, OpenActivity.java): a video opens, other words are searched for.

import {Phone, VideoFacts} from 'lumtub-native';
import {navigate} from './nav';
import {playFrom} from './progress';
import {openVideo, videoOf} from './queue';

/** How long a linked video waits for its title before it opens without, in
 * milliseconds. */
const NAME_WAIT = 1500;

/** Opens what was shared since the last call, if anything. */
export async function openShared(): Promise<void> {
  const shared = Phone.takeShared();
  if (!shared) return;
  if (!shared.video) {
    navigate({name: 'search', query: shared.words});
    return;
  }
  const video = videoOf(shared.video, '');
  const named = await Promise.race([
    VideoFacts.nameLinked([video]).catch(() => []),
    new Promise<[]>(done => setTimeout(() => done([]), NAME_WAIT)),
  ]);
  if (shared.seconds > 0) playFrom(video.id, shared.seconds);
  openVideo(named[0] ?? video);
}
