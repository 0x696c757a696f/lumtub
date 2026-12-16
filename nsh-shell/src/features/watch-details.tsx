import {Image, type JSX, List, resource, Scroll, signal, Text, View} from 'nsh';
import {
  Church,
  Extras,
  type Playable,
  type VideoSummary,
  type WatchDetails,
} from 'lumtub-native';
import {language, tr, trMessage} from '../app/l10n';
import {
  expandDescription,
  showComments,
  showDislikes,
  showRelated,
} from '../app/preferences';
import {Button as BaseButton, Menu} from 'nsh/base';
import {Button, Icon, MENU_POPUP, Spinner, space, type, VideoRow} from '../ui';
import {account} from '../app/account';
import {SaveItems} from './playlists';
import {
  RatingButton,
  SaveToYouTube,
  SaveToYouTubeDialogs,
} from './youtube-actions';
import {askDownload} from './download-dialog';
import {recordLive} from './downloads';
import {FollowButton, openChannel} from './channel';
import {Comments} from './comments';
import {titleFor} from '../app/dearrow';
import {SummaryDialog} from './summary-dialog';
import {Translatable} from './translatable';

/** The side panel's width beside the video in a wide window
 * (lib/ui/pages/watch_page.dart `_sidePanelWidth`). */
export const SIDE_PANEL = 400;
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

/** Under the picture: the title, the channel, views, likes and day, and the
 * description folded to a few lines (lib/ui/pages/watch_page.dart `_Details`). */
export function VideoDetails(props: {
  title: string;
  channel: string;
  details?: WatchDetails;
  video?: VideoSummary;
  /** What plays, which AI 总结 reads the subtitles of. */
  playable?: Playable;
  /** Plays from [seconds], as a time in AI 总结 is pressed. */
  onSeek: (seconds: number) => void;
}) {
  const open = signal(expandDescription());
  const summaryOpen = signal(false);
  // Return YouTube Dislike's estimate, asked only with Settings' switch on.
  const dislikes = resource(
    () =>
      showDislikes() && props.video ? `${props.video.id} ${language()}` : '',
    async key => (key ? Extras.dislikes(key.split(' ')[0], language()) : null),
  );
  // DeArrow's title, when Settings turned it on, as the cards show it.
  const title = () =>
    titleFor({
      id: props.video?.id ?? '',
      title: props.details?.title || props.title,
    });
  const facts = () =>
    [
      props.details?.views ? tr('{0} views', props.details.views) : '',
      props.details?.published != null ? day(props.details.published) : '',
    ]
      .filter(part => part)
      .join(' · ');
  const description = () => props.details?.description ?? '';
  return (
    <View style={{padding: space.lg, gap: space.sm}}>
      <Translatable
        text={title()}
        rite={() => Church.playing()}
        render={(text, look) => (
          <Text
            class={`${look || 'text-foreground'} font-display select-text`}
            style={{
              fontSize: type.heading,
              fontWeight: '700',
              numberOfLines: 2,
            }}
          >
            {text}
          </Text>
        )}
      />
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}>
        <If
          when={props.details?.channel}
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
                gap: space.md,
                flexShrink: 1,
              }}
            >
              <BaseButton
                accessibilityLabel={channel().name}
                onPress={() => openChannel(channel())}
                class="rounded-(--radius) focus-visible:ring-2 focus-visible:ring-ring"
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.sm,
                  flexShrink: 1,
                }}
              >
                <View
                  class="bg-muted rounded-full"
                  style={{width: 36, height: 36, overflow: 'hidden'}}
                >
                  <If when={channel().avatar}>
                    <Image
                      src={channel().avatar}
                      accessible={false}
                      style={{
                        width: '100%',
                        height: '100%',
                        objectFit: 'cover',
                      }}
                    />
                  </If>
                </View>
                <View style={{flexShrink: 1}}>
                  <Text
                    class="text-foreground hover:underline"
                    style={{
                      fontSize: type.title,
                      fontWeight: '600',
                      numberOfLines: 1,
                    }}
                  >
                    {channel().name || props.channel || tr('YouTube')}
                  </Text>
                  <If when={channel().subscribers}>
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.caption, numberOfLines: 1}}
                    >
                      {tr('{0} subscribers', channel().subscribers)}
                    </Text>
                  </If>
                </View>
              </BaseButton>
              <FollowButton channel={channel()} />
            </View>
          )}
        </If>
        <View style={{flex: 1}} />
        <If when={props.video}>
          {video => (
            <Menu
              accessibilityLabel={tr('Save')}
              placement="bottom"
              align="end"
              offset={6}
              popupClass={MENU_POPUP}
              trigger={
                <View
                  class="bg-muted hover:bg-accent rounded-full"
                  style={{
                    flexDirection: 'row',
                    alignItems: 'center',
                    gap: space.xs,
                    paddingHorizontal: space.md,
                    height: 32,
                  }}
                >
                  <Icon name="bookmarkSimple" size={16} />
                  <Text class="text-foreground" style={{fontSize: type.body}}>
                    {tr('Save')}
                  </Text>
                </View>
              }
            >
              <SaveItems video={video()} />
            </Menu>
          )}
        </If>
        <If when={props.video}>
          {video => (
            <BaseButton
              accessibilityLabel={
                video().live ? tr('Record the live stream') : tr('Downloads')
              }
              class="bg-muted hover:bg-accent rounded-full focus-visible:ring-2 focus-visible:ring-ring"
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.xs,
                paddingHorizontal: space.md,
                height: 32,
              }}
              onPress={() =>
                video().live ? recordLive(video()) : askDownload(video())
              }
            >
              <Icon
                name={video().live ? 'radioButton' : 'downloadSimple'}
                size={16}
              />
              <Text class="text-foreground" style={{fontSize: type.body}}>
                {video().live ? tr('Record the live stream') : tr('Download')}
              </Text>
            </BaseButton>
          )}
        </If>
        <If when={props.video && !props.video.live}>
          <BaseButton
            accessibilityLabel={tr('AI summary')}
            class="bg-muted hover:bg-accent rounded-full focus-visible:ring-2 focus-visible:ring-ring"
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.xs,
              paddingHorizontal: space.md,
              height: 32,
            }}
            onPress={() => summaryOpen.set(true)}
          >
            <Icon name="sparkle" size={16} />
            <Text class="text-foreground" style={{fontSize: type.body}}>
              {tr('AI summary')}
            </Text>
          </BaseButton>
        </If>
        <If when={props.video}>
          {video => (
            <>
              <RatingButton
                video={video()}
                rating="like"
                count={props.details?.likes}
              />
              <RatingButton
                video={video()}
                rating="dislike"
                count={dislikes()}
                note={
                  dislikes()
                    ? tr(
                        "The dislike count is Return YouTube Dislike's estimate",
                      )
                    : undefined
                }
              />
              <If when={account().active}>
                <SaveToYouTube video={video()} />
              </If>
            </>
          )}
        </If>
      </View>
      <SaveToYouTubeDialogs />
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
      <If when={facts() || description()}>
        <View
          class="bg-muted rounded-(--radius-lg)"
          style={{padding: space.md, gap: space.xs}}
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
                  style={
                    open()
                      ? {fontSize: type.body}
                      : {fontSize: type.body, numberOfLines: FOLDED_LINES}
                  }
                >
                  {text}
                </Text>
              )}
            />
            <View style={{flexDirection: 'row'}}>
              <Button
                label={open() ? tr('Collapse') : tr('Expand')}
                variant="ghost"
                size="sm"
                onPress={() => open.set(!open())}
              />
            </View>
          </If>
        </View>
      </If>
    </View>
  );
}

/** What plays next: the videos YouTube suggests, as rows. [header] goes
 * above them in the same scrolling list (the details, in a narrow window). */
export function UpNext(props: {
  related: VideoSummary[];
  loading: boolean;
  error?: unknown;
  onOpen: (video: VideoSummary) => void;
  onRetry: () => void;
  header?: JSX.Element;
}) {
  const footer = () => (
    <View style={{padding: space.lg, alignItems: 'center', gap: space.sm}}>
      <If when={props.loading}>
        <Spinner label={tr('Loading…')} />
      </If>
      <If when={!props.loading && props.error}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, textAlign: 'center'}}
        >
          {trMessage(props.error)}
        </Text>
        <Button
          label={tr('Retry')}
          icon="arrowClockwise"
          variant="secondary"
          size="sm"
          onPress={props.onRetry}
        />
      </If>
    </View>
  );
  return (
    <List
      each={props.related}
      keyExtractor={video => video.id}
      header={props.header}
      footer={footer()}
      style={{flex: 1}}
      contentClass="px-2 pb-4"
    >
      {video => <VideoRow video={video()} onOpen={props.onOpen} />}
    </List>
  );
}

/** The tabs beside or under the video (lib/ui/pages/watch_page.dart
 * `_SidePanel`): what plays next, and the comments when the video is one
 * of YouTube's. [header] goes above the tabs in the same scrolling list. */
export function WatchPanel(props: {
  id: string;
  related: VideoSummary[];
  loading: boolean;
  error?: unknown;
  onOpen: (video: VideoSummary) => void;
  onRetry: () => void;
  header?: JSX.Element;
  /** The chat panel, given the tab bar to put over it; none without a
   * chat. */
  chat?: (header: JSX.Element) => JSX.Element;
  /** The chat comes first: a live stream's. */
  chatFirst?: boolean;
  /** At the end of the tab row. */
  trailing?: JSX.Element;
}) {
  type Tab = {id: 'next' | 'comments' | 'chat'; label: string};
  const tab = signal<Tab['id']>('next');
  // Focus mode leaves out what plays next, the comments, or both.
  const tabs = (): Tab[] => {
    const chat: Tab[] = props.chat ? [{id: 'chat', label: tr('Chat')}] : [];
    return [
      ...(props.chatFirst ? chat : []),
      ...(showRelated() ? [{id: 'next' as const, label: tr('Up next')}] : []),
      ...(props.id && showComments()
        ? [{id: 'comments' as const, label: tr('Comments')}]
        : []),
      ...(props.chatFirst ? [] : chat),
    ];
  };
  const shown = () =>
    tabs().some(t => t.id === tab()) ? tab() : tabs()[0]?.id;
  const bar = (
    <View>
      {props.header}
      <View
        role="tablist"
        class="border-b border-border"
        style={{
          flexDirection: 'row',
          paddingHorizontal: space.md,
          gap: space.xs,
        }}
      >
        <Each of={tabs()} key={(t: Tab) => t.id}>
          {entry => (
            <BaseButton
              role="tab"
              accessibilityLabel={entry().label}
              selected={shown() === entry().id}
              onPress={() => tab.set(entry().id)}
              class="rounded-(--radius) hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
              style={{paddingHorizontal: space.md, paddingVertical: space.sm}}
            >
              <Text
                class={
                  shown() === entry().id
                    ? 'text-foreground'
                    : 'text-muted-foreground'
                }
                style={{
                  fontSize: type.body,
                  fontWeight: shown() === entry().id ? '600' : '400',
                }}
              >
                {entry().label}
              </Text>
            </BaseButton>
          )}
        </Each>
        <View style={{flex: 1}} />
        {props.trailing}
      </View>
    </View>
  );
  return (
    <If
      when={shown() !== undefined}
      else={<Scroll style={{flex: 1}}>{props.header}</Scroll>}
    >
      <If
        when={shown() === 'chat' ? props.chat : undefined}
        else={
          <If
            when={shown() === 'comments' && props.id}
            else={
              <UpNext
                related={props.related}
                loading={props.loading}
                error={props.error}
                onOpen={props.onOpen}
                onRetry={props.onRetry}
                header={bar}
              />
            }
          >
            <Comments id={props.id} header={bar} />
          </If>
        }
      >
        {chat => chat()(bar)}
      </If>
    </If>
  );
}
