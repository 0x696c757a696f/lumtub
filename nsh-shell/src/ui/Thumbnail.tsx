import {Image, signal} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {ownThumbnail, thumbnailFor} from '../app/dearrow';
import {duration} from './tokens';

/** The first of [choices] that did not fail to load; the last when all did
 * (lib/thumbnail_cache.dart `CachedThumbnail.fallback`). */
export function pictureAmong(
  choices: readonly string[],
  failed: ReadonlySet<string>,
): string {
  return choices.find(choice => !failed.has(choice)) ?? choices.at(-1) ?? '';
}

/** A video's picture, filling the frame it stands in. DeArrow's picture
 * (Settings) is made when first asked for and may not come, and the larger
 * sizes (Settings, "Thumbnail quality") exist only for some videos: the
 * others show YouTube's own, in the size it makes for all of them. */
export function Thumbnail(props: {
  video: Pick<VideoSummary, 'id' | 'thumbnail'>;
  /** The largest there is, for a picture as wide as the page. */
  large?: boolean;
  class?: string;
}) {
  // At most the three addresses below.
  const failed = signal<ReadonlySet<string>>(new Set());
  const address = () => {
    const own = props.large
      ? `https://i.ytimg.com/vi/${props.video.id}/maxresdefault.jpg`
      : ownThumbnail(props.video);
    const first = props.large ? own : thumbnailFor(props.video);
    const least = own.replace(/\/(maxres|sd)default\.jpg$/, '/hqdefault.jpg');
    return pictureAmong([first, own, least], failed());
  };
  return (
    <Image
      src={address()}
      onError={() => failed.set(new Set(failed()).add(address()))}
      accessible={false}
      fadeDuration={duration('normal')}
      class={props.class}
      style={{width: '100%', height: '100%', objectFit: 'cover'}}
    />
  );
}
