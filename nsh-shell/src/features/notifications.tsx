// The bell: the account's YouTube notifications (lib/ui/notifications_panel.dart).
// The top bar's bell shows while the browser sign-in is there, with how many
// are new; it opens the list, and a press on one opens what it is about.
import {openLink} from '../app/links';
import {Image, openUrl, Scroll, signal, Text, View} from 'nsh';
import type {Notice as YoutubeNotice} from 'lumtub-native';
import {
  bellAvailable,
  loadMoreNotices,
  noticeOpened,
  notices,
  noticesError,
  noticesLoaded,
  noticesLoading,
  noticesMore,
  openBell,
  unseen,
} from '../app/account';
import {remember} from '../app/history';
import {tr} from '../app/l10n';
import {navigate} from '../app/nav';
import {
  dismiss,
  Avatar,
  Button,
  LIST,
  Modal,
  Spinner,
  Tap,
  fingers,
  space,
  type,
} from '../ui';

/** The unread count drawn on the bell: up to 99, then "99+" (`bellCount`). */
export function bellLabel(count: number): string {
  return count > 99 ? '99+' : String(count);
}

/** What a screen reader says for the bell with [count] new notifications. */
export function bellName(count: number): string {
  return count === 0
    ? tr('Notifications')
    : tr('Notifications, {0} new', bellLabel(count));
}

const listing = signal(false);

/** Near the end of the list, in points, the next page is read. */
const NEAR_END = 160;

/** The id of the video [link] opens, none for any other address. */
export function videoOf(link: string): string | undefined {
  const match =
    /^https:\/\/(?:www\.|m\.)?youtube\.com\/(?:watch\?(?:[^#]*&)?v=|shorts\/|live\/)([\w-]{11})(?:[&?#/]|$)/.exec(
      link,
    ) ?? /^https:\/\/youtu\.be\/([\w-]{11})(?:[&?#/]|$)/.exec(link);
  return match?.[1];
}

/** The id of the channel [link] opens, none for any other address. */
export function channelOf(link: string): string | undefined {
  return /^https:\/\/(?:www\.|m\.)?youtube\.com\/channel\/(UC[\w-]{22})(?:[?#/]|$)/.exec(
    link,
  )?.[1];
}

/** Opens what [notice] is about, a video or a channel here and anything
 * else on youtube.com in the browser (`openNotice`), and marks it read. */
export function openNotice(notice: YoutubeNotice): void {
  noticeOpened(notice);
  const link = notice.link;
  if (!link) return;
  const video = videoOf(link);
  const channel = channelOf(link);
  if (video) {
    const opened = {
      id: video,
      kind: 'video',
      title: notice.message,
      channel: '',
      channelId: '',
      live: false,
      members: false,
      length: '',
      count: '',
      thumbnail: notice.picture ?? '',
    };
    remember(opened);
    navigate({name: 'watch', video: opened});
  } else if (channel) {
    navigate({
      name: 'channel',
      channel: {
        id: channel,
        name: notice.message,
        avatar: notice.avatar ?? '',
        subscribers: '',
      },
    });
  } else if (/^https:\/\/(?:www\.)?youtube\.com\//.test(link)) {
    // Posts, @handles and playlists open here too; the rest in the browser.
    void openLink(link).then(async opened => {
      if (!opened) await openUrl(link).catch(() => undefined);
    });
  }
}

/** Opens the list of notifications (the bell, the TV menu's entry). */
export function openNotifications(): void {
  listing.set(true);
  void openBell();
}

/** The top bar's bell, with the count of new notifications over it; none
 * while the browser sign-in is not there. */
export function BellButton() {
  return (
    <If when={bellAvailable()}>
      <View>
        <Button
          label={bellName(unseen())}
          icon="bell"
          iconOnly
          variant={listing() ? 'secondary' : 'bar'}
          onPress={openNotifications}
        />
        <If when={unseen() > 0}>
          <View
            class="bg-primary rounded-full border-topbar-foreground"
            style={{
              borderWidth: 1.5,
              position: 'absolute',
              // On the icon of a finger's 48-point button.
              top: fingers() ? 8 : 0,
              right: fingers() ? 4 : 0,
              minWidth: 18,
              height: 18,
              paddingHorizontal: 2.5,
              alignItems: 'center',
              justifyContent: 'center',
              pointerEvents: 'none',
            }}
          >
            <Text
              class="text-primary-foreground"
              style={{fontSize: type.caption, fontWeight: '700'}}
            >
              {bellLabel(unseen())}
            </Text>
          </View>
        </If>
      </View>
    </If>
  );
}

/** One notification: who sent it, what it says, when, and the video's
 * picture. Unread ones are in bold with a dot, and say so when read aloud. */
function NoticeRow(props: {notice: YoutubeNotice}) {
  const spoken = () =>
    [
      props.notice.read ? '' : tr('Unread'),
      props.notice.message,
      props.notice.sent,
    ]
      .filter(Boolean)
      .join(', ');
  return (
    <Tap
      label={spoken()}
      onPress={() => {
        listing.set(false);
        openNotice(props.notice);
      }}
    >
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'flex-start',
          gap: space.sm,
        }}
      >
        <View
          style={{
            width: space.sm,
            height: 40,
            alignItems: 'center',
            justifyContent: 'center',
          }}
        >
          <If when={!props.notice.read}>
            <View
              class="bg-primary rounded-full"
              style={{width: 6, height: 6}}
            />
          </If>
        </View>
        <Avatar
          channel={{
            name: props.notice.message,
            avatar: props.notice.avatar ?? '',
          }}
          size={40}
        />
        <View style={{flex: 1}}>
          <Text
            class="text-foreground"
            style={{
              fontSize: type.body,
              fontWeight: props.notice.read ? '400' : '600',
              numberOfLines: 3,
            }}
          >
            {props.notice.message}
          </Text>
          <If when={props.notice.sent}>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption}}
            >
              {props.notice.sent}
            </Text>
          </If>
        </View>
        <If when={props.notice.picture}>
          {picture => (
            <Image
              src={picture()}
              accessible={false}
              class="rounded-(--radius)"
              style={{width: 96, height: 54, objectFit: 'cover'}}
            />
          )}
        </If>
      </View>
    </Tap>
  );
}

/** What the list says in place of notifications. */
function Message(props: {text: string; retry?: boolean}) {
  return (
    <View style={{alignItems: 'center', gap: space.md, padding: space.xl}}>
      <Text
        role="alert"
        class="text-muted-foreground"
        style={{fontSize: type.body, textAlign: 'center'}}
      >
        {props.text}
      </Text>
      <If when={props.retry}>
        <Button
          label={tr('Retry')}
          variant="ghost"
          onPress={() => void openBell()}
        />
      </If>
    </View>
  );
}

/** The list of notifications, over the page while the bell is open. */
export function NotificationsDialog() {
  const close = () => listing.set(false);
  return (
    <Modal
      as="panel"
      open={listing() && bellAvailable()}
      title={tr('Notifications')}
      onClose={close}
      width={488}
      filled
      actions={
        <Button
          label={tr('Close')}
          variant="ghost"
          onPress={() => dismiss(close)}
        />
      }
    >
      <View style={LIST}>
        <If
          when={noticesLoaded()}
          else={
            <If
              when={noticesError()}
              else={
                <View style={{alignItems: 'center', padding: space.xl}}>
                  <Spinner label={tr('Loading…')} />
                </View>
              }
            >
              {error => <Message text={error()} retry />}
            </If>
          }
        >
          <If
            when={notices().length > 0}
            else={
              <Message
                text={tr(
                  'No notifications yet. New videos and replies from YouTube show up here.',
                )}
              />
            }
          >
            <Scroll
              style={{flexShrink: 1}}
              onScroll={e => {
                if (
                  e.contentSize.height - e.offset.y - e.size.height <
                  NEAR_END
                )
                  void loadMoreNotices();
              }}
            >
              <Each of={notices()}>{n => <NoticeRow notice={n()} />}</Each>
              <If when={noticesMore() || noticesError()}>
                <View style={{alignItems: 'center', padding: space.sm}}>
                  <If
                    when={noticesLoading()}
                    else={
                      <Button
                        label={noticesError() ? tr('Retry') : tr('More')}
                        variant="ghost"
                        onPress={() => void loadMoreNotices()}
                      />
                    }
                  >
                    <Spinner label={tr('Loading…')} />
                  </If>
                </View>
              </If>
            </Scroll>
          </If>
        </If>
      </View>
    </Modal>
  );
}
