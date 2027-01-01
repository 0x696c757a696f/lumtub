import {
  cleanup,
  batch,
  computed,
  effect,
  type JSX,
  List,
  openUrl,
  Scroll,
  type ScrollRef,
  signal,
  Text,
  untracked,
  View,
  windowSize,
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
import {grown, isPhone, textGrowth} from '../app/form';
import {channelSort, keepChannelSort} from '../app/channel-sorts';
import {DURATIONS} from '../app/durations';
import {account, setSubscribed} from '../app/account';
import {tick} from '../app/haptics';
import {follow, follows, isFollowing, unfollow} from '../app/follows';
import {history} from '../app/history';
import {orderChannels} from '../app/list-order';
import {groups} from '../app/groups';
import {language, tr, trMessage} from '../app/l10n';
import {holdBack} from '../app/back-hold';
import {back, navigate, page} from '../app/nav';
import {tv} from '../app/tv';
import {
  channelOrder,
  feedLength,
  syncFollowToYoutube,
} from '../app/preferences';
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
  ChipMenu,
  Avatar,
  Button,
  Chips,
  TextMenu,
  display,
  Icon,
  LineMenuItem,
  LIST,
  Modal,
  Notice,
  Pressable,
  SearchField,
  SideRail,
  smoothWheel,
  space,
  type,
  VideoGrid,
  HeadingLine,
  PageHeading,
  SkeletonGrid,
  displayWeight,
} from '../ui';
import {pressScale} from '../ui/press-scale';
import {SideScroll} from '../ui/SideScroll';
import {sideScrolled} from '../app/wheel-back';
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
  return (
    <ChipMenu label={tr('More')} icon="dotsThreeVertical" iconOnly>
      <If when={props.browser}>
        <LineMenuItem
          icon="arrowSquareOut"
          label={tr('Open in browser')}
          onSelect={() => openInBrowser(props.channel.id)}
        />
      </If>
      <RecommendItem id={props.channel.id} name={props.channel.name} />
      <LineMenuItem
        icon={blocked() ? 'user' : 'prohibit'}
        fill={!blocked()}
        label={
          blocked() ? tr('Unblock this channel') : tr('Block this channel')
        }
        onSelect={() =>
          blocked()
            ? unblock(props.channel.id)
            : block(props.channel.id, props.channel.name)
        }
      />
      <LineMenuItem
        icon="medal"
        label={tr('Join as a member on YouTube in your browser')}
        onSelect={() =>
          void openUrl(
            `https://www.youtube.com/channel/${props.channel.id}/join`,
          )
        }
      />
    </ChipMenu>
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
  const picking = signal(false);
  const toggle = () => {
    // Also on YouTube when signed in and the setting is on
    // (`AppController.toggleFollow`).
    const youtube = account().canAct && syncFollowToYoutube();
    if (isFollowing(props.channel.id)) {
      unfollow(props.channel.id);
      if (youtube) void setSubscribed(props.channel.id, false);
      say(
        youtube
          ? tr('Unfollowed and unsubscribed on YouTube')
          : tr('Unfollowed'),
      );
    } else {
      follow(props.channel);
      if (youtube) void setSubscribed(props.channel.id, true);
      say(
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
        variant={isFollowing(props.channel.id) ? 'tonal' : 'primary'}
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
    </View>
  );
}

/** Opens [channel]'s page. */
export function openChannel(channel: ChannelSummary): void {
  navigate({name: 'channel', channel});
}

/** The tabs of a channel page in the Flutter app's order (`ChannelTab`)
 * with their names. */
const TAB_LABELS = {
  videos: 'Videos',
  shorts: 'Shorts',
  live: 'Live',
  releases: 'Releases',
  playlists: 'Playlist',
  podcasts: 'Podcasts',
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

/** The search field beside the tabs: its width in points, and the most of
 * the window it takes. */
const SEARCH_WIDTH = 240;
const SEARCH_SHARE = 0.4;

/** The height of a phone's row of tabs (`_PinnedRow`). */
const PHONE_TABS = 52;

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
  // Back clears the search before it leaves the channel.
  cleanup(
    holdBack(() => {
      const shown = page();
      if (shown.name !== 'channel' || shown.channel.id !== id) return false;
      // Comments over the posts close first.
      if (commentsFor() && !sideBySide()) {
        commentsFor.set(null);
        return true;
      }
      if (query() === null) return false;
      typed.set('');
      search('', null);
      return true;
    }),
  );
  const load = (continuation: string | null) => {
    const q = query();
    const asked = q === null ? tab() : (within() ?? 'search');
    const order = sort() === LATEST || q !== null ? null : sort();
    return YouTube.channel(
      id,
      untracked(known).name,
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
      untracked(known).name,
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
  const narrow = () => width() > 0 && width() < grown(NARROW_HEADER, 2);
  /** With large text a phone's name takes a row of its own. */
  const nameAlone = () => narrow() && textGrowth() > 1.3;
  const pick = (t: ChannelTab) => {
    // The tab shown, pressed again, goes to its top.
    if (t === tab()) return void toTop();
    tick();
    pickTab(t);
  };
  const tabButton = (t: () => ChannelTab) => (
    <Button
      label={tr(TAB_LABELS[t()])}
      variant={t() === tab() ? 'chosen' : 'chip'}
      active={t() === tab()}
      onPress={() => pick(t())}
    />
  );
  /** A phone's tabs, one row from edge to edge; the row pinned at the top
   * goes on where the one in the page was. */
  let tabsMoved = 0;
  let tabsRow: ScrollRef | undefined;
  const tabRow = (own: boolean) => (
    <Scroll
      ref={(view: ScrollRef) => {
        if (own) tabsRow = view;
      }}
      horizontal
      scrollbar={false}
      contentOffset={{x: tabsMoved}}
      class="bg-background"
      style={{height: PHONE_TABS}}
      contentStyle={{paddingHorizontal: space.xl}}
      onScroll={e => {
        sideScrolled();
        tabsMoved = e.offset.x;
      }}
    >
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          height: PHONE_TABS,
          gap: space.sm,
        }}
      >
        <Each of={shownTabs()}>{tabButton}</Each>
      </View>
    </Scroll>
  );
  effect(() => {
    if (!pinned()) tabsRow?.scrollTo({x: tabsMoved, animated: false});
  });
  const lengthMenu = () => (
    <If when={byLength()}>
      <TextMenu
        label={tr('Duration')}
        icon="timer"
        items={DURATIONS.map(d => ({value: d.value, title: tr(d.label)}))}
        value={length()}
        onChange={v => length.set(v)}
      />
    </If>
  );
  /** A TV's tabs and orders in one line, so the videos start higher. */
  const tvRow = () => (
    <Scroll horizontal scrollbar={false} onScroll={sideScrolled}>
      <View style={{flexDirection: 'row', gap: space.sm}}>
        <Each of={shownTabs()}>{tabButton}</Each>
        <If when={sorts().length > 1}>
          <View style={{width: space.sm}} />
          <Each of={sorts()}>
            {s => (
              <Button
                label={tr(s())}
                variant={s() === sort() ? 'chosen' : 'chip'}
                active={s() === sort()}
                onPress={() => pickSort(s())}
              />
            )}
          </Each>
          {lengthMenu()}
        </If>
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
          lineHeight: narrow() ? 28 : 32,
          fontWeight: displayWeight('700'),
          numberOfLines: nameAlone() ? 3 : narrow() ? 2 : 1,
        }}
      >
        {text()}
      </Text>
    );
    const names = () => (
      <View style={{flex: nameAlone() ? undefined : 1, gap: 2}}>
        <If
          when={known().name}
          else={nameText(
            () => tr('YouTube channels'),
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
          style={{fontSize: type.body, lineHeight: 20, numberOfLines: 1}}
        >
          {known().subscribers
            ? tr('{0} subscribers', known().subscribers)
            : tr('YouTube channels')}
        </Text>
      </View>
    );
    const searched = (q: string) => (
      <Chips<ChannelTab | null>
        items={[null, ...shownTabs()]}
        label={t => (t ? tr(TAB_LABELS[t]) : tr('All'))}
        selected={t => t === within()}
        onPick={t => search(q, t)}
        leading={
          <Text
            class="text-foreground"
            style={{fontSize: type.title, lineHeight: 24, fontWeight: '600'}}
          >
            {tr('Search "{0}"', q)}
          </Text>
        }
      />
    );
    const field = () => (
      <SearchField
        value={typed()}
        placeholder={
          (query() ? within() : tab()) === 'posts'
            ? tr("Search this channel's posts")
            : tr('Search videos in this channel')
        }
        onChange={text => {
          typed.set(text);
          if (!text) search('', null);
        }}
        onSubmit={text =>
          search(text, !query() && tab() === 'posts' ? 'posts' : within())
        }
      />
    );
    const backButton = () => (
      <Button
        label={tr('Back')}
        icon="arrowLeft"
        iconOnly
        variant="ghost"
        onPress={() => back()}
      />
    );
    return (
      <View onLayout={e => width.set(e.bounds.size.width)}>
        <View
          style={{
            paddingTop: space.sm,
            paddingBottom: space.lg,
            // The arrow's ink, not its button, stands at the page's edge.
            marginStart: -space.sm,
          }}
        >
          <If
            when={narrow()}
            else={
              <View style={{flexDirection: 'row', alignItems: 'center'}}>
                {backButton()}
                <View style={{marginStart: space.sm, marginEnd: space.lg}}>
                  <Avatar channel={known()} size={AVATAR} />
                </View>
                {names()}
                <View style={{marginHorizontal: space.sm}}>
                  <FollowButton channel={known()} groups />
                </View>
                <Button
                  label={tr('Open in browser')}
                  icon="arrowSquareOut"
                  iconOnly
                  variant="ghost"
                  onPress={() => openInBrowser(id)}
                />
                <ChannelMenu channel={known()} />
              </View>
            }
          >
            <View style={{flexDirection: 'row', alignItems: 'center'}}>
              {backButton()}
              <View style={{marginStart: space.xs, marginEnd: space.md}}>
                <Avatar channel={known()} size={AVATAR_NARROW} />
              </View>
              <If when={!nameAlone()} else={<View style={{flex: 1}} />}>
                {names()}
              </If>
              <ChannelMenu channel={known()} browser />
            </View>
            <If when={nameAlone()}>
              <View style={{paddingStart: space.sm, paddingTop: space.sm}}>
                {names()}
              </View>
            </If>
            <View style={{paddingStart: space.sm, paddingTop: space.sm}}>
              <FollowButton channel={known()} groups />
            </View>
          </If>
        </View>
        <If
          when={isPhone() && query() === null}
          else={
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.md,
                paddingBottom: space.lg,
              }}
            >
              <View style={{flex: 1, minWidth: 0}}>
                <If
                  when={query()}
                  else={
                    tv() ? (
                      tvRow()
                    ) : (
                      <Chips
                        items={shownTabs()}
                        label={t => tr(TAB_LABELS[t])}
                        selected={t => t === tab()}
                        onPick={pick}
                      />
                    )
                  }
                >
                  {q => searched(q())}
                </If>
              </View>
              <View
                style={{
                  width: Math.min(
                    SEARCH_WIDTH,
                    windowSize().width * SEARCH_SHARE,
                  ),
                }}
              >
                {field()}
              </View>
            </View>
          }
        >
          <View
            style={{marginHorizontal: -space.xl}}
            onLayout={e => tabsAt.set(e.bounds.origin.y)}
          >
            {tabRow(true)}
          </View>
          <View style={{paddingTop: space.xs, paddingBottom: space.md}}>
            {field()}
          </View>
        </If>
        <If when={!tv() && sorts().length > 1}>
          <View style={{paddingBottom: space.lg}}>
            <Chips
              items={sorts()}
              label={s => tr(s)}
              selected={s => s === sort()}
              onPick={pickSort}
              trailing={lengthMenu()}
            />
          </View>
        </If>
        <If when={ordered() && loading() && shown().length === 0 && read() > 0}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, paddingBottom: space.lg}}
          >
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
          icon="magnifyingGlassMinus"
          title={tr('No community posts found')}
          detail={tr('Only recent posts were searched. Try other keywords.')}
        />
      ) : (
        <Notice
          icon="magnifyingGlassMinus"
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
        {/* Kept under the comments: its pages and its place stay. */}
        <View
          style={{
            flex: 1,
            visibility: commentsFor() && !sideBySide() ? 'hidden' : 'visible',
          }}
        >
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
            failure={why => tr("Couldn't load community posts: {0}", why)}
          />
        </View>
        <If when={commentsFor()}>
          {post => (
            <View
              class={sideBySide() ? 'border-l border-border' : ''}
              style={
                sideBySide()
                  ? {width: COMMENTS_PANEL}
                  : {
                      position: 'absolute',
                      top: 0,
                      right: 0,
                      bottom: 0,
                      left: 0,
                    }
              }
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
          style={{position: 'absolute', left: 0, right: 0, top: 0}}
        >
          {tabRow(false)}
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
/** The subscription group shown, or none for every channel; kept, as the
 * channel picked is, when the page is built again. */
const groupId = signal<number | undefined>(undefined);
/** The channel the feed is narrowed to. */
const narrowed = signal<ChannelSummary | null>(null);

/** A channel in search results (`ChannelResultTile`): its picture, name,
 * handle and subscribers, and Follow. On a phone the name has two lines and
 * Following is a tick, or the button would leave the name no room. */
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
  const room = () => (isPhone() ? space.md : space.lg);
  const press = pressScale();
  return (
    <View
      class={`bg-panel border border-border rounded-(--radius-lg) ${press.class()}`}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: room(),
        paddingHorizontal: room(),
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
        onPressDown={press.down}
        onPressUp={press.up}
        style={{
          flex: 1,
          flexDirection: 'row',
          alignItems: 'center',
          gap: room(),
        }}
      >
        <Avatar channel={channel()} size={isPhone() ? 48 : 60} />
        <View style={{flex: 1, gap: 2}}>
          <Text
            class="text-foreground"
            style={{
              fontSize: type.title,
              fontWeight: '600',
              numberOfLines: isPhone() ? 2 : 1,
            }}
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
          <If when={props.result.age}>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption, numberOfLines: isPhone() ? 1 : 2}}
            >
              {props.result.age ?? ''}
            </Text>
          </If>
        </View>
      </Pressable>
      <FollowButton
        channel={channel()}
        groups={!isPhone()}
        compact={isPhone()}
      />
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
      tip={props.label}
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
              end: 0,
              top: 0,
              width: 10,
              height: 10,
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
          lineHeight: 17,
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
          <SideScroll style={{flex: 1}}>
            <View style={{flexDirection: 'row'}}>{items}</View>
          </SideScroll>
          {showAll}
        </View>
      }
    >
      <View style={{flex: 1}}>
        <Scroll
          smoothWheel={smoothWheel()}
          style={{flex: 1, paddingTop: space.sm, paddingHorizontal: 6}}
        >
          {items}
        </Scroll>
        <View
          class="bg-border"
          style={{height: 1, marginHorizontal: space.lg}}
        />
        <View
          style={{
            height: 88,
            justifyContent: 'center',
            paddingHorizontal: 6,
          }}
        >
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
      filled
      title={tr('Show all {0}', props.channels.length)}
      onClose={props.onClose}
    >
      <SearchField
        value={query()}
        placeholder={tr('Search {0} followed channels', props.channels.length)}
        iconSize={18}
        autoFocus
        onChange={v => query.set(v)}
      />
      <View style={LIST}>
        <If
          when={matches().length > 0}
          else={
            <Notice
              icon="magnifyingGlassMinus"
              title={tr('No matching channels')}
            />
          }
        >
          <List
            smoothWheel={smoothWheel()}
            each={matches()}
            keyExtractor={(c: ChannelSummary) => c.id}
            estimatedItemSize={52}
            style={{flex: 1}}
          >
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
          </List>
        </If>
      </View>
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
    void untracked(openFeed);
  });
  const width = signal(0);
  const listing = signal(false);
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
  /** A refresh the user asked for. The notice of a failure stands under the
   * videos, out of sight, so with any shown it is said too. */
  const refresh = async () => {
    await refreshFeed();
    const error = untracked(feedError);
    if (error && untracked(videos).length > 0)
      say(tr("Couldn't load: {0}", trMessage(error)), {
        label: tr('Retry'),
        run: () => void refresh(),
      });
  };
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
      style={{
        paddingTop: tv() ? 0 : space.sm,
        paddingBottom: space.sm,
        gap: tv() ? space.sm : space.lg,
      }}
    >
      <HeadingLine gap={space.sm}>
        <PageHeading
          title={tr('Subscriptions')}
          subtitle={tr(
            '{0} channels · Saved on this device only',
            follows().length,
          )}
        />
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
          disabled={feedLoading()}
          onPress={() => void refresh()}
        />
      </HeadingLine>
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
  // Made once: with the column shown or folded away it is the same list,
  // which made anew would be asked for again.
  const page = (
    <VideoGrid
      videos={videos()}
      onOpen={props.onOpen}
      onRefresh={() => void refresh()}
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
            failed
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
            // A TV has no file picker.
            action={
              tv()
                ? undefined
                : {
                    label: tr('Import from file'),
                    icon: 'downloadSimple',
                    onPress: () => void importFollows().then(s => s && say(s)),
                  }
            }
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
        <If when={wide()} else={page}>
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
            {page}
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
