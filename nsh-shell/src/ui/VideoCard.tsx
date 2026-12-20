import {Image, signal, Text, token, View} from 'nsh';
import {Button as BaseButton} from 'nsh/base';
import type {VideoSummary} from 'lumtub-native';
import {Button} from './Button';
import {Choice} from './Choice';
import {Icon} from './Icon';
import {DifficultyBadge} from './DifficultyBadge';
import {Surface} from './Surface';
import {moving, space, type} from './tokens';
import {WithVideoMenu} from './VideoMenu';
import {MembersBadge, spokenFacts, statusOf} from './VideoBadges';
import {WatchedBar} from './WatchedBar';
import {watched as fractionWatched} from '../app/progress';
import {tr, trMessage, trn} from '../app/l10n';
import {thumbnailFor, titleFor} from '../app/dearrow';
import {translatedTitle} from '../app/titles';
import {spokenTitle, TitleText} from './TitleText';
import {tint} from './colors';

/** The live badge's red, the Flutter app's (lib/ui/video_card.dart). */
const LIVE_RED = () => tint('live');

/** Views, or people watching a live stream, in the language shown; a
 * playlist's videos. */
export function audience(video: VideoSummary): string {
  if (!video.count) return '';
  if (video.kind === 'playlist')
    return trn(video.count, '{0} video', '{0} videos');
  return tr(video.live ? '{0} watching' : '{0} views', video.count);
}

/** The word for each kind of home feed reason (lib/feed_reason.dart
 * `ReasonKind`). */
const REASON_KINDS: Record<string, string> = {
  following: 'Following',
  justPosted: 'Just posted',
  oftenWatched: 'Often watched',
  related: 'Related',
  similar: 'Similar',
  nextUp: 'Next up',
  searched: 'Searched',
  explore: 'Explore',
  popular: 'Popular',
  youtube: 'Recommended',
};

/** [reason] as its card shows it: a word for its kind and the full text. */
export function readReason(
  reason: string | undefined,
): {label: string; text: string} | undefined {
  if (!reason) return undefined;
  const at = reason.indexOf('\u001f');
  const text = trMessage(at < 0 ? reason : reason.slice(at + 1));
  const kind = at < 0 ? undefined : REASON_KINDS[reason.slice(0, at)];
  return {label: kind ? tr(kind) : text, text};
}

/** Whether [video] is a YouTube playlist or album, which opens its page. */
export function isPlaylist(video: VideoSummary): boolean {
  return video.kind === 'playlist';
}

/** A video in a grid, as the Flutter app's `VideoCard`
 * (lib/ui/video_card.dart): the picture with its length, the title on two
 * lines, then the channel and views. A playlist (`PlaylistCard`) has its
 * videos over the picture's end and no video menu. */
export function VideoCard(props: {
  video: VideoSummary;
  width: number;
  onOpen: (video: VideoSummary) => void;
  /** Takes the video off the list (the history's "Delete from history"),
   * from a button over the picture's corner. */
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
  /** Why the home feed shows it: its kind, U+001F, then a message. */
  reason?: string;
  /** When it was watched ("3 days ago"), on a line of its own
   * (`WatchedLine`), in the watch history. */
  watched?: string;
  /** Hears that the learner found the video too hard (true) or too easy,
   * from a menu over the picture's corner. */
  onFelt?: (tooHard: boolean) => void;
}) {
  const translation = translatedTitle(
    () => titleFor(props.video),
    () => props.video,
  );
  const why = () => readReason(props.reason);
  const playlist = () => isPlaylist(props.video);
  const percentWatched = () => {
    const share = fractionWatched(props.video.id) ?? 0;
    return share >= 0.02 ? tr('{0}% watched', Math.round(share * 100)) : '';
  };
  const meta = () =>
    playlist()
      ? props.video.channel
        ? tr('{0} · Playlist', props.video.channel)
        : tr('Playlist')
      : [props.video.channel, audience(props.video)]
          .filter(part => part)
          .join(' · ');
  const badge = () => statusOf(props.video) || props.video.length;
  /** The skin's card surface round the card leaves this much room. */
  const pad = () => token('card-padding');
  /** The larger thumbnail sizes exist only for some videos; hqdefault always does. */
  const missing = signal(false);
  const inner = () => Math.max(0, props.width - pad() * 2);
  return (
    <WithVideoMenu
      video={props.video}
      width={props.width}
      disabled={playlist()}
      onOpen={() => props.onOpen(props.video)}
    >
      <Surface
        part="card"
        hover
        class="group rounded-(--radius-lg)"
        style={{width: props.width, padding: pad()}}
      >
        <BaseButton
          accessibilityLabel={[
            spokenTitle(titleFor(props.video), translation()),
            why()?.text ?? '',
            playlist() ? tr('Playlist') : '',
            ...(playlist() ? [] : spokenFacts(props.video)),
            props.video.channel,
            audience(props.video),
            percentWatched(),
            props.watched ? tr('Watched {0}', props.watched) : '',
          ]
            .filter(part => part)
            .join(', ')}
          onPress={() => props.onOpen(props.video)}
          class="group rounded-(--radius-lg) focus-visible:ring-2 focus-visible:ring-ring"
          style={{
            width: inner(),
            gap: space.sm,
            paddingBottom: pad() > 0 ? 0 : space.sm,
          }}
        >
          <View
            class="bg-muted rounded-(--radius-thumbnail)"
            style={{
              width: inner(),
              height: (inner() * 9) / 16,
              overflow: 'hidden',
            }}
          >
            <Image
              src={
                missing()
                  ? thumbnailFor(props.video).replace(
                      /\/(maxres|sd)default\.jpg$/,
                      '/hqdefault.jpg',
                    )
                  : thumbnailFor(props.video)
              }
              onError={() => missing.set(true)}
              accessible={false}
              class={`group-hover:scale-105 ${moving('transition-transform duration-200')}`}
              style={{width: '100%', height: '100%', objectFit: 'cover'}}
            />
            <If when={playlist()} else={<WatchedBar id={props.video.id} />}>
              <View
                style={{
                  position: 'absolute',
                  top: 0,
                  bottom: 0,
                  right: 0,
                  width: 96,
                  alignItems: 'center',
                  justifyContent: 'center',
                  gap: 2,
                  backgroundColor: tint('video', 0.65),
                }}
              >
                <Icon name="playlist" size={28} tone="on-video" />
                <If when={props.video.count}>
                  <Text
                    style={{color: tint('on-video'), fontSize: type.caption}}
                  >
                    {audience(props.video)}
                  </Text>
                </If>
              </View>
            </If>
            <If when={!playlist()}>
              <DifficultyBadge id={props.video.id} />
            </If>
            <If when={props.video.members && !playlist()}>
              <MembersBadge />
            </If>
            <If when={badge()}>
              <View
                style={{
                  position: 'absolute',
                  right: 6,
                  bottom: 6,
                  borderRadius: 4,
                  paddingHorizontal: 4,
                  paddingVertical: 1,
                  backgroundColor: props.video.live
                    ? LIVE_RED()
                    : tint('video', 0.8),
                }}
              >
                <Text
                  class="font-mono"
                  style={{
                    color: tint('on-video'),
                    fontSize: type.caption,
                    fontWeight: '600',
                    fontVariant: ['tabular-nums'],
                  }}
                >
                  {badge()}
                </Text>
              </View>
            </If>
          </View>
          <View style={{paddingHorizontal: 2, gap: space.xs}}>
            <TitleText
              text={titleFor(props.video)}
              translation={translation()}
              lines={2}
              look={{fontSize: type.body, lineHeight: 19, fontWeight: '500'}}
            />
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.xs,
              }}
            >
              <If when={why()}>
                {reason => <ReasonTag label={reason().label} />}
              </If>
              <Text
                class="text-muted-foreground"
                style={{
                  flexShrink: 1,
                  fontSize: type.caption,
                  numberOfLines: 1,
                }}
              >
                {meta()}
              </Text>
            </View>
            <If when={props.watched}>
              {when => <WatchedLine when={when()} />}
            </If>
          </View>
        </BaseButton>
        <If when={props.onRemove}>
          {remove => (
            <View
              class="opacity-0 group-hover:opacity-100 focus-within:opacity-100"
              style={{
                position: 'absolute',
                top: 6,
                right: 6,
                borderRadius: 6,
                backgroundColor: tint('video', 0.6),
              }}
            >
              <Button
                label={props.removeLabel ?? tr('Remove')}
                icon="x"
                iconOnly
                variant="video"
                size="sm"
                onPress={() => remove()(props.video)}
              />
            </View>
          )}
        </If>
        <If when={props.onFelt}>
          {felt => (
            <View
              class="opacity-0 group-hover:opacity-100 focus-within:opacity-100"
              style={{position: 'absolute', top: 6, right: 6}}
            >
              <Choice
                icon="dotsThreeVertical"
                label={tr('Too hard or too easy?')}
                items={[
                  {value: 'hard', title: tr('Too hard for me')},
                  {value: 'easy', title: tr('Too easy for me')},
                ]}
                value=""
                onChange={value => felt()(value === 'hard')}
              />
            </View>
          )}
        </If>
      </Surface>
    </WithVideoMenu>
  );
}

/** Why the home feed shows a video, in a word (`ReasonTag`). */
export function ReasonTag(props: {label: string}) {
  return (
    <Text
      class="bg-primary/15 text-primary rounded-sm"
      style={{
        maxWidth: 120,
        paddingHorizontal: 5,
        fontSize: type.small,
        fontWeight: '500',
        numberOfLines: 1,
      }}
    >
      {props.label}
    </Text>
  );
}

/** When a video was watched, on a line of its own (`WatchedLine`). */
export function WatchedLine(props: {when: string}) {
  return (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}>
      <Icon name="clockCounterClockwise" size={12} tone="muted-foreground" />
      <Text
        class="text-muted-foreground"
        style={{flex: 1, fontSize: type.caption, numberOfLines: 1}}
      >
        {tr('Watched {0}', props.when)}
      </Text>
    </View>
  );
}
