import {cleanup, Image, signal, Text, token, View, type ViewRef} from 'nsh';
import {RippleButton} from './Ripple';
import {Prefetch, type VideoSummary} from 'lumtub-native';
import {Button} from './Button';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {DifficultyBadge} from './DifficultyBadge';
import {DurationBadge} from './DurationBadge';
import {pressScale} from './press-scale';
import {Surface} from './Surface';
import {
  compact,
  duration,
  fingers,
  motionReduced,
  moving,
  space,
  type,
} from './tokens';
import {Thumbnail} from './Thumbnail';
import {lowResource} from '../app/looks';
import {VideoMenuButton, WithVideoMenu} from './VideoMenu';
import {MembersBadge, spokenFacts, statusOf} from './VideoBadges';
import {WatchedBar} from './WatchedBar';
import {unseen} from '../app/page-away';
import {openFrom} from '../app/stage';
import {playing} from '../app/nav';
import {savedLater, saveLater} from '../app/playlists';
import {queueLast} from '../app/queue';
import {watched as fractionWatched} from '../app/progress';
import {tr, trMessage, trn} from '../app/l10n';
import {formatAgo} from '../app/ago';
import {isPhone, textGrowth, touchFirst} from '../app/form';
import {startOf} from '../app/schedule';
import {tv} from '../app/tv';
import {titleFor} from '../app/dearrow';
import {translatedTitle} from '../app/titles';
import {withFacts} from '../app/video-facts';
import {spokenTitle, TitleText} from './TitleText';
import {tint} from './colors';

/** How long the pointer rests on a card before its preview starts, and
 * how long each frame of it stays, in milliseconds (`_startHoverWork`). */
const PREVIEW_AFTER = 700;
const PREVIEW_STEP = 1000;
/** A YouTube video id: only such an id goes into a frame's address. */
const VIDEO_ID = /^[\w-]{11}$/;

/** The live badge's red, the Flutter app's (lib/ui/video_card.dart). */

/** Views, or people watching a live stream, in the language shown; a
 * playlist's videos. */
export function audience(video: VideoSummary): string {
  if (!video.count) return '';
  if (video.kind === 'playlist')
    return trn(video.count, '{0} video', '{0} videos');
  return tr(video.live ? '{0} watching' : '{0} views', video.count);
}

/** How long ago [video] was uploaded, in YouTube's own words where only
 * those say it; empty for lives, upcoming ones and where unsaid
 * (`MetaLine.ageOf`). */
export function age(video: VideoSummary): string {
  if (video.live || video.starts != null) return '';
  if (video.published == null) return video.age ?? '';
  return formatAgo(video.published * 1000);
}

/** What a video's line of details begins with (`MetaLine.lead`): when an
 * upcoming live starts, and its channel. */
export function lead(video: VideoSummary): string {
  const at = video.starts;
  const starts = at == null ? '' : tr('Starts {0}', startOf(at));
  return [starts, video.channel].filter(part => part).join(' · ');
}

/** A card's text narrower than this puts the channel and the age on two
 * lines (`channelOwnLine`). */
const OWN_LINE_BELOW = 220;
/** The height of a line of the title, and of the channel's words. */
const TITLE_LINE = 19;
const META_LINE = 17;
/** The height of one more line under the title: why the video is here, whose
 * it is, when it was watched. */
const line = () => 20 * textGrowth();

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
 * (lib/ui/video_card.dart): the picture with its views and length, the
 * title on two lines, why the home feed shows it, then the channel, age
 * and menu. A playlist (`PlaylistCard`) has its videos over the picture's
 * end and no video menu. */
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
}) {
  const video = withFacts(() => props.video);
  const translation = translatedTitle(
    () => titleFor(video()),
    () => video(),
  );
  const why = () => readReason(props.reason);
  const playlist = () => isPlaylist(video());
  /** Which of YouTube's three frames from the video the preview shows
   * (a quarter, half and three quarters of the way in); 0 for the
   * thumbnail. */
  const frame = signal(0);
  /** The pointer or the keyboard has been on the card: only then are the
   * buttons that show under it built, a third of a card's views. */
  const visited = signal(false);
  const hidden = unseen();
  let resting: ReturnType<typeof setTimeout> | undefined;
  let stepping: ReturnType<typeof setInterval> | undefined;
  /** A pointer resting on the card previews the video (`_hover`); nothing
   * is loaded in Low resource mode, for a live or for a playlist, and with
   * reduced motion the preview holds on its middle frame. */
  const preview = (over: boolean) => {
    if (over) visited.set(true);
    if (resting) clearTimeout(resting);
    if (stepping) clearInterval(stepping);
    resting = stepping = undefined;
    frame.set(0);
    const still = video();
    if (
      !over ||
      touchFirst ||
      lowResource() ||
      playlist() ||
      still.live ||
      still.starts != null ||
      !VIDEO_ID.test(still.id)
    )
      return;
    resting = setTimeout(() => {
      resting = undefined;
      frame.set(motionReduced() ? 2 : 1);
      // Asked for now, it opens at once when pressed.
      if (!playing() && !still.members) void Prefetch.rest(still.id);
      if (motionReduced()) return;
      stepping = setInterval(() => {
        if (hidden()) return preview(false);
        frame.set((frame() % 3) + 1);
      }, PREVIEW_STEP);
    }, PREVIEW_AFTER);
  };
  cleanup(() => preview(false));
  const percentWatched = () => {
    const share = fractionWatched(video().id) ?? 0;
    return share >= 0.02 ? tr('{0}% watched', Math.round(share * 100)) : '';
  };
  const channel = () => {
    if (playlist())
      return video().channel
        ? tr('{0} · Playlist', video().channel)
        : tr('Playlist');
    return lead(video()) || tr('YouTube');
  };
  const views = () => (playlist() ? '' : audience(video()));
  const badge = () => statusOf(video()) || video().length;
  /** The skin's card surface round the card leaves this much room. */
  const pad = () => token('card-padding');
  /** Compact type and margins; a skin's card surface keeps the roomy ones
   * (`videoCardsCompact`). */
  const dense = () => compact() && !(pad() > 0);
  const press = pressScale();
  let thumbnail: ViewRef | undefined;
  let card: ViewRef | undefined;
  const open = () => {
    openFrom(thumbnail, () => props.onOpen(video()));
  };
  const inner = () => Math.max(0, props.width - pad() * 2);
  const ownLine = () => inner() - 4 < OWN_LINE_BELOW;
  const metaHeight = () =>
    ownLine() ? 24 + line() : Math.max(24, META_LINE * textGrowth());
  /** The room the menu's button takes at the channel line's end. */
  const menuWidth = () => (playlist() ? 0 : fingers() ? 40 : 24);
  return (
    <WithVideoMenu
      video={video()}
      width={props.width}
      disabled={playlist()}
      onOpen={open}
      onRemove={props.onRemove}
      removeLabel={props.removeLabel}
      returnFocus={() => card?.focus()}
    >
      {hold => (
        <Surface
          part="card"
          hover
          onHover={preview}
          corner="radius-lg"
          class={`group ${press.class()}`}
          style={{width: props.width, padding: pad()}}
        >
          <RippleButton
            accessibilityLabel={[
              spokenTitle(titleFor(video()), translation()),
              why()?.text ?? '',
              playlist() ? tr('Playlist') : '',
              ...(playlist() ? [] : spokenFacts(video())),
              video().channel,
              audience(video()),
              age(video()),
              percentWatched(),
              props.watched ? tr('Watched {0}', props.watched) : '',
            ]
              .filter(part => part)
              .join(', ')}
            ref={(view: ViewRef) => (card = view)}
            onPress={open}
            onLongPress={hold}
            onPressDown={press.down}
            onPressUp={press.up}
            onFocus={tv() ? undefined : () => visited.set(true)}
            class="group rounded-(--radius-lg) focus-visible:ring-2 focus-visible:ring-primary"
            style={{width: inner()}}
          >
            <View
              ref={(view: ViewRef) => (thumbnail = view)}
              class="bg-raised rounded-(--radius-thumbnail)"
              style={{
                width: inner(),
                height: (inner() * 9) / 16,
                overflow: 'hidden',
              }}
            >
              <Thumbnail
                video={video()}
                class={`group-hover:scale-105 ${moving('transition-transform duration-200')}`}
              />
              <If when={frame() > 0}>
                <Image
                  src={`https://i.ytimg.com/vi/${video().id}/mq${frame()}.jpg`}
                  accessible={false}
                  fadeDuration={duration('normal')}
                  style={{
                    position: 'absolute',
                    left: 0,
                    top: 0,
                    width: '100%',
                    height: '100%',
                    objectFit: 'cover',
                  }}
                />
                <View
                  testID="preview-steps"
                  accessible={false}
                  style={{
                    position: 'absolute',
                    left: 8,
                    right: 8,
                    top: 8,
                    flexDirection: 'row',
                  }}
                >
                  {[1, 2, 3].map(step => (
                    <View
                      style={{
                        flex: 1,
                        height: 3,
                        marginHorizontal: 2,
                        borderRadius: 2,
                        backgroundColor: tint(
                          'on-video',
                          step <= frame() ? 1 : 0.38,
                        ),
                      }}
                    />
                  ))}
                </View>
              </If>
              <If when={playlist()} else={<WatchedBar id={video().id} />}>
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
                  <If when={video().count}>
                    <Text
                      style={{color: tint('on-video'), fontSize: type.caption}}
                    >
                      {audience(video())}
                    </Text>
                  </If>
                </View>
              </If>
              <If when={!playlist()}>
                <DifficultyBadge id={video().id} below={video().members} />
              </If>
              <If when={video().members && !playlist()}>
                <MembersBadge top />
              </If>
              <If when={views()}>
                <View
                  accessible={false}
                  style={{
                    position: 'absolute',
                    left: 0,
                    right: 0,
                    bottom: 0,
                    height: 48,
                    backgroundImage: `linear-gradient(to bottom, transparent, ${tint('video', 0.55)} 60%, ${tint('video', 0.75)})`,
                  }}
                />
                <Text
                  style={{
                    position: 'absolute',
                    left: 8,
                    right: 80,
                    // Its ink where Flutter's line and weight put it.
                    bottom: 9,
                    color: tint('on-video'),
                    fontSize: type.caption,
                    fontWeight: '600',
                    numberOfLines: 1,
                  }}
                >
                  {views()}
                </Text>
                <WatchedBar id={video().id} />
              </If>
              <If when={badge()}>
                <DurationBadge
                  label={badge()}
                  live={video().live}
                  onShade={!!views() && !statusOf(video())}
                />
              </If>
            </View>
            <View
              style={{
                paddingHorizontal: 2,
                paddingTop: dense() ? 6 : isPhone() ? 11 : 12,
                paddingBottom: 4,
              }}
            >
              <View style={{minHeight: 2 * TITLE_LINE * textGrowth()}}>
                <TitleText
                  text={titleFor(video())}
                  translation={translation()}
                  lines={2}
                  look={{
                    fontSize: dense() ? type.menu : type.body,
                    lineHeight: TITLE_LINE,
                    fontWeight: '500',
                  }}
                />
              </View>
              <If when={why()}>
                {reason => (
                  <View
                    style={{
                      height: line(),
                      marginTop: touchFirst ? -2 : 0,
                      flexDirection: 'row',
                      alignItems: 'center',
                    }}
                  >
                    <ReasonTag label={reason().text} wide />
                  </View>
                )}
              </If>
              <View
                style={{
                  height: metaHeight(),
                  paddingRight: menuWidth(),
                  flexDirection: ownLine() ? 'column' : 'row',
                  alignItems: ownLine() ? 'flex-start' : 'center',
                  justifyContent: ownLine() ? 'center' : 'flex-start',
                }}
              >
                <Text
                  class="text-foreground"
                  style={{
                    flexShrink: 1,
                    maxWidth: '100%',
                    fontSize: type.caption,
                    opacity: 0.75,
                    numberOfLines: 1,
                  }}
                >
                  {channel()}
                </Text>
                <Text
                  class="text-muted-foreground"
                  style={{
                    flexShrink: 0,
                    fontSize: type.caption,
                    numberOfLines: 1,
                  }}
                >
                  {ownLine() || !age(video())
                    ? age(video())
                    : ` · ${age(video())}`}
                </Text>
              </View>
              <If when={props.watched}>
                {when => <WatchedLine when={when()} />}
              </If>
            </View>
          </RippleButton>
          <If when={!playlist()}>
            <View
              style={{
                position: 'absolute',
                right: pad(),
                bottom:
                  pad() +
                  4 +
                  (props.watched ? line() : 0) +
                  (metaHeight() - 24) / 2,
              }}
            >
              <VideoMenuButton
                video={video()}
                onOpen={open}
                onRemove={props.onRemove}
                removeLabel={props.removeLabel}
              />
            </View>
          </If>
          <If when={visited() && !touchFirst && !playlist()}>
            <View
              class="opacity-0 group-hover:opacity-100 group-focus-within:opacity-100"
              style={{
                position: 'absolute',
                top: pad() + 8,
                right: pad() + 8 + (props.onRemove ? 36 : 0),
                flexDirection: 'row',
                gap: 4,
              }}
            >
              <QuickButton
                icon="clock"
                fill={savedLater(video().id)}
                label={
                  savedLater(video().id)
                    ? tr('Remove from Watch later')
                    : tr('Watch later')
                }
                onPress={() => saveLater(video())}
              />
              <If when={video().starts == null}>
                <QuickButton
                  icon="queue"
                  label={tr('Add to play queue')}
                  onPress={() => queueLast(video())}
                />
              </If>
            </View>
          </If>
          <If when={visited() ? props.onRemove : undefined}>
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
                  onPress={() => remove()(video())}
                />
              </View>
            )}
          </If>
        </Surface>
      )}
    </WithVideoMenu>
  );
}

/** One of the buttons over a pointed-at card's picture (`_QuickActions`):
 * a white icon on a dark disc, named by its tooltip. */
function QuickButton(props: {
  icon: IconName;
  fill?: boolean;
  label: string;
  onPress: () => void;
}) {
  return (
    <RippleButton
      accessibilityLabel={props.label}
      tip={props.label}
      focusable={false}
      onPress={props.onPress}
      class="rounded-full hover:opacity-80 active:opacity-60"
      style={{
        width: 26,
        height: 26,
        alignItems: 'center',
        justifyContent: 'center',
        backgroundColor: tint('video', 0.72),
      }}
    >
      <Icon name={props.icon} fill={props.fill} size={18} tone="on-video" />
    </RippleButton>
  );
}

/** Why the home feed shows a video (`ReasonTag`): a word for its kind,
 * or [wide] the whole reason. */
export function ReasonTag(props: {label: string; wide?: boolean}) {
  return (
    <Text
      class="bg-reason/15 text-reason rounded-sm"
      style={{
        maxWidth: props.wide ? '100%' : 120,
        paddingHorizontal: 5,
        paddingVertical: 1,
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
    <View
      style={{
        height: line(),
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.xs,
      }}
    >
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
