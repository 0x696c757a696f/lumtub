import {Image, signal} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {thumbnailFor} from '../app/dearrow';
import {duration} from './tokens';

/** A video's picture, filling the frame it stands in. The larger sizes
 * (Settings, "Thumbnail quality") exist only for some videos: the others
 * show the one that YouTube makes for all of them. */
export function Thumbnail(props: {
  video: Pick<VideoSummary, 'id' | 'thumbnail'>;
  class?: string;
}) {
  const missing = signal(false);
  const address = () => {
    const chosen = thumbnailFor(props.video);
    return missing()
      ? chosen.replace(/\/(maxres|sd)default\.jpg$/, '/hqdefault.jpg')
      : chosen;
  };
  return (
    <Image
      src={address()}
      onError={() => missing.set(true)}
      accessible={false}
      fadeDuration={duration('normal')}
      class={props.class}
      style={{width: '100%', height: '100%', objectFit: 'cover'}}
    />
  );
}
