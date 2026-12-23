import {
  batch,
  computed,
  effect,
  type JSX,
  openUrl,
  Scroll,
  signal,
  Text,
  untracked,
  View,
} from 'nsh';
import {
  Church,
  ListOrder,
  YouTube,
  type ChannelSummary,
  type PostSummary,
  type VideoSummary,
} from 'lumtub-native';
import {toTop} from '../app/page-scroll';
import {isPhone} from '../app/form';
import {channelSort, keepChannelSort} from '../app/channel-sorts';
import {DURATIONS} from '../app/durations';
import {account, setSubscribed} from '../app/account';
import {tick} from '../app/haptics';
import {follow, follows, isFollowing, unfollow} from '../app/follows';
import {history} from '../app/history';
import {orderChannels} from '../app/list-order';
import {groups} from '../app/groups';
import {language, tr, trMessage} from '../app/l10n';
import {back, navigate} from '../app/nav';
import {tv} from '../app/tv';
import {
  channelOrder,
  feedLength,
  syncFollowToYoutube,
} from '../app/preferences';
import {Menu} from 'nsh/base';
import {createRipple} from '../ui/Ripple';
import {
  feedError,
  feedLoading,
  feedVideos,
  openFeed,
  refreshFeed,
} from '../app/feed';
import {stillListed, block, isBlocked, unblock} from '../app/filters';
import {say} from '../app/say';
import {
  Avatar,
  Button,
  Chips,
  Choice,
  display,
  Icon,
  MenuItem,
  Modal,
  Notice,
  Pressable,
  SearchField,
  SideRail,
  space,
  STATE_LAYER,
  Spinner,
  type,
  VideoGrid,
  slopFor,
  PageHeading,
  fingers,
  SkeletonGrid,
} from '../ui';
import {menuPopup, POPUP_MOTION} from '../ui/VideoMenu';
import {RecommendItem} from './filters';
import {WIDE_LAYOUT} from './explore';
import {exportFollows, importFollows} from './follow-import';
import {Feed, FeedFailures, PagedList} from './feed';
import {ChannelGroups, GroupChips, ManageGroups} from './groups';
import {LinkedPost, PostComments, postList} from './posts';
import {Translatable} from './translatable';

/** Below this width a post's comments take the posts' place instead of
 * opening beside them, and the panel's width (`_sideBySide`, `_panelWidth`). */
const SIDE_BY_SIDE = 960;
const COMMENTS_PANEL = 440;

/** The size of a channel's picture in its page's header, in points, on a
 * phone and elsewhere. */
const AVATAR = 56;
const AVATAR_NARROW = 44;
/** Below this width Follow goes under the name and the browser button moves
 * into the menu (`ChannelHeader`). */
const NARROW_HEADER = 480;

/** The menu beside Follow (`ChannelMenuButton`): stop recommending or block
 * the channel, or join it as a member on YouTube. */
export function ChannelMenu(props: {
  channel: ChannelSummary;
  /** Offers the channel's page in the browser too. */
  browser?: boolean;
}) {
  const blocked = () => isBlocked(props.channel.id);
  const ripple = createRipple();
  return (
    <Menu
      accessibilityLabel={tr('More')}
      placement="bottom"
      align="end"
      offset={6}
      popupClass={menuPopup()}
      {...POPUP_MOTION}
      trigger={
        <View
          class={ripple.classes(`${STATE_LAYER} rounded-full`)}
          onPressDown={ripple.down}
          onPressUp={ripple.up}
          onLayout={ripple.measure}
          hitSlop={slopFor(40)}
          style={{
            width: fingers() ? 48 : 40,
            height: 40,
            alignItems: 'center',
            justifyContent: 'center',
          }}
        >
          {ripple.layer(() => `${STATE_LAYER} rounded-full`)}
          <Icon name="dotsThreeVertical" size={24} />
        </View>
      }
    >
      <If when={props.browser}>
        <MenuItem onSelect={() => openInBrowser(props.channel.id)}>
          <Icon name="arrowSquareOut" size={16} />
          <Text style={{fontSize: type.body}}>{tr('Open in browser')}</Text>
        </MenuItem>
      </If>
      <RecommendItem id={props.channel.id} name={props.channel.name} />
      <MenuItem
        onSelect={() =>
          blocked()
            ? unblock(props.channel.id)
            : block(props.channel.id, props.channel.name)
        }
      >
        <Icon name={blocked() ? 'user' : 'prohibit'} size={16} />
        <Text style={{fontSize: type.body}}>
          {blocked() ? tr('Unblock this channel') : tr('Block this channel')}
        </Text>
      </MenuItem>
      <MenuItem
        onSelect={() =>
          void openUrl(
            `https://www.youtube.com/channel/${props.channel.id}/join`,
          )
        }
      >
        <Icon name="medal" size={16} />
        <Text style={{fontSize: type.body}}>
          {tr('Join as a member on YouTube in your browser')}
        </Text>
      </MenuItem>
    </Menu>
  );
}

function openInBrowser(id: string): void {
  void openUrl(`https://www.youtube.com/channel/${id}`);
}

/** Follow or Following for [channel], kept on this device. */
export function FollowButton(props: {
  channel: ChannelSummary;
  /** Offers the subscription groups of the channel while it is followed. */
  groups?: boolean;
  /** Once followed, the tick alone, as beside the name on a narrow phone. */
  compact?: boolean;
}) {
  const status = signal('');
  const picking = signal(false);
  const toggle = () => {
    // Also on YouTube when signed in and the setting is on
    // (`AppController.toggleFollow`).
    const youtube = account().canAct && syncFollowToYoutube();
    if (isFollowing(props.channel.id)) {
      unfollow(props.channel.id);
      if (youtube) void setSubscribed(props.channel.id, false);
      status.set(
        youtube
          ? tr('Unfollowed and unsubscribed on YouTube')
          : tr('Unfollowed'),
      );
    } else {
      follow(props.channel);
      if (youtube) void setSubscribed(props.channel.id, true);
      status.set(
        youtube
          ? tr('Followed and subscribed on YouTube')
          : tr('Followed. New videos will appear in "Subscriptions"'),
      );
    }
  };
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: props.compact ? space.md : space.xs,
      }}
    >
      <Button
        label={isFollowing(props.channel.id) ? tr('Following') : tr('Follow')}
        icon={isFollowing(props.channel.id) ? 'check' : 'plus'}
        iconOnly={props.compact && isFollowing(props.channel.id)}
        variant={
          props.compact && isFollowing(props.channel.id) ? 'tonal' : 'primary'
        }
        onPress={toggle}
      />
      <If when={props.groups && isFollowing(props.channel.id)}>
        <Button
          label={tr('Subscription groups')}
          icon="folder"
          iconOnly
          variant="tonal"
          onPress={() => picking.set(true)}
        />
        <If when={picking()}>
          <ChannelGroups
            channel={props.channel}
            onClose={() => picking.set(false)}
          />
        </If>
      </If>
      <If when={status()}>
        <Text
          role="status"
          class="text-muted-foreground"
          style={{fontSize: type.caption}}
        >
          {status()}
        </Text>
      </If>
    </View>
  );
}

/** Opens [channel]'s page. */
export function openChannel(channel: ChannelSummary): void {
  navigate({name: 'channel', channel});
}

/** The tabs of a channel page in the Flutter app's order (`ChannelTab`)
 * with their names; Podcasts, which it cannot list, left out. */
const TAB_LABELS = {
  videos: 'Videos',
  shorts: 'Shorts',
  live: 'Live',
  releases: 'Releases',
  playlists: 'Playlist',
  posts: 'Community',
} as const;
type ChannelTab = keyof typeof TAB_LABELS;
const TABS = Object.keys(TAB_LABELS) as ChannelTab[];

/** The orders that fit each tab (`ChannelSort.fits`), newest first being
 * the default. Shorts are not ordered by length: every Short is about as
 * short as the next. */
const SORTS: Partial<Record<ChannelTab, string[]>> = {
  videos: ['Latest', 'Popular', 'Oldest', 'Longest', 'Shortest'],
  live: ['Latest', 'Popular', 'Oldest', 'Longest', 'Shortest'],
  shorts: ['Latest', 'Popular', 'Oldest'],
  playlists: ['Latest', 'Last video added'],
};
const LATEST = 'Latest';
/** Orders YouTube never offers, made here from the whole tab
 * (`ChannelSort.madeHere`). */
const BY_LENGTH = ['Longest', 'Shortest'];
/** Orders made here too when YouTube leaves their chip out
 * (`ChannelSort.canBeMadeHere`). */
const MADE_WHEN_MISSING = ['Popular', 'Oldest'];
/** How often the count of videos read is shown anew while a tab is read
 * whole, in milliseconds. */
const READ_POLL = 400;

/** The tabs each channel was found to have, so it opens on one it has
 * (`_tabsByChannel`): the newest [TABS_KEPT] channels. */
const tabsByChannel = new Map<string, ChannelTab[]>();
const TABS_KEPT = 200;

/** The search field's width beside the tabs, in points. */
const SEARCH_WIDTH = 280;

/** A channel's page (lib/ui/pages/channel_page.dart): its picture, name and
 * subscribers, Follow, its tabs (only those it has) with their orders, and
 * a search of the channel: YouTube's (All) or one tab's titles. */
export function ChannelView(props: {
  channel: ChannelSummary;
  /** The tab to open on, such as a linked post's Community. */
  tab?: ChannelTab;
  /** A linked post, shown alone with its comments. */
  post?: PostSummary;
  onOpen: (video: VideoSummary) => void;
}) {
  const linked = untracked(() => props.post);
  if (linked)
    return (
      <LinkedPost
        post={linked}
        channel={props.channel}
        onOpen={props.onOpen}
        onChannel={() => openChannel(props.channel)}
      />
    );
  const id = props.channel.id;
  const sortFor = (t: ChannelTab) => {
    const kept = channelSort(id);
    return kept && SORTS[t]?.includes(kept) ? kept : LATEST;
  };
  const had = tabsByChannel.get(id) ?? null;
  const known = signal<ChannelSummary>(props.channel);
  const tab = signal<ChannelTab>(
    props.tab ??
      (!had || had.includes('videos') ? 'videos' : (had[0] ?? 'videos')),
  );
  const tabs = signal<ChannelTab[] | null>(had);
  const sort = signal(sortFor(tab()));
  const length = signal('any');
  /** The tab shown is ordered here, read whole, with the videos read so far. */
  const ordered = signal(false);
  const read = signal(0);
  const typed = signal('');
  /** The search shown, and the tab it filters (none: YouTube's). */
  const query = signal<string | null>(null);
  const within = signal<ChannelTab | null>(null);
  const width = signal(0);
  const pageWidth = signal(0);
  /** The post whose comments are open: beside the posts on a wide page,
   * in their place on a narrow one. */
  const commentsFor = signal<PostSummary | null>(null);
  const sideBySide = () => pageWidth() >= SIDE_BY_SIDE;
  /** How far the list is scrolled, and where the tabs start in its
   * header: a phone keeps them at the top past there (`_PinnedRow`). */
  // Kept with the list it is of: another one starts at its top.
  const scrolled = signal({of: '', y: 0});
  const tabsAt = signal(0);
  const onScroll = (y: number) => scrolled.set({of: key(), y});
  const pinned = () =>
    isPhone() &&
    query() === null &&
    tabsAt() > 0 &&
    scrolled().of === key() &&
    scrolled().y > tabsAt() &&
    !commentsFor();
  const openComments = (post: PostSummary) =>
    commentsFor.set(
      commentsFor()?.id === post.id && sideBySide() ? null : post,
    );

  const shownTabs = () => TABS.filter(t => tabs()?.includes(t) ?? true);
  const sorts = () => (query() === null ? (SORTS[tab()] ?? []) : []);
  const byLength = () =>
    query() === null && SORTS[tab()]?.includes('Longest') === true;
  const posts = () => (query() === null ? tab() : within()) === 'posts';
  const search = (text: string, into: ChannelTab | null) => {
    const words = text.trim();
    query.set(words || null);
    within.set(words ? into : null);
  };
  const load = (continuation: string | null) => {
    const q = query();
    const asked = q === null ? tab() : (within() ?? 'search');
    const order = sort() === LATEST || q !== null ? null : sort();
    return YouTube.channel(
      id,
      asked,
      order,
      q,
      byLength() ? length() : null,
      continuation,
      language(),
    );
  };
  const orderedPart = (part: string | null) =>
    YouTube.channelOrdered(
      id,
      tab(),
      sort(),
      byLength() ? length() : 'any',
      part,
      language(),
    );
  /** The tab read whole and ordered here, the count read shown meanwhile. */
  const readWhole = async () => {
    ordered.set(true);
    read.set(0);
    const counting = setInterval(
      () => read.set(YouTube.channelRead()),
      READ_POLL,
    );
    try {
      return await orderedPart(null);
    } finally {
      clearInterval(counting);
    }
  };
  const first = async () => {
    ordered.set(false);
    const madeHere = query() === null && BY_LENGTH.includes(sort());
    let page = madeHere ? await readWhole() : await load(null);
    if (
      !madeHere &&
      query() === null &&
      MADE_WHEN_MISSING.includes(sort()) &&
      !page.missing &&
      !page.sorts.includes(sort())
    ) {
      page = {
        ...(await readWhole()),
        channel: page.channel,
        tabs: page.tabs,
        sorts: page.sorts,
      };
    }
    known.set({
      ...page.channel,
      name: page.channel.name || props.channel.name,
      avatar: page.channel.avatar || props.channel.avatar,
    });
    if (page.tabs.length > 0) {
      const has = TABS.filter(t => page.tabs.includes(t));
      tabsByChannel.delete(id);
      tabsByChannel.set(id, has);
      while (tabsByChannel.size > TABS_KEPT)
        tabsByChannel.delete(tabsByChannel.keys().next().value as string);
      tabs.set(
        has.includes(tab()) || query() !== null
          ? TABS.filter(t => has.includes(t) || t === tab())
          : has,
      );
      const firstHad = has[0];
      if (query() === null && !has.includes(tab()) && firstHad)
        pickTab(firstHad);
    }
    return page;
  };
  const pickTab = (t: ChannelTab) =>
    batch(() => {
      tab.set(t);
      sort.set(sortFor(t));
    });
  const pickSort = (s: string) => {
    sort.set(s);
    keepChannelSort(id, s, LATEST);
  };
  /** The channel's rite from the videos loaded (`channelRite`). */
  const channelRite = (loaded: unknown[]) => {
    const videos = loaded.filter(
      (item): item is VideoSummary =>
        typeof item === 'object' && item !== null && 'title' in item,
    );
    return Church.channel(
      id,
      known().name,
      videos.map(v => v.id),
      videos.map(v => v.title),
    );
  };
  const narrow = () => width() > 0 && width() < NARROW_HEADER;
  // One row that scrolls sideways: `Chips` wraps.
  const tabChips = () => (
    <Scroll horizontal>
      <View style={{flexDirection: 'row', gap: space.sm}}>
        <Each of={shownTabs()}>
          {t => (
            <Button
              label={tr(TAB_LABELS[t()])}
              size="sm"
              variant={t() === tab() ? 'chosen' : 'chip'}
              active={t() === tab()}
              onPress={() => {
                // The tab shown, pressed again, goes to its top.
                if (t() === tab()) return void toTop();
                tick();
                pickTab(t());
              }}
            />
          )}
        </Each>
      </View>
    </Scroll>
  );
  const header = (shown: () => unknown[], loading: () => boolean) => {
    const nameText = (text: () => string, look: () => string) => (
      <Text
        role="header"
        class={`${look() || 'text-foreground'} font-display`}
        style={{
          fontSize: narrow() ? type.heading : display.sm,
          fontWeight: '700',
          numberOfLines: narrow() ? 2 : 1,
        }}
      >
        {text()}
      </Text>
    );
    const names = () => (
      <View style={{flex: 1, gap: 2}}>
        <If
          when={known().name}
          else={nameText(
            () => tr('YouTube'),
            () => '',
          )}
        >
          <Translatable
            text={known().name}
            rite={() => channelRite(shown())}
            render={(text, look) =>
              nameText(
                () => text,
                () => look,
              )
            }
          />
        </If>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, numberOfLines: 1}}
        >
          {known().subscribers
            ? tr('{0} subscribers', known().subscribers)
            : tr('YouTube channels')}
        </Text>
      </View>
    );
    const searched = (q: string) => (
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          alignItems: 'center',
          gap: space.sm,
        }}
      >
        <Text
          class="text-foreground"
          style={{fontSize: type.title, fontWeight: '600'}}
        >
          {tr('Search "{0}"', q)}
        </Text>
        <Chips<ChannelTab | null>
          items={[null, ...shownTabs()]}
          label={t => (t ? tr(TAB_LABELS[t]) : tr('All'))}
          selected={t => t === within()}
          onPick={t => search(q, t)}
        />
      </View>
    );
    return (
      <View
        style={{paddingTop: space.sm, paddingBottom: space.md, gap: space.md}}
        onLayout={e => width.set(e.bounds.size.width)}
      >
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <Button
            label={tr('Back')}
            icon="arrowLeft"
            iconOnly
            variant="ghost"
            onPress={() => back()}
          />
          <Avatar channel={known()} size={narrow() ? AVATAR_NARROW : AVATAR} />
          {names()}
          <If when={!narrow()}>
            <FollowButton channel={known()} groups />
            <Button
              label={tr('Open in browser')}
              icon="arrowSquareOut"
              iconOnly
              variant="ghost"
              onPress={() => openInBrowser(id)}
            />
          </If>
          <ChannelMenu channel={known()} browser={narrow()} />
        </View>
        <If when={narrow()}>
          <FollowButton channel={known()} groups />
        </If>
        <View
          onLayout={e => tabsAt.set(e.bounds.origin.y)}
          style={
            narrow()
              ? {gap: space.sm}
              : {flexDirection: 'row', alignItems: 'center', gap: space.md}
          }
        >
          <View style={narrow() ? {} : {flex: 1, minWidth: 0}}>
            <If when={query()} else={tabChips()}>
              {q => searched(q())}
            </If>
          </View>
          <View style={narrow() ? {} : {width: SEARCH_WIDTH}}>
            <SearchField
              value={typed()}
              placeholder={
                tab() === 'posts'
                  ? tr("Search this channel's posts")
                  : tr('Search videos in this channel')
              }
              onChange={text => {
                typed.set(text);
                if (!text) search('', null);
              }}
              onSubmit={text =>
                search(text, tab() === 'posts' ? 'posts' : null)
              }
            />
          </View>
        </View>
        <If when={sorts().length > 1}>
          <View
            style={{
              flexDirection: 'row',
              flexWrap: 'wrap',
              alignItems: 'center',
              gap: space.sm,
            }}
          >
            <Chips
              items={sorts()}
              label={s => tr(s)}
              selected={s => s === sort()}
              onPick={pickSort}
            />
            <If when={byLength()}>
              <Choice
                label={tr('Duration')}
                items={DURATIONS.map(d => ({
                  value: d.value,
                  title: tr(d.label),
                }))}
                value={length()}
                onChange={v => length.set(v)}
              />
            </If>
          </View>
        </If>
        <If when={ordered() && loading() && shown().length === 0 && read() > 0}>
          <Text class="text-muted-foreground" style={{fontSize: type.body}}>
            {BY_LENGTH.includes(sort())
              ? tr(
                  'Reading all videos to sort them by length: {0} so far',
                  read(),
                )
              : tr('Reading all videos to sort them: {0} so far', read())}
          </Text>
        </If>
      </View>
    );
  };
  const empty = () => {
    if (query() !== null) {
      return posts() ? (
        <Notice
          icon="chats"
          title={tr('No community posts found')}
          detail={tr('Only recent posts were searched. Try other keywords.')}
        />
      ) : (
        <Notice
          icon="magnifyingGlass"
          title={tr('Nothing found in this channel')}
          detail={tr('Try other keywords.')}
        />
      );
    }
    return posts() ? (
      <Notice
        icon="chats"
        title={tr('This channel has no community posts yet')}
      />
    ) : (
      <Notice
        icon="filmReel"
        title={tr('This channel has no {0}', tr(TAB_LABELS[tab()]))}
      />
    );
  };
  const key = () =>
    `channel:${id}:${tab()}:${sort()}:${length()}:${query()}:${within()}:${language()}`;
  const next = (_: number, continuation: string | null) =>
    continuation
      ? ordered()
        ? orderedPart(continuation)
        : load(continuation)
      : null;
  const content = (
    <If
      when={posts()}
      else={
        <Feed
          key={key()}
          first={first}
          next={next}
          onOpen={props.onOpen}
          header={header}
          empty={empty()}
          onScroll={onScroll}
        />
      }
    >
      <View
        style={{flex: 1, flexDirection: 'row'}}
        onLayout={e => pageWidth.set(e.bounds.size.width)}
      >
        <If when={!(commentsFor() && !sideBySide())}>
          <View style={{flex: 1}}>
            <PagedList
              key={key()}
              first={first}
              next={next}
              items={page => page.posts}
              list={postList(
                known,
                props.onOpen,
                commentsFor,
                openComments,
                onScroll,
              )}
              header={header}
              empty={empty()}
            />
          </View>
        </If>
        <If when={commentsFor()}>
          {post => (
            <View
              class={sideBySide() ? 'border-l border-border' : ''}
              style={sideBySide() ? {width: COMMENTS_PANEL} : {flex: 1}}
            >
              <PostComments
                post={post()}
                onClose={() => commentsFor.set(null)}
              />
            </View>
          )}
        </If>
      </View>
    </If>
  );
  return (
    <View style={{flex: 1}}>
      {content}
      <If when={pinned()}>
        <View
          testID="pinned-tabs"
          class="bg-background"
          style={{
            position: 'absolute',
            left: 0,
            right: 0,
            top: 0,
            paddingHorizontal: space.xl,
            paddingVertical: space.sm,
          }}
        >
          {tabChips()}
        </View>
      </If>
    </View>
  );
}

/** The subscription rail's narrowest and widest, in points
 * (`_ChannelStrip.railWidth`). */
const RAIL_MIN = 92;
const RAIL_MAX = 360;
/** How many channels the rail or the row holds; the rest are in the full
 * list (`_ChannelStrip.shown`). */
const SHOWN = 60;
/** The rail's width, kept while the app runs (`PageMemory`). */
const railWidth = signal(RAIL_MIN);
/** How new a video is, in seconds, for its channel to carry the dot. */
const FRESH = 2 * 86400;
/** The channel the feed is narrowed to. */
const narrowed = signal<ChannelSummary | null>(null);

/** A channel in search results (`ChannelResultTile`): its picture, name,
 * handle and subscribers, and Follow. */
export function ChannelRow(props: {result: VideoSummary}) {
  const channel = (): ChannelSummary => ({
    id: props.result.channelId,
    name: props.result.title,
    avatar: props.result.thumbnail,
    subscribers: props.result.count,
  });
  const meta = () =>
    [
      props.result.channel,
      props.result.count ? tr('{0} subscribers', props.result.count) : '',
    ]
      .filter(part => part)
      .join(' · ');
  return (
    <View
      class="bg-card border border-border rounded-(--radius-lg)"
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.lg,
        paddingHorizontal: space.lg,
        paddingVertical: space.md,
        marginBottom: space.sm,
      }}
    >
      <Pressable
        look="plain"
        accessibilityLabel={[props.result.title, meta()]
          .filter(part => part)
          .join(', ')}
        onPress={() => openChannel(channel())}
        style={{
          flex: 1,
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.lg,
        }}
      >
        <Avatar channel={channel()} size={60} />
        <View style={{flex: 1, gap: 2}}>
          <Text
            class="text-foreground"
            style={{fontSize: type.title, fontWeight: '600', numberOfLines: 1}}
          >
            {props.result.title || tr('YouTube channels')}
          </Text>
          <If when={meta()}>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption, numberOfLines: 1}}
            >
              {meta()}
            </Text>
          </If>
        </View>
      </Pressable>
      <FollowButton channel={channel()} />
    </View>
  );
}

/** One channel in the rail or the row: its picture ringed when chosen, or
 * red with a Live tag while it streams (`_StripItem`). */
function StripItem(props: {
  label: string;
  width: number;
  selected: boolean;
  live?: boolean;
  /** Has a video of the last two days: a dot on the picture. */
  fresh?: boolean;
  picture: JSX.Element;
  onPress: () => void;
}) {
  return (
    <Pressable
      look="tile"
      accessibilityLabel={props.label}
      accessibilityState={{selected: props.selected}}
      tooltip={props.label}
      onPress={props.onPress}
      style={{
        width: props.width,
        paddingVertical: space.xs,
        alignItems: 'center',
        gap: space.xs,
      }}
    >
      <View
        class={`rounded-full border-2 ${props.selected ? 'border-primary' : props.live ? 'border-live' : 'border-transparent'}`}
        style={{padding: 2}}
      >
        {props.picture}
        <If when={props.fresh && !props.live}>
          <View
            testID="unseen"
            class="bg-primary border-2 border-background rounded-full"
            style={{
              position: 'absolute',
              right: 0,
              top: 0,
              width: 12,
              height: 12,
            }}
          />
        </If>
      </View>
      <If when={props.live}>
        <Text
          class="bg-live text-on-video rounded-sm"
          style={{
            marginTop: -10,
            paddingHorizontal: 4,
            fontSize: type.small,
            fontWeight: '700',
          }}
        >
          {tr('Live')}
        </Text>
      </If>
      <Text
        class={props.selected ? 'text-primary' : 'text-muted-foreground'}
        style={{
          fontSize: type.caption,
          fontWeight: props.selected ? '600' : '400',
          textAlign: 'center',
          paddingHorizontal: 4,
          numberOfLines: props.width > 100 ? 2 : 1,
        }}
      >
        {props.label}
      </Text>
    </Pressable>
  );
}

/** The followed channels down the left of a wide page or across the top
 * of a narrow one, All first and the full list last (`_ChannelStrip`). */
function ChannelStrip(props: {
  channels: ChannelSummary[];
  vertical: boolean;
  itemWidth: number;
  live: Set<string>;
  /** Channels with a video of the last two days. */
  fresh: Set<string>;
  onShowAll: () => void;
}) {
  const ordered = () => {
    const picked = narrowed();
    const first = props.channels.slice(0, SHOWN);
    return picked && !first.some(c => c.id === picked.id)
      ? [picked, ...first.slice(0, SHOWN - 1)]
      : first;
  };
  const icon = (name: 'stackSimple' | 'listMagnifyingGlass') => (
    <View
      class="bg-muted rounded-full"
      style={{
        width: 44,
        height: 44,
        alignItems: 'center',
        justifyContent: 'center',
      }}
    >
      <Icon
        name={name}
        size={22}
        fill={name === 'stackSimple'}
        tone="muted-foreground"
      />
    </View>
  );
  const items = (
    <>
      <StripItem
        label={tr('All')}
        width={props.itemWidth}
        selected={!narrowed()}
        picture={icon('stackSimple')}
        onPress={() => narrowed.set(null)}
      />
      <Each of={ordered()} key={(c: ChannelSummary) => c.id}>
        {c => (
          <StripItem
            label={c().name || c().id}
            width={props.itemWidth}
            selected={narrowed()?.id === c().id}
            live={props.live.has(c().id)}
            fresh={props.fresh.has(c().id)}
            picture={<Avatar channel={c()} size={44} />}
            onPress={() => narrowed.set(narrowed()?.id === c().id ? null : c())}
          />
        )}
      </Each>
    </>
  );
  const showAll = (
    <StripItem
      label={tr('Show all {0}', props.channels.length)}
      width={props.itemWidth}
      selected={false}
      picture={icon('listMagnifyingGlass')}
      onPress={props.onShowAll}
    />
  );
  return (
    <If
      when={props.vertical}
      else={
        <View style={{flexDirection: 'row', alignItems: 'center'}}>
          <Scroll horizontal style={{flex: 1}}>
            <View style={{flexDirection: 'row'}}>{items}</View>
          </Scroll>
          {showAll}
        </View>
      }
    >
      <View style={{flex: 1}}>
        <Scroll style={{flex: 1, paddingTop: space.sm, paddingHorizontal: 6}}>
          {items}
        </Scroll>
        <View class="border-t border-border" style={{paddingHorizontal: 6}}>
          {showAll}
        </View>
      </View>
    </If>
  );
}

/** Every followed channel, searched by name: a pick narrows the page to
 * it, the arrow opens its page (`_AllChannels`). */
function AllChannels(props: {channels: ChannelSummary[]; onClose: () => void}) {
  const query = signal('');
  const matches = () =>
    props.channels.filter(c =>
      c.name.toLowerCase().includes(query().trim().toLowerCase()),
    );
  return (
    <Modal
      open
      width={520}
      title={tr('Show all {0}', props.channels.length)}
      onClose={props.onClose}
    >
      <SearchField
        value={query()}
        placeholder={tr('Search {0} followed channels', props.channels.length)}
        autoFocus
        onChange={v => query.set(v)}
      />
      <Scroll style={{height: 420}}>
        <If
          when={matches().length > 0}
          else={
            <Notice
              icon="magnifyingGlassMinus"
              title={tr('No matching channels')}
            />
          }
        >
          <Each of={matches()} key={(c: ChannelSummary) => c.id}>
            {c => (
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.sm,
                }}
              >
                <Pressable
                  look="row"
                  accessibilityLabel={c().name || c().id}
                  onPress={() => {
                    props.onClose();
                    narrowed.set(c());
                  }}
                  style={{
                    flex: 1,
                    flexDirection: 'row',
                    alignItems: 'center',
                    gap: space.md,
                    padding: space.sm,
                  }}
                >
                  <Avatar channel={c()} size={36} />
                  <Text
                    class="text-foreground"
                    style={{flex: 1, fontSize: type.body, numberOfLines: 1}}
                  >
                    {c().name || c().id}
                  </Text>
                </Pressable>
                <Button
                  label={`${tr('Open channel')}: ${c().name || c().id}`}
                  icon="arrowSquareOut"
                  iconOnly
                  variant="ghost"
                  onPress={() => {
                    props.onClose();
                    openChannel(c());
                  }}
                />
              </View>
            )}
          </Each>
        </If>
      </Scroll>
    </Modal>
  );
}

/** Subscriptions (lib/ui/pages/library_pages.dart `SubscriptionsPage`,
 * signed out): the followed channels' latest videos, streams on now first;
 * on a wide page the channels are a column down the left, and picking one
 * narrows the videos to it. */
export function SubscriptionsPage(props: {
  onOpen: (video: VideoSummary) => void;
}) {
  // Read again only as Settings' "Refresh automatically" says.
  effect(() => {
    follows();
    language();
    untracked(openFeed);
  });
  const width = signal(0);
  const listing = signal(false);
  /** The subscription group shown, or none for every channel. */
  const groupId = signal<number | undefined>(undefined);
  const managing = signal(false);
  const choosing = signal<number | undefined>(undefined);
  const group = () => groups().find(g => g.id === groupId());
  const live = computed(
    () =>
      new Set(
        feedVideos()
          .filter(v => v.live)
          .map(v => v.channelId),
      ),
  );
  const fresh = computed(() => {
    const since = Date.now() / 1000 - FRESH;
    return new Set(
      feedVideos()
        .filter(v => (v.published ?? 0) > since)
        .map(v => v.channelId),
    );
  });
  const channels = computed(() => {
    const g = group();
    const order = channelOrder();
    return orderChannels(
      g ? follows().filter(c => g.channels.includes(c.id)) : follows(),
      order,
      order === 'recent' ? feedVideos().map(v => v.channelId) : [],
      order === 'watched' ? history().map(h => h.video.channelId) : [],
      order === 'recent' ? [...live()] : [],
    );
  });
  const wide = () => width() >= WIDE_LAYOUT;
  const picked = () => {
    const c = narrowed();
    return c && channels().some(f => f.id === c.id) ? c : null;
  };
  const videos = computed(() => {
    const c = picked();
    const g = group();
    const length = feedLength();
    const chosen = stillListed(feedVideos(), 'followed').filter(
      v =>
        (c ? v.channelId === c.id : !g || g.channels.includes(v.channelId)) &&
        (length === 'any' || ListOrder.admits(length, v.seconds)),
    );
    return [...chosen.filter(v => v.live), ...chosen.filter(v => !v.live)];
  });
  const strip = (vertical: boolean) => (
    <ChannelStrip
      channels={channels()}
      vertical={vertical}
      itemWidth={vertical ? railWidth() - 12 : 72}
      live={live()}
      fresh={fresh()}
      onShowAll={() => listing.set(true)}
    />
  );
  const header = () => (
    <View
      style={{paddingTop: space.lg, paddingBottom: space.lg, gap: space.md}}
    >
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          // Bottoms lined up beside the heading (`HeadingLine`).
          alignItems: isPhone() ? 'center' : 'flex-end',
          gap: space.sm,
        }}
      >
        <PageHeading
          title={tr('Subscriptions')}
          subtitle={tr(
            '{0} channels · Saved on this device only',
            follows().length,
          )}
        />
        <If when={!feedLoading()} else={<Spinner label={tr('Loading…')} />}>
          {/* A TV has no file picker (docs/TV.md, pages). */}
          <If when={!tv()}>
            <Button
              label={tr('Import from file')}
              icon="downloadSimple"
              iconOnly
              variant="ghost"
              onPress={() => void importFollows().then(s => s && say(s))}
            />
            <Button
              label={tr('Export subscriptions')}
              icon="fileArrowUp"
              iconOnly
              variant="ghost"
              onPress={() => void exportFollows().then(say)}
            />
          </If>
          <Button
            label={tr('Refresh')}
            icon="arrowsClockwise"
            variant="ghost"
            onPress={() => void refreshFeed()}
          />
        </If>
      </View>
      <GroupChips
        selected={groupId()}
        onSelect={id => (groupId.set(id), narrowed.set(null))}
        onManage={() => managing.set(true)}
      />
      <If when={!wide()}>{strip(false)}</If>
      <If when={picked()}>
        {c => (
          <View
            style={{
              flexDirection: 'row',
              flexWrap: 'wrap',
              alignItems: 'center',
              gap: space.sm,
            }}
          >
            <Text
              class="text-foreground"
              style={{
                flex: 1,
                minWidth: 160,
                fontSize: type.title,
                fontWeight: '600',
                numberOfLines: 1,
              }}
            >
              {tr('New from {0}', c().name || c().id)}
            </Text>
            <Button
              label={tr('Show all')}
              variant="ghost"
              onPress={() => narrowed.set(null)}
            />
            <Button
              label={tr('Open channel')}
              icon="caretRight"
              onPress={() => openChannel(c())}
            />
          </View>
        )}
      </If>
      <If when={!picked()}>
        <FeedFailures />
      </If>
    </View>
  );
  const empty = () => (
    <If
      when={picked()}
      else={
        <If
          when={group()?.channels.length === 0 ? group() : undefined}
          else={<Notice icon="tray" title={tr('No new videos yet')} />}
        >
          {g => (
            <Notice
              icon="folderOpen"
              title={tr('This group has no channels yet')}
              action={{
                label: tr('Choose channels'),
                onPress: () => (choosing.set(g().id), managing.set(true)),
              }}
            />
          )}
        </If>
      }
    >
      {c => (
        <Notice
          icon="tray"
          title={tr('No recent videos from this channel')}
          action={{
            label: tr('Open the channel for all its videos'),
            icon: 'caretRight',
            onPress: () => openChannel(c()),
          }}
        />
      )}
    </If>
  );
  const page = () => (
    <VideoGrid
      videos={videos()}
      onOpen={props.onOpen}
      onRefresh={() => void refreshFeed()}
      refreshing={feedLoading()}
      header={header()}
      footer={
        <If
          when={feedError()}
          else={
            <If when={videos().length === 0}>
              {feedLoading() ? <SkeletonGrid rows={3} flush /> : empty()}
            </If>
          }
        >
          <Notice
            icon="warningCircle"
            title={trMessage(feedError())}
            action={{
              label: tr('Retry'),
              icon: 'arrowClockwise',
              onPress: () => void refreshFeed(),
            }}
          />
        </If>
      }
    />
  );
  return (
    <View style={{flex: 1}} onLayout={e => width.set(e.bounds.size.width)}>
      <If
        when={follows().length > 0}
        else={
          <Notice
            icon="stack"
            title={tr('No followed channels yet')}
            detail={tr(
              'Tap "Follow" on a player or channel page, and the channel\'s new videos will show up here. You can also import your follow list from a NewPipe, FreeTube or Google Takeout file, or sign in to YouTube to import your subscriptions. Your follow list is stored only on this device.',
            )}
            action={{
              label: tr('Import from file'),
              icon: 'downloadSimple',
              onPress: () => void importFollows().then(s => s && say(s)),
            }}
            extra={
              <If
                when={
                  !account().webSignedIn && account().googleState !== 'signedIn'
                }
              >
                <Button
                  label={tr('Sign in and import subscriptions')}
                  icon="signIn"
                  variant="secondary"
                  onPress={() =>
                    navigate({name: 'settings', category: 'account'})
                  }
                />
              </If>
            }
          />
        }
      >
        <If when={wide()} else={page()}>
          <SideRail
            width={railWidth()}
            min={RAIL_MIN}
            max={RAIL_MAX}
            label={tr('Subscriptions')}
            onResize={w =>
              railWidth.set(Math.min(RAIL_MAX, Math.max(RAIL_MIN, w)))
            }
            rail={strip(true)}
          >
            {page()}
          </SideRail>
        </If>
      </If>
      <If when={listing()}>
        <AllChannels channels={channels()} onClose={() => listing.set(false)} />
      </If>
      <If when={managing()}>
        <ManageGroups
          first={choosing()}
          onClose={() => (managing.set(false), choosing.set(undefined))}
        />
      </If>
    </View>
  );
}
