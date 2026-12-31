import {PictureWarmth} from '../ui/PictureWarmth';
import {translatedTitle} from '../app/titles';
import {
  cleanup,
  fontScale,
  Image,
  type JSX,
  List,
  openUrl,
  signal,
  Text,
  View,
} from 'nsh';
import {isPhone} from '../app/form';
import {scrollKeys} from '../app/page-scroll';
import {Account, ListOrder, YouTube, type VideoSummary} from 'lumtub-native';
import {
  account,
  canReorder,
  ensureYoutubePlaylists,
  isAccountPlaylist,
  loadYoutubePlaylists,
  pushPlaylistOrder,
  uploadPlaylist,
  youtubePlaylists,
  youtubePlaylistsLoading,
} from '../app/account';
import {orderPlaylists, orderVideos} from '../app/list-order';
import {language, tr, trn} from '../app/l10n';
import {tv, TV} from '../app/tv';
import {back, navigate} from '../app/nav';
import {openList} from '../app/queue';
import {
  add,
  arrangeLists,
  arrangeVideos,
  clear,
  contains,
  create,
  deleteList,
  FAVORITES,
  playlist,
  playlists,
  REMOTE,
  remove,
  rename,
  toggle,
  WATCH_LATER,
  type Playlist,
} from '../app/playlists';
import {
  PLAYLIST_ORDERS,
  playlistOrder,
  reversedPlaylists,
  useChoice,
  useReversed,
  useVideoOrder,
  VIDEO_ORDERS,
  videoOrders,
} from '../app/preferences';
import {say} from '../app/say';
import {watched} from '../app/progress';
import {watchDuration} from './watch-stats';
import {Feed} from './feed';
import {SettingRow} from './setting-tiles';
import {
  Arrange,
  BackHeading,
  Button,
  confirm,
  Icon,
  type IconName,
  Modal,
  minCardWidth,
  Notice,
  Pressable,
  Prompt,
  SortMenu,
  Spinner,
  space,
  tint,
  type,
  VideoGrid,
  videoLayout,
  HeadingLine,
  PageHeading,
  smoothWheel,
  displayWeight,
} from '../ui';
import {measuredWidth} from '../ui/measured-width';

/** About how tall a row of playlists is before it is measured, in points: a list
 * takes an unmeasured row for 50 and builds too many of them. */
const ROW_ESTIMATE = 230;

/** The gap between playlist cards, as the video grid's; they are as narrow
 * as its cards may get. */
const GAP = 16;

/** A list's name as shown: Favorites and Watch later in the language shown. */
export function listName(list: Playlist): string {
  if (list.id === FAVORITES) return tr('Favorites');
  if (list.id === WATCH_LATER) return tr('Watch later');
  return list.name;
}

function listIcon(list: Playlist): IconName {
  if (list.id === FAVORITES) return 'heart';
  if (list.id === WATCH_LATER) return 'clock';
  return 'playlist';
}

/** What an empty list draws and says (`_PlaylistPage`). */
function emptyIcon(list: Playlist): IconName {
  return list.id === FAVORITES || list.id === WATCH_LATER
    ? listIcon(list)
    : 'listPlus';
}

function emptyTitle(list: Playlist): string {
  if (list.id === FAVORITES) return tr('No favorite videos yet');
  if (list.id === WATCH_LATER) return tr('Watch later is empty');
  return tr('This playlist is empty');
}

/** The video a new playlist is being named for (`showAddToPlaylist`). */
const naming = signal<VideoSummary | null>(null);

/** The video a playlist is being picked for. */
const choosing = signal<VideoSummary | null>(null);

/** Opens the user's playlists to put [video] in one ([AddToPlaylistHost]
 * shows them). */
export function openAddToPlaylist(video: VideoSummary): void {
  choosing.set(video);
}

/** The user's own lists in the order chosen (`orderedPlaylists`). */
function ownLists(): Playlist[] {
  return orderPlaylists(playlists().slice(2), playlistOrder());
}

function addTo(list: Playlist, video: VideoSummary): void {
  const held = contains(list.id, video.id);
  if (!held) add(list.id, video);
  say(
    held
      ? tr('This video is already in "{0}"', list.name)
      : tr('Added to "{0}"', list.name),
  );
}

/** Flips [video] in Favorites and says so. */
export function favorite(video: VideoSummary): void {
  const added = !contains(FAVORITES, video.id);
  toggle(FAVORITES, video);
  say(added ? tr('Favorited') : tr('Removed from favorites'));
}

/** The dialogs of [openAddToPlaylist] (`showAddToPlaylist`): the lists to
 * pick, and the name of a new one. The app holds them once. */
export function AddToPlaylistHost() {
  const close = () => choosing.set(null);
  return (
    <>
      <Modal
        open={choosing() !== null}
        title={tr('Add to playlist')}
        onClose={close}
      >
        <Each of={ownLists()} key={(l: Playlist) => l.id}>
          {list => (
            <SettingRow
              icon="playlist"
              title={list().name}
              subtitle={trn(list().items.length, '{0} video', '{0} videos')}
              onPress={() => {
                const video = choosing();
                const picked = list();
                close();
                if (video) addTo(picked, video);
              }}
            />
          )}
        </Each>
        <SettingRow
          icon="plus"
          title={tr('New playlist')}
          onPress={() => {
            naming.set(choosing());
            close();
          }}
        />
      </Modal>
      <If when={naming()}>
        {video => (
          <Prompt
            title={tr('New playlist')}
            label={tr('Playlist name')}
            confirm={tr('Create')}
            onDone={name => {
              // Gone once the dialog closes.
              const picked = video();
              naming.set(null);
              const list = name === undefined ? undefined : create(name);
              if (list) addTo(list, picked);
            }}
          />
        )}
      </If>
    </>
  );
}

/** The widest the shaded column over a list's picture is, in points. */
const SIDE_SHADE = 96;

/** The Playlist page (lib/ui/pages/library_pages.dart `PlaylistsPage`):
 * Favorites, Watch later and the user's own lists as cards, and New. */
export function PlaylistsPage() {
  const naming = signal(false);
  const {width, measure} = measuredWidth('playlists');
  const arranging = signal(false);
  /** Favorites and Watch later, then the user's own in the order chosen. */
  const ordered = () => {
    const all = playlists();
    return [...all.slice(0, 2), ...ownLists()];
  };
  const columns = () =>
    Math.max(
      1,
      Math.floor(
        (width() + GAP) / ((tv() ? TV.cardWidth : minCardWidth()) + GAP),
      ),
    );
  const cardWidth = () => (width() - GAP * (columns() - 1)) / columns();
  const rows = () => {
    const out: Playlist[][] = [];
    const all = ordered();
    for (let i = 0; i < all.length; i += columns())
      out.push(all.slice(i, i + columns()));
    return out;
  };
  const header = (
    <HeadingLine alone>
      <PageHeading
        title={tr('Playlist')}
        subtitle={tr('Saved on this device only')}
        minWidth={200}
      />
      <If when={playlists().length > 3}>
        <SortMenu
          label={tr('Playlist order')}
          orders={PLAYLIST_ORDERS}
          value={playlistOrder()}
          onChange={order => useChoice(playlistOrder, PLAYLIST_ORDERS, order)}
          onArrange={() => arranging.set(true)}
        />
      </If>
      <Button
        label={tr('New')}
        icon="plus"
        variant="primary"
        onPress={() => naming.set(true)}
      />
    </HeadingLine>
  );
  return (
    <View
      style={{flex: 1}}
      onLayout={e => measure(Math.max(0, e.bounds.size.width - space.xl * 2))}
    >
      <List
        smoothWheel={smoothWheel()}
        {...scrollKeys()}
        each={width() > 0 ? rows() : []}
        keyExtractor={row => row.map(l => l.id).join()}
        estimatedItemSize={ROW_ESTIMATE}
        header={header}
        footer={
          <>
            <If when={playlists().length <= 2}>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.body, paddingTop: space.md}}
              >
                {tr(
                  'Right-click any video to add it to favorites or a playlist.',
                )}
              </Text>
            </If>
            <If when={account().webSignedIn}>
              <YouTubeAccountLists width={cardWidth()} />
            </If>
          </>
        }
        style={{flex: 1}}
        contentClass="px-6 pb-6"
      >
        {row => (
          <View
            style={{flexDirection: 'row', gap: GAP, paddingBottom: space.lg}}
          >
            <Each of={row()} key={(l: Playlist) => l.id}>
              {list => <PlaylistCard list={list()} width={cardWidth()} />}
            </Each>
          </View>
        )}
      </List>
      <If when={naming()}>
        <Prompt
          title={tr('New playlist')}
          label={tr('Playlist name')}
          confirm={tr('Create')}
          onDone={name => {
            naming.set(false);
            if (name !== undefined) create(name);
          }}
        />
      </If>
      <If when={arranging()}>
        <Arrange
          title={tr('Arrange playlists')}
          items={ordered().slice(2)}
          keyOf={list => list.id}
          labelOf={list => list.name}
          detailOf={list => trn(list.items.length, '{0} video', '{0} videos')}
          onDone={order => {
            arranging.set(false);
            if (!order) return;
            arrangeLists(order.map(l => l.id));
            useChoice(playlistOrder, PLAYLIST_ORDERS, 'manual');
          }}
        />
      </If>
    </View>
  );
}

interface AccountList {
  id: string;
  title: string;
  /** Unknown for Watch later and Liked videos. */
  count?: number;
  icon: IconName;
  thumbnail?: string;
}

/** The account's own playlists on YouTube: Watch later, Liked videos and
 * the saved ones (lib/ui/pages/library_pages.dart `_youtubePlaylists`). */
function YouTubeAccountLists(props: {width: number}) {
  ensureYoutubePlaylists();
  const lists = (): AccountList[] => [
    {id: 'WL', title: tr('Watch later'), icon: 'clock' as const},
    {
      id: 'LL',
      title: tr('Liked videos'),
      icon: 'thumbsUp' as const,
    },
    ...youtubePlaylists().map(l => ({
      ...l,
      // 0 is a count YouTube did not say.
      count: l.count || undefined,
      icon: 'monitorPlay' as const,
    })),
  ];
  return (
    <View style={{gap: space.md, paddingTop: space.lg}}>
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}>
        <View style={{flex: 1, gap: 2}}>
          <Text
            role="header"
            class="text-foreground font-display"
            style={{fontSize: type.title, fontWeight: displayWeight('700')}}
          >
            {tr('YouTube account')}
          </Text>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr('Playlists saved on YouTube')}
          </Text>
        </View>
        <If
          when={!youtubePlaylistsLoading()}
          else={<Spinner label={tr('Loading…')} />}
        >
          <Button
            label={tr('Refresh')}
            icon="arrowsClockwise"
            variant="ghost"
            onPress={() => void loadYoutubePlaylists()}
          />
        </If>
      </View>
      <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: GAP}}>
        <Each of={lists()} key={(l: AccountList) => l.id}>
          {list => (
            <ListCard
              name={list().title}
              count={list().count}
              icon={list().icon}
              thumbnail={list().thumbnail}
              width={props.width}
              onOpen={() =>
                navigate({
                  name: 'youtubePlaylist',
                  playlist: remoteSummary(
                    list().id,
                    list().title,
                    list().count,
                  ),
                })
              }
            />
          )}
        </Each>
      </View>
    </View>
  );
}

/** The row that opens the account's playlist [id]. */
function remoteSummary(
  id: string,
  title: string,
  count?: number,
): VideoSummary {
  return {
    id,
    kind: 'playlist',
    title,
    channel: '',
    channelId: '',
    live: false,
    members: false,
    length: '',
    count: count ? String(count) : '',
    thumbnail: '',
  };
}

function PlaylistCard(props: {list: Playlist; width: number}) {
  return (
    <ListCard
      name={listName(props.list)}
      count={props.list.items.length}
      icon={listIcon(props.list)}
      thumbnail={props.list.items[0]?.thumbnail}
      width={props.width}
      onOpen={() => navigate({name: 'playlist', id: props.list.id})}
    />
  );
}

/** A list's card (`_PlaylistCard`): its picture or icon with a shaded
 * column on the right that holds the list's icon and count, then its name
 * and number of videos, in a frame. */
function ListCard(props: {
  name: string;
  count?: number;
  icon: IconName;
  thumbnail?: string;
  width: number;
  onOpen: () => void;
}) {
  /** The picture's width inside the frame's 1-point line. */
  const inner = () => Math.max(0, props.width - 2);
  const shade = () => Math.min(SIDE_SHADE, inner() * 0.4);
  return (
    <Pressable
      look="card"
      accessibilityLabel={
        props.count === undefined
          ? props.name
          : `${props.name}, ${trn(props.count, '{0} video', '{0} videos')}`
      }
      onPress={props.onOpen}
      style={{width: props.width}}
    >
      <View
        class="bg-panel border border-border rounded-(--radius-lg)"
        style={{overflow: 'hidden'}}
      >
        <View
          class="bg-raised rounded-(--radius-thumbnail)"
          style={{
            width: inner(),
            height: (inner() * 9) / 16,
            overflow: 'hidden',
            alignItems: 'center',
            justifyContent: 'center',
          }}
        >
          <If
            when={props.thumbnail}
            else={
              <View style={{marginEnd: shade()}}>
                <Icon name={props.icon} size={40} tone="muted-foreground" />
              </View>
            }
          >
            {src => (
              <Image
                src={src()}
                accessible={false}
                style={{width: '100%', height: '100%', objectFit: 'cover'}}
              />
            )}
          </If>
          <PictureWarmth />
          <View
            style={{
              position: 'absolute',
              right: 0,
              top: 0,
              bottom: 0,
              width: shade(),
              alignItems: 'center',
              justifyContent: 'center',
              gap: space.xs,
              backgroundColor: tint('video', 0.62),
            }}
          >
            <Icon
              name={props.icon}
              size={24}
              fill={props.icon !== 'playlist'}
              tone="on-video"
            />
            <Text
              style={{
                color: tint('on-video'),
                fontSize: type.body,
                fontWeight: '600',
              }}
            >
              {props.count === undefined ? '' : String(props.count)}
            </Text>
          </View>
        </View>
        <View
          style={{
            height: 76,
            paddingHorizontal: space.md,
            paddingVertical: space.sm,
            justifyContent: 'space-between',
          }}
        >
          <Text
            class="text-foreground"
            style={{fontSize: type.body, fontWeight: '600', numberOfLines: 2}}
          >
            {props.name}
          </Text>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {props.count === undefined
              ? ''
              : trn(props.count, '{0} video', '{0} videos')}
          </Text>
        </View>
      </View>
    </Pressable>
  );
}

/** How long the videos run and what is left to watch (`playlistLength`),
 * [partial] when more are still to load; empty when no length is known. */
function lengthText(videos: VideoSummary[], partial = false): string {
  const found = ListOrder.length(
    videos.map(v => v.seconds ?? 0),
    videos.map(v => watched(v.id) ?? 0),
    partial,
  );
  if (!found) return '';
  const total = found.unknown
    ? tr('At least {0}', watchDuration(found.total))
    : tr('{0} in total', watchDuration(found.total));
  if (found.left === found.total) return total;
  return found.left === 0
    ? tr('{0} · all watched', total)
    : tr('{0} · {1} left', total, watchDuration(found.left));
}

/** One list's videos, newest first, each with Remove; the user's own lists
 * can be renamed and deleted. */
export function PlaylistView(props: {
  id: string;
  onOpen: (video: VideoSummary) => void;
}) {
  const list = () => playlist(props.id);
  const renaming = signal(false);
  const arranging = signal(false);
  const reversed = () => reversedPlaylists().includes(props.id);
  /** The list's videos as shown: in the order chosen, last to first when
   * turned around (`playlistView`). */
  const shown = (l: Playlist) => {
    const ordered = orderVideos(l.items, videoOrders()[props.id] ?? 'added');
    return reversed() ? [...ordered].reverse() : ordered;
  };
  // A copy of one of the account's playlists takes an arranged order only
  // when it can be sent to YouTube; the next sync would undo it otherwise.
  const remote = () =>
    props.id.startsWith(REMOTE) ? props.id.slice(REMOTE.length) : undefined;
  const arrangeable = () => {
    const id = remote();
    return id === undefined || canReorder(id);
  };
  const own = () => props.id !== FAVORITES && props.id !== WATCH_LATER;
  const drop = async (l: Playlist) => {
    const sure = await confirm(
      tr('Delete "{0}"?', l.name),
      tr(
        'Only deletes this playlist. Videos and watch history are not affected.',
      ),
      tr('Delete'),
    );
    if (sure) {
      deleteList(props.id);
      back();
    }
  };
  const clearLater = async () => {
    const sure = await confirm(
      tr('Clear Watch later?'),
      tr(
        'Only this list is cleared; videos and watch history are not affected.',
      ),
      tr('Clear all'),
    );
    if (sure) clear(WATCH_LATER);
  };
  const upload = async (l: Playlist) => {
    const sure = await confirm(
      tr('Upload to YouTube'),
      tr(
        'This makes a new private playlist “{0}” in your YouTube account with these {1} videos, in the order shown. The list here stays as it is.',
        listName(l),
        l.items.length,
      ),
      tr('Upload'),
      false,
    );
    if (sure) void uploadPlaylist(listName(l), shown(l));
  };
  /** Plays the list as shown, from [start] or its first video. */
  const play = (l: Playlist, start?: VideoSummary) =>
    openList({id: props.id, title: listName(l), items: shown(l)}, start);
  const header = (l: Playlist): JSX.Element => (
    <BackHeading
      title={listName(l)}
      about={
        remote() === undefined
          ? tr('{0} videos · Saved on this device only', l.items.length)
          : tr(
              '{0} videos · From your YouTube account, updated on sync',
              l.items.length,
            )
      }
      note={lengthText(l.items)}
    >
      <If when={l.items.length > 1}>
        <SortMenu
          label={tr('Video order')}
          orders={VIDEO_ORDERS}
          value={videoOrders()[props.id] ?? 'added'}
          onChange={order => useVideoOrder(props.id, order)}
          reversed={reversed()}
          onReverse={back => useReversed(props.id, back)}
          onArrange={arrangeable() ? () => arranging.set(true) : undefined}
        />
      </If>
      <Button
        label={tr('Play all')}
        icon="playFill"
        variant="primary"
        disabled={l.items.length === 0}
        onPress={() => play(l)}
      />
      <If when={props.id === WATCH_LATER && l.items.length > 0}>
        <Button
          label={tr('Clear all')}
          icon="trashSimple"
          variant="ghost"
          onPress={() => void clearLater()}
        />
      </If>
      <If
        when={
          !props.id.startsWith(REMOTE) && l.items.length > 0 && account().canAct
        }
      >
        <Button
          label={tr('Upload to YouTube')}
          icon="monitorArrowUp"
          iconOnly
          variant="ghost"
          onPress={() => void upload(l)}
        />
      </If>
      <If when={own()}>
        <Button
          label={tr('Rename')}
          icon="pencilSimple"
          iconOnly
          variant="ghost"
          onPress={() => renaming.set(true)}
        />
        <Button
          label={tr('Delete playlist')}
          icon="trash"
          iconOnly
          variant="ghost"
          onPress={() => void drop(l)}
        />
      </If>
    </BackHeading>
  );
  return (
    <If
      when={list()}
      else={
        <Notice
          icon="musicNotesMinus"
          title={tr('Playlist deleted')}
          action={{label: tr('Back'), onPress: () => back()}}
        />
      }
    >
      {l => (
        <>
          <If when={renaming()}>
            <Prompt
              title={tr('Rename playlist')}
              label={tr('Playlist name')}
              confirm={tr('Save')}
              initial={l().name}
              onDone={name => {
                renaming.set(false);
                if (name !== undefined) rename(props.id, name);
              }}
            />
          </If>
          <If
            when={l().items.length > 0}
            else={
              <View style={{flex: 1, paddingHorizontal: space.xl}}>
                {header(l())}
                <Notice
                  icon={emptyIcon(l())}
                  title={emptyTitle(l())}
                  detail={tr(
                    l().id === WATCH_LATER
                      ? 'Right-click any video and choose "Watch later", or use the button on the watch page, to keep videos here for later.'
                      : 'Right-click any video, or tap the button on the player page, to add it here.',
                  )}
                />
              </View>
            }
          >
            <VideoGrid
              videos={shown(l())}
              onOpen={video => play(l(), video)}
              onRemove={v => remove(props.id, v.id)}
              removeLabel={tr('Remove from this list')}
              header={header(l())}
            />
          </If>
          <If when={arranging()}>
            <Arrange
              title={tr('Arrange “{0}”', listName(l()))}
              items={shown(l())}
              keyOf={video => video.id}
              labelOf={video => video.title}
              detailOf={video => video.channel}
              onDone={order => {
                arranging.set(false);
                if (!order) return;
                arrangeVideos(props.id, order);
                useVideoOrder(props.id, 'added');
                useReversed(props.id, false);
                const id = remote();
                if (id !== undefined) void pushPlaylistOrder(id, order);
              }}
            />
          </If>
        </>
      )}
    </If>
  );
}

/** How often the count of videos read is shown anew while a playlist is
 * read whole, in milliseconds. */
const READ_POLL = 400;

/** A YouTube playlist or album (lib/ui/pages/youtube_playlist_page.dart):
 * its title, channel and videos, and Open in browser. */
export function YouTubePlaylistView(props: {
  playlist: VideoSummary;
  onOpen: (video: VideoSummary) => void;
}) {
  const headingTranslation = translatedTitle(() => props.playlist.title);
  const about = () =>
    [
      props.playlist.channel,
      props.playlist.count
        ? trn(props.playlist.count, '{0} video', '{0} videos')
        : '',
      tr('YouTube playlists'),
    ]
      .filter(part => part)
      .join(' · ');
  const listId = () => `yt:${props.playlist.id}`;
  const reversed = () => reversedPlaylists().includes(listId());
  const account = () => isAccountPlaylist(props.playlist.id);
  /** More of the list is still to load. */
  const partial = signal(false);
  /** The videos read so far to show the list last to first. */
  const read = signal(0);
  const kept = <P extends {continuation?: string | null}>(page: P) => {
    partial.set(!!page.continuation);
    return page;
  };
  const whole = async () => {
    read.set(0);
    const counting = setInterval(
      () => read.set(YouTube.playlistRead()),
      READ_POLL,
    );
    try {
      return await YouTube.playlistWhole(props.playlist.id, language());
    } finally {
      clearInterval(counting);
    }
  };
  const signedOut = (backwards: boolean) =>
    backwards ? whole() : YouTube.playlist(props.playlist.id, null, language());
  /** The account's read; a public list that reads empty or fails there is
   * read signed out. */
  const signedIn = async (backwards: boolean) => {
    let videos: VideoSummary[] = [];
    let failed: unknown;
    try {
      videos = await Account.playlistItems(props.playlist.id, language());
    } catch (e) {
      failed = e ?? '';
    }
    if (!videos.length) {
      try {
        return await signedOut(backwards);
      } catch {
        if (failed !== undefined) {
          throw failed;
        }
      }
    }
    return {videos, continuation: null};
  };
  const first = async () => {
    const backwards = reversed();
    partial.set(false);
    const page = account()
      ? await signedIn(backwards)
      : await signedOut(backwards);
    return backwards
      ? {...page, videos: [...page.videos].reverse()}
      : kept(page);
  };
  cleanup(() => YouTube.playlistStop());
  const play = (items: VideoSummary[], start?: VideoSummary) =>
    openList({id: listId(), title: props.playlist.title, items}, start);
  const header = (shown: () => VideoSummary[], loading: () => boolean) => (
    <>
      <BackHeading
        title={headingTranslation() || props.playlist.title}
        about={about()}
        note={lengthText(shown(), partial())}
      >
        <Button
          label={reversed() ? tr('Reversed') : tr('In order')}
          icon={reversed() ? 'sortDescending' : 'sortAscending'}
          variant="ghost"
          onPress={() => {
            YouTube.playlistStop();
            useReversed(listId(), !reversed());
          }}
        />
        <Button
          label={tr('Play all')}
          icon="playFill"
          variant="primary"
          disabled={shown().length === 0}
          onPress={() => play(shown())}
        />
        <Button
          label={tr('Open in browser')}
          icon="arrowSquareOut"
          iconOnly
          variant="ghost"
          onPress={() =>
            void openUrl(
              `https://www.youtube.com/playlist?list=${props.playlist.id}`,
            )
          }
        />
      </BackHeading>
      <If when={reversed() && loading() && !account()}>
        <Text
          role="status"
          class="text-muted-foreground"
          style={{fontSize: type.body, lineHeight: 20}}
        >
          {tr(
            'Reading the whole playlist to show it in reverse ({0} read so far)…',
            read(),
          )}
        </Text>
      </If>
    </>
  );
  return (
    <Feed
      key={`youtube-playlist:${props.playlist.id}:${reversed()}:${language()}`}
      first={first}
      next={(_, continuation) =>
        continuation
          ? YouTube.playlist(props.playlist.id, continuation, language()).then(
              kept,
            )
          : null
      }
      // A phone shows a playlist as numbered rows, unless large text leaves
      // a row's title too narrow.
      layout={
        isPhone() && videoLayout() === 'grid' && fontScale() <= 1.3
          ? 'list'
          : undefined
      }
      numberOf={(i, count) => (reversed() ? count - i : i + 1)}
      onOpen={(video, from) => play(from ?? [video], video)}
      header={header}
      failure={why => tr("Couldn't load playlist: {0}", why)}
      empty={
        <Notice icon="musicNotesMinus" title={tr('This playlist is empty')} />
      }
    />
  );
}
