import {Image, signal, View} from 'nsh';
import {Icon} from './Icon';
import {PictureWarmth} from './PictureWarmth';
import type {VideoSummary} from 'lumtub-native';
import {ownThumbnail, thumbnailFor} from '../app/dearrow';
import {duration} from './tokens';

/** How long an address is left alone after the server said the picture is
 * not there (HTTP 4xx), and after any other failure, in milliseconds. */
export const PICTURE_COOL = {missing: 10 * 60_000, failed: 30_000} as const;
/** The most failed addresses remembered, the oldest forgotten first. */
const FAILED_MOST = 500;
/** Until when each failed address is left alone, for every picture of the
 * app: a row made again at a change of its list asks for none of them once
 * more. */
const coolUntil = new Map<string, number>();

/** The first of [choices] that is not left alone at [now]; none (empty)
 * when all are (lib/thumbnail_cache.dart `CachedThumbnail.fallback`). */
export function pictureAmong(
  choices: readonly string[],
  cool: ReadonlyMap<string, number>,
  now: number,
): string {
  return choices.find(choice => now >= (cool.get(choice) ?? 0)) ?? '';
}

/** [choices] with YouTube's WebP copy of a picture ahead of each JPEG: about a
 * third smaller, and only a few old videos lack it. */
export function smallerFirst(choices: readonly string[]): string[] {
  return choices.flatMap(choice => {
    const webp = choice.replace(
      /^(https:\/\/i\.ytimg\.com\/vi)\/([\w-]+\/\w+)\.jpg$/,
      '$1_webp/$2.webp',
    );
    return webp === choice ? [choice] : [webp, choice];
  });
}

/** [address] failed to load at [now], with [message]. */
function cooled(address: string, message: string, now: number): void {
  const wait = /HTTP 4\d\d/.test(message)
    ? PICTURE_COOL.missing
    : PICTURE_COOL.failed;
  coolUntil.delete(address);
  coolUntil.set(address, now + wait);
  const oldest = coolUntil.keys().next();
  if (coolUntil.size > FAILED_MOST && !oldest.done)
    coolUntil.delete(oldest.value);
}

/** A video's picture, filling the frame it stands in. DeArrow's picture
 * (Settings) is made when first asked for and may not come, and the larger
 * sizes (Settings, "Thumbnail quality") exist only for some videos: the
 * others show YouTube's own, in the size it makes for all of them. */
export function Thumbnail(props: {
  video: Pick<VideoSummary, 'id' | 'thumbnail'>;
  /** The largest there is, for a picture as wide as the page. */
  large?: boolean;
  /** A row's little picture, 320 wide whatever Settings says. */
  small?: boolean;
  class?: string;
}) {
  const failures = signal(0);
  const address = () => {
    failures();
    const own = props.large
      ? `https://i.ytimg.com/vi/${props.video.id}/maxresdefault.jpg`
      : ownThumbnail(props.video, props.small);
    const first = props.large ? own : thumbnailFor(props.video, props.small);
    const least = own.replace(/\/(maxres|sd)default\.jpg$/, '/hqdefault.jpg');
    return pictureAmong(
      smallerFirst([first, own, least]),
      coolUntil,
      Date.now(),
    );
  };
  return (
    <If
      when={address()}
      else={
        // No picture to be had: say that one stood here.
        <View
          accessible={false}
          style={{
            width: '100%',
            height: '100%',
            alignItems: 'center',
            justifyContent: 'center',
          }}
        >
          <Icon name="television" size={32} tone="muted-foreground" />
        </View>
      }
    >
      <Image
        src={address()}
        onError={e => {
          const gone = address();
          if (!gone) return;
          cooled(gone, e.message, Date.now());
          failures.set(failures() + 1);
        }}
        accessible={false}
        fadeDuration={duration('normal')}
        class={props.class}
        style={{width: '100%', height: '100%', objectFit: 'cover'}}
      />
      <PictureWarmth />
    </If>
  );
}
