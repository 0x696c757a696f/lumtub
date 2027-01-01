import {translatedTitle} from '../app/titles';
import {forYouVideos} from '../app/for-you';
import {
  cleanup,
  Clipboard,
  computed,
  effect,
  type JSX,
  List,
  type ScrollRef,
  type ListRef,
  openUrl,
  Scroll,
  signal,
  Text,
  untracked,
  View,
  windowSize,
} from 'nsh';
import {
  type ChannelSummary,
  Church,
  type Playable,
  type VideoSummary,
  type WatchDetails,
} from 'lumtub-native';
import {decodingLine} from '../app/decoding';
import {tr} from '../app/l10n';
import {
  expandDescription,
  PLAY_ORDERS,
  playOrder,
  usePlayOrder,
  showComments,
  reversedPlaylists,
  useReversed,
} from '../app/preferences';
import {
  Button,
  ErrorBanner,
  ChipMenu,
  Chips,
  Icon,
  type IconName,
  LinkedText,
  LineMenuItem,
  TickMenuItem,
  motionReduced,
  MenuSeparator,
  DENSE_CHIP,
  createPager,
  fingerMargin,
  fingers,
  FittingTabs,
  OnOff,
  Pressable,
  space,
  StackedAction,
  type TabItem,
  type,
  VideoRow,
  ProgressBar,
  Delayed,
  Skeleton,
  SkeletonBox,
  Avatar,
  smoothWheel,
  displayWeight,
} from '../ui';
import {account} from '../app/account';
import {playing, playingAt, timestampLink} from '../app/nav';
import {scrollKeys, watchLists} from '../app/page-scroll';
import {watched} from '../app/progress';
import {playingList, playQueue, removeFromUpNext, upNext} from '../app/queue';
import {PlayQueuePanel} from './play-queue';
import {playOrderNames} from './player-panel';
import {favorite, openAddToPlaylist} from './playlists';
import {contains, FAVORITES, saveLater, WATCH_LATER} from '../app/playlists';
import {PHONE_BELOW, touchFirst, watchesLikePhone} from '../app/form';
import {say} from '../app/say';
import {watchFoot} from '../app/stage';
import {startOf} from '../app/schedule';
import {TALL_LIST} from './chat';
import {sideScrolled} from '../app/wheel-back';
import {
  openSaveToYouTube,
  RatingButton,
  SaveToYouTube,
} from './youtube-actions';
import {askDownload} from './download-dialog';
import {recordLive} from './downloads';
import {ChannelMenu, FollowButton, openChannel} from './channel';
import {Comments} from './comments';
import {type SubtitleListSource, SubtitleLines} from './subtitle-list';
import {titleFor} from '../app/dearrow';
import {shortcutHelpOpen} from './shortcut-help';
import {reopenSummary, SummaryDialog} from './summary-dialog';
import {Translatable} from './translatable';

/** About how tall a video of Up next is before it is measured, in points: a list
 * takes an unmeasured row for 50 and builds too many of them. */
const ROW_ESTIMATE = 94;

/** The narrowest page that keeps the side panel beside the video. */
export const WIDE = 1080;
/** In theater mode a window this wide keeps the chat, what plays next and
 * the comments in a column beside the video (`_theaterChatWidth`). */
export const THEATER_BESIDE = 900;
export const THEATER_PANEL = 360;
/** That column is open; folded, the player's own button opens it. */
export const theaterPanelOpen = signal(true);
/** Lines of the description shown before "Expand". */
const FOLDED_LINES = 3;

/** [seconds] since 1970 as the Flutter app writes a day (lib/ui/common.dart
 * `formatDate`); the core gives midnight UTC of the day shown. */
function day(seconds: number): string {
  const date = new Date(seconds * 1000);
  return tr(
    '{1}/{2}/{0}',
    date.getUTCFullYear(),
    date.getUTCMonth() + 1,
    date.getUTCDate(),
  );
}

/** The day [details]' video came out, in YouTube's own words where only
 * those say it; empty where unsaid. */
function cameOut(details: WatchDetails | undefined): string {
  if (details?.published != null) return day(details.published);
  return details?.date ?? '';
}

/** The channel's avatar and name, which open its page, with
 * Follow; the name alone while the details have not arrived. With [wide],
 * "View channel" follows the name and Follow sits at the right edge. */
function ChannelRow(props: {
  channel: string;
  known?: ChannelSummary;
  wide?: boolean;
}) {
  return (
    <If
      when={props.known}
      else={
        <Text
          class="text-foreground"
          style={{
            fontSize: type.title,
            fontWeight: '600',
            flexShrink: 1,
            numberOfLines: 1,
          }}
        >
          {props.channel || tr('YouTube')}
        </Text>
      }
    >
      {channel => (
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: props.wide ? space.md : space.xs,
            flexShrink: 1,
            flexGrow: 1,
          }}
        >
          <Pressable
            look="plain"
            accessibilityLabel={channel().name}
            onPress={() => openChannel(channel())}
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: fingers() ? 10 : space.sm,
              flexShrink: 1,
            }}
          >
            <Avatar
              channel={{
                name: channel().name || props.channel || '',
                avatar: channel().avatar,
              }}
              size={36}
            />
            <Text
              class="text-foreground hover:underline"
              style={{
                fontSize: type.body,
                fontWeight: '600',
                flexShrink: 1,
                numberOfLines: 1,
              }}
            >
              {channel().name || props.channel || tr('YouTube')}
            </Text>
          </Pressable>
          <If when={props.wide}>
            <Button
              label={tr('View channel')}
              variant="ghost"
              size="sm"
              onPress={() => openChannel(channel())}
            />
          </If>
          <View style={{flex: 1}} />
          {/* The follow buttons and the menu touch on a wide page. */}
          <View
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: props.wide ? 0 : space.xs,
            }}
          >
            <FollowButton
              channel={channel()}
              groups
              compact={!props.wide && windowSize().width < PHONE_BELOW}
            />
            <ChannelMenu channel={channel()} />
          </View>
        </View>
      )}
    </If>
  );
}

/** The video's channels, a row each: its own (the one its details name,
 * else the one it came with, `playingChannel`), then those that made it
 * together with it. */
function ChannelRows(props: {of: DetailsProps; wide?: boolean}) {
  const own = (): ChannelSummary | undefined => {
    const video = props.of.video;
    return (
      props.of.details?.channel ??
      (video?.channelId
        ? {
            id: video.channelId,
            name: video.channel,
            avatar: '',
            subscribers: '',
          }
        : undefined)
    );
  };
  const row = {
    flexDirection: 'row',
    alignItems: 'center',
    minHeight: props.wide ? undefined : 48,
  } as const;
  return (
    <>
      <View style={row}>
        <ChannelRow
          channel={props.of.channel}
          known={own()}
          wide={props.wide}
        />
      </View>
      <Each
        of={props.of.details?.collaborators ?? []}
        key={(other: ChannelSummary) => other.id}
      >
        {other => (
          <View style={row}>
            <ChannelRow
              channel={other().name}
              known={other()}
              wide={props.wide}
            />
          </View>
        )}
      </Each>
    </>
  );
}

/** What the details are drawn from. */
interface DetailsProps {
  title: string;
  channel: string;
  details?: WatchDetails;
  likes?: number | null;
  /** Return YouTube Dislike's estimate, with Settings' switch on. */
  dislikes?: number;
  /** The details are still being read. */
  loading?: boolean;
  video?: VideoSummary;
  /** What plays, which AI summary reads the subtitles of. */
  playable?: Playable;
  /** Plays from [seconds], as a time in AI summary is pressed. */
  onSeek: (seconds: number) => void;
}

/** Lines standing in for the description while the details are read
 * (`_Details`). */
function DescriptionSkeleton() {
  return (
    <Delayed>
      <Skeleton>
        <View style={{gap: space.xs}}>
          <SkeletonBox width={220} height={14} />
          <View style={{height: space.xs}} />
          <SkeletonBox />
          <SkeletonBox />
          <SkeletonBox width={260} />
        </View>
      </Skeleton>
    </Delayed>
  );
}

/** The play orders as a menu's items, the chosen one ticked. */
function PlayOrderItems() {
  return (
    <Each of={PLAY_ORDERS}>
      {order => (
        <TickMenuItem
          label={playOrderNames()[order()]}
          on={order() === playOrder()}
          onSelect={() => usePlayOrder(order())}
        />
      )}
    </Each>
  );
}

/** The row under a wide page's picture, in the Flutter app's order
 * (`_Toolbar`): the play order, the ratings, then what keeps, fetches and
 * shares the video. */
function Toolbar(props: {video: VideoSummary; details: DetailsProps}) {
  const summaryOpen = signal(false);
  reopenSummary(
    () => props.video.id,
    () => summaryOpen.set(true),
  );
  const link = () => watchUrl(props.video.id);
  const action = (
    label: string,
    icon: IconName,
    onPress: () => void,
    on?: () => boolean,
    onLabel = label,
  ) => (
    <Button
      label={on?.() ? onLabel : label}
      icon={icon}
      iconOnly
      variant="ghost"
      iconSize={24}
      fill={on?.()}
      fills={on !== undefined}
      active={on?.()}
      onPress={onPress}
    />
  );
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        alignItems: 'center',
        gap: space.sm,
      }}
    >
      <ChipMenu label={playOrderNames()[playOrder()]} icon="repeat">
        <PlayOrderItems />
      </ChipMenu>
      <View style={{flexDirection: 'row', gap: space.xs}}>
        <RatingButton
          video={props.video}
          rating="like"
          count={props.details.likes}
        />
        <RatingButton
          video={props.video}
          rating="dislike"
          count={props.details.dislikes}
          note={
            props.details.dislikes !== undefined
              ? tr("The dislike count is Return YouTube Dislike's estimate")
              : undefined
          }
        />
      </View>
      {action(
        tr('Favorites'),
        'heart',
        () => favorite(props.video),
        () => contains(FAVORITES, props.video.id),
        tr('Remove from favorites'),
      )}
      {action(
        tr('Watch later'),
        'clock',
        () => saveLater(props.video),
        () => contains(WATCH_LATER, props.video.id),
        tr('Remove from Watch later'),
      )}
      {action(tr('Add to playlist'), 'listPlus', () =>
        openAddToPlaylist(props.video),
      )}
      <If when={account().active}>
        <SaveToYouTube video={props.video} />
      </If>
      <If
        when={props.video.live}
        else={action(tr('Downloads'), 'downloadSimple', () =>
          askDownload(props.video),
        )}
      >
        {action(tr('Record the live stream'), 'radioButton', () =>
          recordLive(props.video),
        )}
      </If>
      <If when={!props.video.live}>
        {action(tr('AI summary'), 'sparkle', () => summaryOpen.set(true))}
      </If>
      {action(tr('Copy link'), 'link', () => copy(link()))}
      <If when={!props.video.live && playingAt() >= 1}>
        {action(tr('Copy link at current time'), 'timer', () =>
          copy(timestampLink(props.video.id, playingAt(), false) ?? link()),
        )}
      </If>
      {/* The Flutter app's row keeps the spacing of the link it has yet to
          show. */}
      <If when={!props.video.live && playingAt() < 1}>
        <View style={{width: 0}} />
      </If>
      {action(
        tr('Open in browser'),
        'arrowSquareOut',
        () => void openUrl(link()),
      )}
      <If when={!touchFirst}>
        {action(tr('Keyboard shortcuts'), 'keyboard', () =>
          shortcutHelpOpen.set(true),
        )}
      </If>
      <If when={summaryOpen()}>
        <SummaryDialog
          video={props.video}
          playable={props.details.playable}
          details={props.details.details}
          onSeek={props.details.onSeek}
          onClose={() => summaryOpen.set(false)}
        />
      </If>
    </View>
  );
}

/** The start time, who watches or how many views, and the day; the list's
 * count stands in until the details say. */
function factsOf(props: DetailsProps): string {
  const views = props.details?.views || props.video?.count;
  return [
    props.video?.starts != null
      ? tr('Starts {0}', startOf(props.video.starts))
      : '',
    props.video?.live && props.video.count
      ? tr('{0} watching', props.video.count)
      : views && views !== '0'
        ? tr('{0} views', views)
        : '',
    cameOut(props.details),
  ]
    .filter(part => part)
    .join(' · ');
}

/** Under the picture: the actions, the title, the channel, views and day,
 * and the description folded to a few lines (lib/ui/pages/watch_page.dart
 * `_Details`). */
function DesktopDetails(props: DetailsProps) {
  const open = signal(expandDescription());
  // DeArrow's title, when Settings turned it on, as the cards show it.
  const title = () =>
    titleFor({
      id: props.video?.id ?? '',
      title: props.details?.title || props.title,
    });
  const facts = () => factsOf(props);
  const description = () => props.details?.description ?? '';
  const more = () =>
    description().length > 240 || description().split('\n').length > 3;
  return (
    <View
      style={{
        paddingHorizontal: space.xl,
        paddingTop: space.md,
        paddingBottom: space.lg,
        gap: space.md,
      }}
    >
      <If when={props.video}>
        {video => <Toolbar video={video()} details={props} />}
      </If>
      <If when={decodingLine()}>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {decodingLine()}
        </Text>
      </If>
      <Translatable
        text={title()}
        rite={() => Church.playing()}
        render={(text, look) => (
          <Text
            class={`${look || 'text-foreground'} font-display select-text`}
            style={{
              fontSize: type.titleLarge,
              fontWeight: displayWeight('600'),
              lineHeight: type.titleLarge * 1.3,
              marginTop: space.xs,
            }}
          >
            {text}
          </Text>
        )}
      />
      <ChannelRows of={props} wide />
      <If when={props.loading && !props.details}>
        <DescriptionSkeleton />
      </If>
      <If when={facts() || description()}>
        <View
          class="bg-muted rounded-(--radius-lg)"
          style={{padding: space.md, gap: space.xs}}
          onPress={() => more() && open.set(!open())}
        >
          <If when={facts()}>
            <Text
              class="text-foreground"
              style={{fontSize: type.body, fontWeight: '600'}}
            >
              {facts()}
            </Text>
          </If>
          <If when={description()}>
            <Translatable
              text={description()}
              rite={() => Church.playing()}
              render={(text, look) => (
                <Text
                  class={`${look || 'text-foreground'} select-text`}
                  style={{
                    fontSize: type.body,
                    lineHeight: type.body * 1.5,
                    numberOfLines: open() ? undefined : FOLDED_LINES,
                  }}
                >
                  <LinkedText text={text} onSeek={props.onSeek} />
                </Text>
              )}
            />
            <If when={more()}>
              <View style={{flexDirection: 'row'}}>
                <Button
                  label={open() ? tr('Collapse') : tr('Expand')}
                  variant="ghost"
                  size="sm"
                  onPress={() => open.set(!open())}
                />
              </View>
            </If>
          </If>
        </View>
      </If>
    </View>
  );
}

/** An equal share of a phone's row of actions. */
function Slot(props: {children?: JSX.Element}) {
  return <View style={{flex: 1, minWidth: 0}}>{props.children}</View>;
}

/** A phone's details (`_PhoneDetails`, `_PhoneActions`): the channel, the
 * title folded to two lines with a caret that unfolds it and the
 * description, how often and when it was watched, and a row of the main
 * actions that scrolls sideways, the rest under More. */
function PhoneDetails(props: DetailsProps) {
  const open = signal(expandDescription());
  const summaryOpen = signal(false);
  reopenSummary(
    () => props.video?.id ?? '',
    () => summaryOpen.set(true),
  );
  const title = () =>
    titleFor({
      id: props.video?.id ?? '',
      title: props.details?.title || props.title,
    });
  const meta = () => factsOf(props);
  const description = () => props.details?.description ?? '';
  return (
    <View
      style={{
        paddingHorizontal: space.xl,
        paddingTop: space.xs + 2,
        gap: space.sm,
      }}
    >
      <ChannelRows of={props} />
      <Pressable
        look="row"
        accessibilityLabel={open() ? tr('Collapse') : tr('Expand')}
        onPress={() => open.set(!open())}
        style={{
          flexDirection: 'row',
          alignItems: 'flex-start',
          gap: space.sm,
          marginTop: 1,
        }}
      >
        <View style={{flex: 1, gap: space.xs}}>
          <Translatable
            text={title()}
            rite={() => Church.playing()}
            render={(text, look) => (
              <Text
                class={`${look || 'text-foreground'} font-display select-text`}
                style={{
                  fontSize: type.title,
                  fontWeight: displayWeight('600'),
                  lineHeight: type.title * 1.35,
                  numberOfLines: open() ? undefined : 2,
                }}
              >
                {text}
              </Text>
            )}
          />
          <If when={meta()}>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption, lineHeight: 17}}
            >
              {meta()}
            </Text>
          </If>
        </View>
        <View style={{marginTop: 2}}>
          <Icon name={open() ? 'caretUp' : 'caretDown'} size={18} />
        </View>
      </Pressable>
      <If when={props.loading && !props.details}>
        <DescriptionSkeleton />
      </If>
      <If when={open() && description()}>
        <Translatable
          text={description()}
          rite={() => Church.playing()}
          render={(text, look) => (
            <Text
              class={`${look || 'text-foreground'} select-text`}
              style={{fontSize: type.body}}
            >
              <LinkedText text={text} onSeek={props.onSeek} />
            </Text>
          )}
        />
      </If>
      <If when={props.video}>
        {video => (
          <View style={{flexDirection: 'row', paddingTop: space.xs}}>
            <Slot>
              <RatingButton
                video={video()}
                rating="like"
                count={props.likes}
                stacked
              />
            </Slot>
            <Slot>
              <RatingButton
                video={video()}
                rating="dislike"
                count={props.dislikes}
                stacked
              />
            </Slot>
            <Slot>
              <StackedAction
                icon="heart"
                fill
                label={tr('Favorites')}
                selected={contains(FAVORITES, video().id)}
                onPress={() => favorite(video())}
              />
            </Slot>
            <Slot>
              <StackedAction
                icon="clock"
                fill
                label={tr('Watch later')}
                selected={contains(WATCH_LATER, video().id)}
                onPress={() => saveLater(video())}
              />
            </Slot>
            <Slot>
              <StackedAction
                icon={video().live ? 'radioButton' : 'downloadSimple'}
                label={tr('Downloads')}
                onPress={() =>
                  video().live ? recordLive(video()) : askDownload(video())
                }
              />
            </Slot>
            <Slot>
              <StackedAction icon="dotsThreeVertical" label={tr('More')}>
                <LineMenuItem
                  icon="listPlus"
                  label={tr('Add to playlist')}
                  onSelect={() => openAddToPlaylist(video())}
                />
                <If when={account().active}>
                  <LineMenuItem
                    icon="filmReel"
                    label={tr('Save to YouTube playlist')}
                    onSelect={() => openSaveToYouTube(video())}
                  />
                </If>
                <If when={!video().live}>
                  <LineMenuItem
                    icon="sparkle"
                    label={tr('AI summary')}
                    onSelect={() => summaryOpen.set(true)}
                  />
                </If>
                <LineMenuItem
                  icon="link"
                  label={tr('Copy link')}
                  onSelect={() => copy(watchUrl(video().id))}
                />
                <If when={!video().live && playingAt() >= 1}>
                  <LineMenuItem
                    icon="timer"
                    label={tr('Copy link at current time')}
                    onSelect={() =>
                      copy(
                        timestampLink(video().id, playingAt(), false) ??
                          watchUrl(video().id),
                      )
                    }
                  />
                </If>
                <LineMenuItem
                  icon="arrowSquareOut"
                  label={tr('Open in browser')}
                  onSelect={() => void openUrl(watchUrl(video().id))}
                />
                <MenuSeparator />
                <PlayOrderItems />
              </StackedAction>
            </Slot>
          </View>
        )}
      </If>
      <If when={summaryOpen() ? props.video : undefined}>
        {video => (
          <SummaryDialog
            video={video()}
            playable={props.playable}
            details={props.details}
            onSeek={props.onSeek}
            onClose={() => summaryOpen.set(false)}
          />
        )}
      </If>
    </View>
  );
}

/** The tab the player asks the details to show; the details take it. */
export const sideTab = signal<
  'next' | 'comments' | 'chat' | 'subtitles' | null
>(null);
/** The Subtitles tab shows; put false, the tab before it does again. */
export const subtitlesTabShown = signal(false);

/** What the Subtitles tab lists: the player publishes it while it plays,
 * so the tab shows only for a video with subtitles to read. */
export interface SubtitlesTabSource {
  of: () => SubtitleListSource;
  position: () => number;
  onSeek: (seconds: number) => void;
  offer: () =>
    | {playable: Playable; onDone: (index: number) => void}
    | undefined;
}
export const subtitlesTab = signal<SubtitlesTabSource | null>(null);

/** Copies [text], saying so. */
export function copy(text: string): void {
  void Clipboard.writeText(text).then(() => say(tr('Link copied')));
}

/** [id]'s page on YouTube. */
export function watchUrl(id: string): string {
  return `https://www.youtube.com/watch?v=${id}`;
}

/** Under the picture: a phone's details on a phone-shaped page, else the
 * desktop's. */
export function VideoDetails(props: DetailsProps) {
  return (
    <If when={watchesLikePhone()} else={<DesktopDetails {...props} />}>
      <PhoneDetails {...props} />
    </If>
  );
}

/** How the related videos are narrowed (`_Related`). */
type Related =
  | 'all'
  | 'live'
  | 'channel'
  | 'others'
  | 'forYou'
  | 'recent'
  | 'watched';
/** How new a related video is to be Recently uploaded. */
const RECENT_MS = 30 * 24 * 60 * 60 * 1000;

/** One line of the Up next list. */
type UpNextEntry =
  | {
      key: string;
      kind: 'queue' | 'heading' | 'related-heading' | 'related-choices';
    }
  | {
      key: string;
      kind: 'next' | 'list' | 'related';
      video: VideoSummary;
      at: number;
    };

/** What plays next (lib/ui/pages/watch_page.dart `_UpNext`): the play queue,
 * the list the video came from or the playlist playing, and the videos
 * YouTube suggests, as rows. [header] goes above them in the same
 * scrolling list (the details, in a narrow window). */
export function UpNext(props: {
  id: string;
  related: VideoSummary[];
  loading: boolean;
  error?: unknown;
  onOpen: (video: VideoSummary, from?: VideoSummary[]) => void;
  onRetry: () => void;
  header?: JSX.Element;
  beside?: boolean;
  listRef?: (list: ListRef) => void;
}) {
  /** The suggestions the queue does not already list. */
  const related = computed(() => {
    const listed = new Set(
      [...playQueue(), ...upNext()].map(video => video.id),
    );
    return props.related.filter(video => !listed.has(video.id));
  });
  /** The ways the related videos can be narrowed, each with what it
   * shows; only those that show something, after All
   * (`_workOutRelatedChoices`). */
  const choices = computed(
    (): {
      id: Related;
      label: string;
      videos: VideoSummary[];
    }[] => {
      const now = playing();
      const video = now && 'video' in now ? now.video : undefined;
      const all = related();
      const own = (v: VideoSummary) =>
        video?.channelId && v.channelId
          ? v.channelId === video.channelId
          : Boolean(video?.channel) && v.channel === video?.channel;
      const live = {
        id: 'live' as const,
        label: tr('Live'),
        videos: all.filter(v => v.live),
      };
      const choices = [
        {id: 'all' as const, label: tr('All'), videos: all},
        ...(video?.live ? [live] : []),
        {
          id: 'channel' as const,
          label: tr('From {0}', video?.channel ?? ''),
          videos: all.filter(own),
        },
        {
          id: 'others' as const,
          label: tr('Related content'),
          videos: all.filter(v => !own(v)),
        },
        {
          id: 'forYou' as const,
          label: tr('For you'),
          videos: forYouVideos().filter(v => v.id !== video?.id),
        },
        {
          id: 'recent' as const,
          label: tr('Recently uploaded'),
          videos: all.filter(
            v => (v.published ?? 0) * 1000 > Date.now() - RECENT_MS,
          ),
        },
        {
          id: 'watched' as const,
          label: tr('Watched'),
          videos: all.filter(v => watched(v.id) !== undefined),
        },
        ...(video?.live ? [] : [live]),
      ];
      return choices.filter(
        c =>
          c.id === 'all' ||
          (c.videos.length > 0 &&
            (c.videos.length < all.length || c.id === 'forYou') &&
            (c.id !== 'channel' || Boolean(video?.channel))),
      );
    },
  );
  const picked = signal<Related>('all');
  // Another video starts from All.
  effect(() => {
    void props.id;
    untracked(() => picked.set('all'));
  });
  /** The related videos the chosen way shows. */
  const narrowed = computed(() => {
    const list = choices();
    return (list.find(c => c.id === picked()) ?? list[0]).videos;
  });
  /** Where the playing video stands in the playlist, or -1. */
  const place = computed(() => {
    const list = playingList();
    return list ? list.items.findIndex(v => v.id === props.id) : -1;
  });
  const entries = (): UpNextEntry[] => {
    const list = playingList();
    const out: UpNextEntry[] = [];
    if (playQueue().length > 0) out.push({key: 'queue', kind: 'queue'});
    out.push({key: 'heading', kind: 'heading'});
    const rows = list ? list.items : upNext();
    rows.forEach((video, at) =>
      out.push({
        key: `${list ? 'l' : 'n'}${at}:${video.id}`,
        kind: list ? 'list' : 'next',
        video,
        at,
      }),
    );
    const shown = narrowed();
    if (related().length > 0) {
      out.push({key: 'related-heading', kind: 'related-heading'});
      if (choices().length > 1)
        out.push({key: 'related-choices', kind: 'related-choices'});
    }
    shown.forEach((video, at) =>
      out.push({key: `r${at}:${video.id}`, kind: 'related', video, at}),
    );
    return out;
  };
  // The switch is drawn at three quarters in a place 60 wide (Flutter's
  // `Transform.scale` of its Switch).
  const autoplay = () => (
    <View style={{flexDirection: 'row', alignItems: 'center'}}>
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {tr('Autoplay next')}
      </Text>
      <View style={{width: 60, alignItems: 'center'}}>
        <View class="scale-75">
          <OnOff
            label={tr('Autoplay next')}
            checked={playOrder() === 'autoPlayRelated'}
            onChange={on => usePlayOrder(on ? 'autoPlayRelated' : 'pause')}
          />
        </View>
      </View>
    </View>
  );
  const heading = () => (
    <View style={{paddingLeft: space.xs, paddingBottom: space.sm}}>
      <If
        when={playingList()}
        else={
          <>
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.sm,
                minHeight: 48,
              }}
            >
              <Text
                role="header"
                class="text-foreground"
                style={{fontSize: type.title, fontWeight: '600'}}
              >
                {tr('Up next')}
              </Text>
              <If when={upNext().length > 0}>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {`${upNext().length}`}
                </Text>
              </If>
              <View style={{flex: 1}} />
              {autoplay()}
            </View>
            <If when={upNext().length === 0}>
              <Text
                class="text-muted-foreground"
                style={{
                  fontSize: type.body,
                  lineHeight: 21,
                  marginTop: touchFirst ? space.sm + 1 : space.xs,
                }}
              >
                {related().length === 0
                  ? tr(
                      "You've reached the end of the queue. When playing videos from search results, playlists or watch history, the following videos appear here.",
                    )
                  : playOrder() !== 'pause' && playOrder() !== 'singleCycle'
                    ? tr(
                        "You've reached the end of the queue. Autoplay will continue with the related videos below.",
                      )
                    : tr(
                        "You've reached the end of the queue. Turn on Autoplay to play the related videos below next.",
                      )}
              </Text>
            </If>
          </>
        }
      >
        {list => {
          const translation = translatedTitle(() => list().title);
          return (
            <>
              <Text
                role="header"
                class="text-foreground"
                style={{
                  fontSize: type.title,
                  fontWeight: '600',
                  numberOfLines: 2,
                }}
              >
                {translation() || list().title}
              </Text>
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.sm,
                }}
              >
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {place() < 0
                    ? tr('Playlist · {0} videos', list().items.length)
                    : tr(
                        'Playlist · {0}/{1}',
                        place() + 1,
                        list().items.length,
                      )}
                </Text>
                <View style={{flex: 1}} />
                <Button
                  label={
                    reversedPlaylists().includes(list().id)
                      ? tr('Reversed')
                      : tr('In order')
                  }
                  icon="arrowsDownUp"
                  variant="ghost"
                  size="sm"
                  onPress={() =>
                    useReversed(
                      list().id,
                      !reversedPlaylists().includes(list().id),
                    )
                  }
                />
                {autoplay()}
              </View>
            </>
          );
        }}
      </If>
    </View>
  );
  const footer = () => (
    <View style={{padding: space.md}}>
      <If when={props.loading}>
        <ProgressBar value={0} indeterminate label={tr('Loading…')} />
      </If>
      <If when={!props.loading && props.error}>
        <ErrorBanner
          text={tr("Couldn't load related videos")}
          onRetry={props.onRetry}
        />
      </If>
    </View>
  );
  // A cell is given other entries: the view is chosen by [kind] alone, and
  // the video is read in its bindings.
  const row = (
    kind: UpNextEntry['kind'],
    line: () => UpNextEntry,
  ): JSX.Element => {
    const entry = () => line() as Extract<UpNextEntry, {video: VideoSummary}>;
    switch (kind) {
      case 'queue':
        return <PlayQueuePanel />;
      case 'heading':
        return heading();
      case 'related-heading':
        return (
          <View
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.sm,
              paddingHorizontal: space.xs,
              paddingTop: space.lg + 2,
              paddingBottom: space.sm + 1,
            }}
          >
            <Text
              role="header"
              class="text-foreground"
              style={{fontSize: type.title, fontWeight: '600'}}
            >
              {tr('Related videos')}
            </Text>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption, numberOfLines: 1}}
            >
              {tr('Search by title')}
            </Text>
          </View>
        );
      case 'related-choices':
        return (
          // A finger's room round the chips overlaps the lines beside them,
          // so they stand where they are drawn.
          <View
            style={{
              paddingHorizontal: space.xs,
              paddingBottom: space.sm,
              marginVertical: -fingerMargin(DENSE_CHIP),
            }}
          >
            <Scroll horizontal scrollbar={false} onScroll={sideScrolled}>
              <View style={{flexDirection: 'row'}}>
                <Chips
                  compact
                  items={choices()}
                  label={c => c.label}
                  selected={c => c.id === picked()}
                  onPick={c => picked.set(c.id)}
                />
              </View>
            </Scroll>
          </View>
        );
      case 'next':
        return (
          <View style={{flexDirection: 'row', alignItems: 'center'}}>
            <View style={{flex: 1}}>
              <VideoRow
                small
                video={entry().video}
                onOpen={v => props.onOpen(v)}
              />
            </View>
            <Button
              label={tr('Remove from Up next')}
              icon="x"
              iconOnly
              variant="ghost"
              size="sm"
              onPress={() => removeFromUpNext(entry().video.id)}
            />
          </View>
        );
      case 'list':
        return (
          <View
            class={
              entry().at === place() ? 'bg-selected rounded-(--radius-lg)' : ''
            }
          >
            <VideoRow
              small
              video={entry().video}
              onOpen={v => props.onOpen(v)}
            />
          </View>
        );
      default:
        return (
          <VideoRow
            small
            video={entry().video}
            onOpen={v => props.onOpen(v, narrowed())}
          />
        );
    }
  };
  // The scroll keys move it where it is the page's own column.
  const keys = props.beside ? undefined : scrollKeys(watchLists);
  return (
    <List
      smoothWheel={smoothWheel()}
      ref={node => (keys?.ref(node), props.listRef?.(node))}
      onScroll={keys?.onScroll}
      each={entries()}
      keyExtractor={entry => entry.key}
      estimatedItemSize={ROW_ESTIMATE}
      header={props.header}
      footer={footer()}
      style={{flex: 1}}
      contentStyle={{paddingBottom: space.xl + watchFoot()}}
    >
      {entry => {
        const kind = computed(() => entry().kind);
        return (
          <View style={{paddingHorizontal: props.beside ? 0 : space.xl}}>
            {row(kind(), entry)}
          </View>
        );
      }}
    </List>
  );
}

/** The tab the panel was last on. */
let lastTab: string | undefined;

/** The tabs beside or under the video (lib/ui/pages/watch_page.dart
 * `_SidePanel`): what plays next, the comments when the video is one of
 * YouTube's, the chat and the subtitle list. On a phone-shaped page
 * ([intro] given) the first tab is the Overview, [intro] over what plays
 * next, and the tabs sit right under the picture; else [header] goes above
 * the tabs in the same scrolling list. */
export function WatchPanel(props: {
  id: string;
  related: VideoSummary[];
  loading: boolean;
  error?: unknown;
  onOpen: (video: VideoSummary, from?: VideoSummary[]) => void;
  onRetry: () => void;
  header?: JSX.Element;
  /** A phone's details and actions, the Overview tab's top. */
  intro?: JSX.Element;
  /** The chat panel, given the tab bar to put over it; none without a
   * chat. */
  chat?: (header: JSX.Element) => JSX.Element;
  /** The chat comes first: a live stream's. */
  chatFirst?: boolean;
  /** The panel stands in a column beside the video. */
  beside?: boolean;
  /** Plays the video from a time a comment names. */
  onSeek: (seconds: number) => void;
  /** The video's channel, for the comments it liked. */
  creator?: {name: string; avatar?: string};
  /** At the end of the tab row. */
  trailing?: JSX.Element;
}) {
  type Id = 'intro' | 'next' | 'comments' | 'chat' | 'subtitles';
  // The tab stays chosen while the player's states, and the next video, make
  // the panel anew (`sidePanelTab`).
  // None chosen yet: the first tab, a theatre's live chat.
  const tab = signal<Id | undefined>(lastTab as Id | undefined);
  effect(() => {
    const chosen = tab();
    if (chosen) lastTab = chosen;
  });
  // The player's Comments and subtitle list buttons ask for a tab
  // (`sidePanelTab`).
  effect(() => {
    const asked = sideTab();
    if (!asked) return;
    tab.set(asked === 'next' && props.intro ? 'intro' : asked);
    untracked(() => sideTab.set(null));
  });
  // Focus mode leaves out what plays next, the comments, or both.
  const tabs = (): TabItem[] => {
    const chat: TabItem[] = props.chat ? [{id: 'chat', label: tr('Chat')}] : [];
    return [
      ...(props.intro ? [{id: 'intro', label: tr('Overview')}] : []),
      ...(props.chatFirst ? chat : []),
      // The queue and the playlist stay with related videos hidden.
      ...(!props.intro
        ? [
            {
              id: 'next',
              label: playingList() ? tr('Playlist') : tr('Up next'),
            },
          ]
        : []),
      ...(props.id && showComments()
        ? [{id: 'comments', label: tr('Comments')}]
        : []),
      ...(props.chatFirst ? [] : chat),
      ...(subtitlesTab() ? [{id: 'subtitles', label: tr('Subtitles')}] : []),
    ];
  };
  const shown = (): Id | undefined =>
    (tabs().find(t => t.id === tab())?.id ?? tabs()[0]?.id) as Id | undefined;
  // The player's button shows that the subtitle list is open and closes it.
  let before: Id | undefined;
  effect(() => {
    const now = shown();
    if (now !== 'subtitles') before = now;
    subtitlesTabShown.set(now === 'subtitles');
  });
  effect(() => {
    if (subtitlesTabShown() || untracked(shown) !== 'subtitles') return;
    untracked(() => tab.set(before ?? (tabs()[0]?.id as Id)));
  });
  cleanup(() => subtitlesTabShown.set(false));
  // A finger swipes between the tabs where the bar stays put over them
  // (`TabBarView`); elsewhere the bar scrolls with the list under it.
  const fixed = () => !!props.intro || (fingers() && !props.header);
  const pager = createPager({
    ids: () => tabs().map(t => t.id),
    value: shown,
    onChange: id => tab.set(id as Id),
    swipes: fingers,
  });
  /** Each tab's list, taken back to the top by a press of the tab shown
   * (`_tapped`). */
  const lists: Partial<Record<Id, ListRef | ScrollRef>> = {};
  const choose = (id: Id) => {
    if (id !== shown()) return tab.set(id);
    lists[id]?.scrollTo({y: 0, animated: !motionReduced()});
  };
  const bar = (
    <View style={{paddingBottom: space.sm}}>
      <If when={!props.intro}>{props.header}</If>
      <View style={{flexDirection: 'row', alignItems: 'center'}}>
        <View style={{flex: 1, minWidth: 0}}>
          <FittingTabs
            label={tr('Video')}
            tabs={tabs()}
            value={shown()}
            height={props.intro ? 48 : 40}
            position={fixed() ? pager.position : undefined}
            onChange={id => choose(id as Id)}
          />
        </View>
        {props.trailing}
      </View>
    </View>
  );
  /** What plays next, with [top] above it in the same list. */
  const next = (top?: JSX.Element) => (
    <UpNext
      listRef={list => (lists[props.intro ? 'intro' : 'next'] = list)}
      id={props.id}
      related={props.related}
      loading={props.loading}
      error={props.error}
      onOpen={props.onOpen}
      onRetry={props.onRetry}
      header={top}
      beside={props.beside}
    />
  );
  /** A phone's Overview: the details and actions, a divider, then what
   * plays next. */
  const overview = () => {
    const top = (
      <View>
        {props.intro}
        <View
          accessible={false}
          class="bg-border"
          style={{
            height: 1,
            marginVertical: space.md,
            marginHorizontal: space.xl,
          }}
        />
      </View>
    );
    return next(top);
  };
  const subtitles = () => (
    <If when={subtitlesTab()}>
      {source => (
        <SubtitleLines
          of={source().of()}
          position={source().position()}
          onSeek={source().onSeek}
          onClose={() => undefined}
          offer={source().offer()}
          foot={watchFoot()}
        />
      )}
    </If>
  );
  return (
    <If
      when={shown() !== undefined}
      else={
        <Scroll smoothWheel={smoothWheel()} style={{flex: 1}}>
          {props.header}
        </Scroll>
      }
    >
      <If
        when={fixed()}
        else={
          <View style={{flex: 1}}>
            <If when={shown() === 'next'}>{next(bar)}</If>
            <If when={shown() === 'comments'}>
              <Comments
                id={props.id}
                header={bar}
                creator={props.creator}
                onSeek={props.onSeek}
                listRef={list => (lists.comments = list)}
                foot={watchFoot()}
              />
            </If>
            <If when={shown() === 'chat' ? props.chat : undefined}>
              {chat => chat()(bar)}
            </If>
            <If when={shown() === 'subtitles'}>
              {/* Its search stays over the lines, and the tabs over it;
               * under the video's details the page scrolls. */}
              <If
                when={props.header}
                else={
                  <>
                    {bar}
                    {subtitles()}
                  </>
                }
              >
                <Scroll
                  smoothWheel={smoothWheel()}
                  ref={(at: ScrollRef) => (lists.subtitles = at)}
                  style={{flex: 1}}
                >
                  {bar}
                  <View style={{height: TALL_LIST}}>{subtitles()}</View>
                </Scroll>
              </If>
            </If>
          </View>
        }
      >
        <View style={{flex: 1}}>
          {bar}
          {pager.view(id =>
            id === 'intro' ? (
              overview()
            ) : id === 'next' ? (
              next()
            ) : id === 'comments' ? (
              <Comments
                id={props.id}
                creator={props.creator}
                onSeek={props.onSeek}
                listRef={list => (lists.comments = list)}
                foot={watchFoot()}
              />
            ) : id === 'chat' ? (
              <If when={props.chat}>{chat => chat()(<View />)}</If>
            ) : (
              subtitles()
            ),
          )}
        </View>
      </If>
    </If>
  );
}
