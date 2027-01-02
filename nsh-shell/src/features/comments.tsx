import {
  computed,
  effect,
  cleanup,
  Image,
  type InputRef,
  type JSX,
  List,
  type ListRef,
  openUrl,
  resource,
  signal,
  untracked,
  Text,
  View,
} from 'nsh';
import {
  Church,
  CommentRatings,
  CommentSearch,
  YouTube,
  type CommentPage,
  type CommentRow,
} from 'lumtub-native';
import {account, postComment} from '../app/account';
import {language, tr, trMessage, trn} from '../app/l10n';
import {openLink} from '../app/links';
import {openChannel} from './channel';
import {
  Avatar,
  expanding,
  Reveal,
  Button,
  Chips,
  control,
  EmojiButton,
  Icon,
  ErrorBanner,
  LinkedText,
  Pressable,
  rests,
  SearchField,
  space,
  SkeletonRows,
  TextInput,
  tip,
  type,
  smoothWheel,
} from '../ui';
import {PictureWarmth} from '../ui/PictureWarmth';
import {EASE_POINTS, EXPAND} from '../app/motion';
import {escapeCloses} from '../ui/Modal';
import {RatingButtons} from './rating-buttons';
import {ImmersiveSwitch, Translatable} from './translatable';

/** About how tall a comment is before it is measured, in points: a list
 * takes an unmeasured row for 50 and builds too many of them. */
const ROW_ESTIMATE = 96;

/** The avatar's size beside a comment, in points. */
const AVATAR = 32;
/** A reply's avatar. */
const REPLY_AVATAR = 24;
/** The creator's picture on a hearted comment. */
const HEART_AVATAR = 22;
/** The most comments "Load all comments and search" reads (`loadAll`). */
const LOAD_ALL_MOST = 3000;
/** The most pages in a row that bring no comment and are still read on. */
const EMPTY_MOST = 5;
/** A line of a comment box, and the most it grows to before it scrolls. */
const COMPOSER_LINE = 24;
const COMPOSER_LINES = 6;
/** How long typing pauses before the search looks through the comments. */
const SEARCH_SETTLE_MS = 250;
/** The panel width from which the orders share the heading's line
 * (`CommentsView`). */
const HEADING_ROW_WIDTH = 520;

interface Creator {
  name: string;
  avatar?: string;
}

/** The comments under video [id], or under community post [id] with
 * [post] (lib/ui/comments_view.dart): popular or latest first, a page at a
 * time, each comment's replies under it on request. [header] goes above
 * them in the same scrolling list. */
export function Comments(props: {
  id: string;
  post?: boolean;
  header?: JSX.Element;
  /** The channel of the video or post, whose picture marks the comments it
   * liked. */
  creator?: Creator;
  /** Plays the video from a time a comment names; none for a post. */
  onSeek?: (seconds: number) => void;
  listRef?: (list: ListRef) => void;
  /** What the system covers of the list's end. */
  foot?: number;
}) {
  const newest = signal(false);
  const more = signal<CommentRow[]>([]);
  const continuation = signal<string | null>(null);
  const loadingMore = signal(false);
  const moreFailed = signal<unknown>(undefined);
  /** Comment search: open, the words typed, and whether every page is being read
   * for it. */
  const searching = signal(false);
  const query = signal('');
  /** [query] once typing paused. */
  const searched = signal('');
  let settle: ReturnType<typeof setTimeout> | undefined;
  const setQuery = (text: string) => {
    query.set(text);
    clearTimeout(settle);
    settle = setTimeout(() => searched.set(text), SEARCH_SETTLE_MS);
  };
  const loadingAll = signal(false);

  /** What the user wrote here, shown first until the list is loaded again;
   * declared before [first], whose load runs at once and empties it. */
  const own = signal<CommentRow[]>([]);
  /** By comment id: the list gives its cells to other comments as it
   * scrolls, so nothing of a comment is kept in a cell. */
  const threads = new Map<string, Thread>();
  const threadOf = (id: string) => {
    let thread = threads.get(id);
    if (!thread) threads.set(id, (thread = newThread()));
    return thread;
  };
  /** Pages in a row that brought nothing new. */
  let emptyPages = 0;
  const first = resource(
    () => `${props.id} ${newest()} ${language()}`,
    async (): Promise<CommentPage> => {
      more.set([]);
      own.set([]);
      moreFailed.set(undefined);
      threads.clear();
      const page = await (
        props.post ? CommentRatings.postPage : YouTube.comments
      )(props.id, newest(), language());
      continuation.set(page.continuation ?? null);
      emptyPages = 0;
      return page;
    },
  );
  const comments = computed(() => [
    ...own(),
    ...(first()?.comments ?? []),
    ...more(),
  ]);
  /** The replies loaded under each comment, which the search looks in. */
  const loaded = signal<ReadonlyMap<string, CommentRow[]>>(new Map());
  const keepReplies = (id: string, replies: CommentRow[]) =>
    untracked(() => loaded.set(new Map(loaded()).set(id, replies)));
  const shown = computed(() => {
    const all = comments();
    if (!searching() || !searched().trim()) return all;
    const found = new Set(CommentSearch.find(all, searched()));
    return all.filter((comment, at) => {
      if (found.has(at)) return true;
      const replies = loaded().get(comment.id);
      return replies && CommentSearch.find(replies, searched()).length > 0;
    });
  });
  // A post has a comment box only when the cookie sign-in brought one.
  const canWrite = () =>
    props.post
      ? account().webSignedIn && !!first()?.createParams
      : account().active;
  const publish = async (text: string): Promise<boolean> => {
    const posted = await postComment(
      props.id,
      text,
      undefined,
      first()?.createParams ?? undefined,
    );
    if (posted) own.set([ownComment(text), ...own()]);
    return posted;
  };

  /** The page being read, so a second ask waits for it. */
  let reading: Promise<void> | undefined;
  function loadMore(): Promise<void> {
    reading ??= readMore().finally(() => {
      reading = undefined;
    });
    return reading;
  }

  async function readMore() {
    const token = continuation();
    const asked = first();
    if (!token || loadingMore() || first.loading()) return;
    loadingMore.set(true);
    moreFailed.set(undefined);
    try {
      const page = await YouTube.moreComments(
        token,
        props.post === true,
        language(),
      );
      if (first() !== asked) return;
      const seen = new Set(comments().map(c => c.id));
      const fresh = page.comments.filter(c => !seen.has(c.id));
      more.set([...more(), ...fresh]);
      emptyPages = fresh.length > 0 ? 0 : emptyPages + 1;
      // Pages that only ever bring nothing would be read for ever.
      continuation.set(
        emptyPages < EMPTY_MOST ? (page.continuation ?? null) : null,
      );
    } catch (error) {
      moreFailed.set(error);
    } finally {
      loadingMore.set(false);
    }
  }

  /** Reads page after page, for the search to look through all of them, up
   * to [LOAD_ALL_MOST] comments or until it is stopped. */
  async function loadAll() {
    if (loadingAll()) return;
    const asked = first();
    loadingAll.set(true);
    try {
      while (
        loadingAll() &&
        first() === asked &&
        continuation() &&
        moreFailed() === undefined &&
        comments().length < LOAD_ALL_MOST
      ) {
        if (first.loading()) break;
        await loadMore();
      }
    } finally {
      loadingAll.set(false);
    }
  }
  cleanup(() => {
    clearTimeout(settle);
    loadingAll.set(false);
  });
  escapeCloses(searching, () => toggleSearch());
  const toggleSearch = () => {
    searching.set(!searching());
    if (!searching()) {
      clearTimeout(settle);
      query.set('');
      searched.set('');
      loadingAll.set(false);
    }
  };
  const searchBar = (
    <If when={searching()}>
      <View
        style={{
          gap: space.xs,
          paddingHorizontal: space.xl,
          paddingBottom: space.sm,
        }}
      >
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}
        >
          <View style={{flex: 1}}>
            <SearchField
              value={query()}
              placeholder={tr('Search comment text or authors')}
              onChange={setQuery}
              autoFocus
            />
          </View>
          <Button
            label={tr('Close search')}
            icon="x"
            iconOnly
            variant="ghost"
            size="sm"
            onPress={toggleSearch}
          />
        </View>
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            alignItems: 'center',
            justifyContent: 'space-between',
          }}
        >
          <Text
            role="status"
            class="text-muted-foreground"
            style={{fontSize: type.caption}}
          >
            {loadingAll()
              ? tr('Loading all comments… {0} so far', comments().length)
              : tr('Searching the {0} comments loaded', comments().length)}
          </Text>
          <If
            when={loadingAll()}
            else={
              <If when={continuation()}>
                <Button
                  label={tr('Load all comments and search')}
                  variant="ghost"
                  size="sm"
                  onPress={() => void loadAll()}
                />
              </If>
            }
          >
            <Button
              label={tr('Stop')}
              variant="ghost"
              size="sm"
              onPress={() => loadingAll.set(false)}
            />
          </If>
        </View>
      </View>
    </If>
  );
  const heading = () =>
    first()?.count ? tr('Comments · {0}', first()!.count) : tr('Comments');
  const composer = (
    <If when={canWrite()}>
      <View style={{paddingHorizontal: space.xl}}>
        <Composer
          hint={tr('Add a comment…')}
          onSubmit={publish}
          thanksFor={props.post ? undefined : props.id}
        />
      </View>
    </If>
  );
  /** Whether the panel holds the heading and its actions in one line. */
  const roomy = signal(false);
  const header = (
    <View onLayout={e => roomy.set(e.bounds.size.width >= HEADING_ROW_WIDTH)}>
      {props.header}
      <View
        style={{
          flexDirection: roomy() ? 'row' : 'column',
          alignItems: roomy() ? 'center' : 'flex-start',
          gap: space.sm,
          paddingHorizontal: space.xl,
          paddingTop: space.sm,
          paddingBottom: space.sm,
        }}
      >
        <Text
          class="text-foreground"
          role="header"
          style={{
            fontSize: type.title,
            fontWeight: '600',
            flex: roomy() ? 1 : undefined,
          }}
        >
          {heading()}
        </Text>
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            alignItems: 'center',
            gap: space.xs,
          }}
        >
          <ImmersiveSwitch />
          <Button
            label={tr('Search comments')}
            icon="magnifyingGlass"
            iconOnly
            variant="ghost"
            size="sm"
            active={searching()}
            onPress={toggleSearch}
          />
          <Chips
            segmented
            items={[false, true]}
            label={latest => tr(latest ? 'Latest' : 'Popular')}
            selected={latest => latest === newest()}
            onPick={latest => newest.set(latest)}
          />
        </View>
      </View>
      {searchBar}
      {composer}
    </View>
  );
  const footer = () => (
    <View style={{padding: space.lg, alignItems: 'center', gap: space.sm}}>
      <If when={first.loading() || loadingMore()}>
        <SkeletonRows rows={first.loading() ? 5 : 2} avatar={AVATAR} />
      </If>
      <If when={!first.loading() && first.error()}>
        <ErrorBanner
          text={tr("Couldn't load comments: {0}", trMessage(first.error()))}
          onRetry={() => first.refetch()}
        />
      </If>
      <If when={!first.loading() && !first.error() && comments().length === 0}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, textAlign: 'center'}}
        >
          {tr('No comments yet, or comments are turned off')}
        </Text>
      </If>
      <If when={comments().length > 0 && shown().length === 0 && !loadingAll()}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, textAlign: 'center'}}
        >
          {tr('No match in the comments loaded')}
        </Text>
      </If>
      <If
        when={
          continuation() &&
          !first.loading() &&
          !loadingMore() &&
          moreFailed() === undefined &&
          !(searching() && searched().trim() && shown().length === 0)
        }
      >
        <Button
          label={tr('Load more comments')}
          variant="ghost"
          size="sm"
          onPress={() => void loadMore()}
        />
      </If>
      <If when={!loadingMore() && moreFailed() !== undefined}>
        <ErrorBanner
          text={tr("Couldn't load more comments: {0}", trMessage(moreFailed()))}
          onRetry={loadMore}
        />
      </If>
    </View>
  );

  return (
    <List
      smoothWheel={smoothWheel()}
      ref={node => props.listRef?.(node)}
      each={shown()}
      keyExtractor={c => c.id}
      estimatedItemSize={ROW_ESTIMATE}
      header={header}
      footer={footer()}
      style={{flex: 1}}
      contentStyle={{paddingBottom: space.lg + (props.foot ?? 0)}}
    >
      {comment => (
        <CommentView
          comment={comment()}
          creator={props.creator}
          post={props.post === true}
          onReplies={keepReplies}
          threadOf={threadOf}
          video={canWrite() && !props.post ? props.id : undefined}
          onSeek={props.onSeek}
        />
      )}
    </List>
  );
}

/** What is typed in a comment box, and how sending it went. */
function newDraft() {
  return {
    text: signal(''),
    sending: signal(false),
    failedText: signal<string | null>(null),
  };
}

/** What a comment has open under it. */
function newThread() {
  return {
    open: signal(false),
    replying: signal(false),
    replies: signal<CommentRow[]>([]),
    next: signal<string | null>(null),
    loading: signal(false),
    failed: signal<unknown>(undefined),
    /** Whether a page of replies was read. */
    fetched: false,
    draft: newDraft(),
  };
}
type Thread = ReturnType<typeof newThread>;

/** One comment: avatar, author, when, the text, likes, and its replies. */
function CommentView(props: {
  comment: CommentRow;
  threadOf: (id: string) => Thread;
  post: boolean;
  reply?: boolean;
  /** Told the replies loaded under this comment. */
  onReplies?: (id: string, replies: CommentRow[]) => void;
  video?: string;
  creator?: Creator;
  onSeek?: (seconds: number) => void;
}) {
  const thread = () => props.threadOf(props.comment.id);
  const open = () => thread().open();
  const replying = () => thread().replying();
  const replies = () => thread().replies();
  const next = () => thread().next();
  const loading = () => thread().loading();
  const failed = () => thread().failed();
  effect(() => {
    if (replies().length > 0) props.onReplies?.(props.comment.id, replies());
  });
  const size = () => (props.reply ? REPLY_AVATAR : AVATAR);
  /** Widens the picture's target to 48 points. */
  const slop = () => {
    const each = (48 - size()) / 2;
    return {top: each, bottom: each, left: each, right: each};
  };

  async function load(token: string) {
    // The cell may show another comment by the time the page is here.
    const into = thread();
    if (into.loading()) return;
    into.loading.set(true);
    into.failed.set(undefined);
    try {
      const page = await YouTube.moreComments(token, props.post, language());
      expanding(EXPAND.thread, EASE_POINTS);
      // The first page holds what was posted before it was read.
      into.replies.set([
        ...(into.fetched ? into.replies() : []),
        ...page.comments,
      ]);
      into.fetched = true;
      into.next.set(page.continuation ?? null);
    } catch (error) {
      into.failed.set(error);
    } finally {
      into.loading.set(false);
    }
  }
  function loadNext() {
    const token = next() ?? props.comment.repliesToken;
    if (token) void load(token);
  }
  function toggle() {
    const token = props.comment.repliesToken;
    expanding(EXPAND.thread, EASE_POINTS);
    if (open()) return thread().open.set(false);
    thread().open.set(true);
    if (!thread().fetched && token) void load(token);
  }

  const reply = async (text: string): Promise<boolean> => {
    const into = thread();
    const posted = await postComment(
      props.video ?? '',
      text,
      props.comment.id,
      props.comment.replyParams ?? undefined,
    );
    if (posted) {
      into.replies.set([...into.replies(), ownComment(text)]);
      into.open.set(true);
      into.replying.set(false);
    }
    return posted;
  };
  const authorName = () => props.comment.author.replace(/^@/, '');
  // Some answers name the author only by @handle.
  const canOpen = () =>
    !!props.comment.channelId || props.comment.author.startsWith('@');
  const openAuthor = () => {
    const id = props.comment.channelId;
    if (id) {
      openChannel({id, name: authorName(), avatar: '', subscribers: ''});
    } else {
      void openLink(`https://www.youtube.com/${props.comment.author}`);
    }
  };
  const heartLabel = () =>
    props.creator?.name
      ? tr('Hearted by {0}', props.creator.name)
      : props.comment.heartTooltip || tr('Liked by creator');
  const heartImage = () =>
    props.comment.heartAvatar || props.creator?.avatar || '';
  const repliesLabel = () =>
    open()
      ? tr('Hide replies')
      : props.comment.replies > 0
        ? trn(props.comment.replies, '{0} reply', '{0} replies')
        : tr('View replies');
  return (
    <View
      style={{
        flexDirection: 'row',
        gap: space.md,
        paddingHorizontal: props.reply ? 0 : space.xl,
        paddingVertical: space.sm,
      }}
    >
      <Pressable
        look="round"
        accessibilityLabel={props.comment.author}
        disabled={!canOpen()}
        onPress={openAuthor}
        hitSlop={slop()}
        style={{
          width: size(),
          height: size(),
          alignSelf: 'flex-start',
        }}
      >
        <Avatar
          channel={{name: authorName(), avatar: props.comment.avatar}}
          size={size()}
        />
      </Pressable>
      <View style={{flex: 1}}>
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            alignItems: 'center',
            columnGap: space.sm,
          }}
        >
          <If when={props.comment.pinned}>
            <Text class="text-primary" style={{fontSize: type.caption}}>
              {tr('Pinned')}
            </Text>
          </If>
          <Text
            role={canOpen() ? 'link' : undefined}
            onPress={canOpen() ? openAuthor : undefined}
            class={
              props.comment.byUploader ? 'text-primary' : 'text-foreground'
            }
            style={{
              fontSize: type.caption,
              fontWeight: '600',
              flexShrink: 1,
              numberOfLines: 1,
            }}
          >
            {props.comment.author}
          </Text>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {props.comment.published}
          </Text>
        </View>
        <View style={{paddingTop: space.xs}}>
          <Translatable
            text={props.comment.text}
            rite={() =>
              (props.post ? '' : Church.playing()) ||
              Church.name(props.creator?.name ?? '')
            }
            render={(text, look) => (
              <Text
                class={`${look || 'text-foreground'} select-text`}
                style={{fontSize: type.body, lineHeight: type.body * 1.45}}
              >
                <LinkedText
                  text={text}
                  emojis={props.comment.emojis}
                  onSeek={seconds => props.onSeek?.(seconds)}
                />
              </Text>
            )}
          />
        </View>
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            minHeight: 28,
            paddingTop: space.xs,
          }}
        >
          <RatingButtons
            id={props.comment.id}
            likes={props.comment.likes}
            rating={props.comment.rating ?? undefined}
          />
          <If when={props.comment.hearted}>
            <View
              accessible
              accessibilityLabel={heartLabel()}
              tooltip={tip(heartLabel())}
              onMouseEnter={rests}
              style={{width: 26, height: 24, marginLeft: space.md}}
            >
              <If
                when={heartImage()}
                else={
                  <View
                    class="bg-muted rounded-full"
                    style={{width: HEART_AVATAR, height: HEART_AVATAR}}
                  />
                }
              >
                <View class="rounded-full" style={{overflow: 'hidden'}}>
                  <Image
                    src={heartImage()}
                    accessible={false}
                    class="bg-muted rounded-full"
                    style={{width: HEART_AVATAR, height: HEART_AVATAR}}
                  />
                  <PictureWarmth />
                </View>
              </If>
              <View style={{position: 'absolute', right: 0, bottom: -1}}>
                <Icon name="heart" fill size={12} tone="destructive" />
              </View>
            </View>
          </If>
          <If
            when={
              props.video &&
              !props.reply &&
              !props.comment.id.startsWith('own:')
            }
          >
            <Pressable
              look="plain"
              accessibilityLabel={tr('Reply')}
              onPress={() => thread().replying.set(!replying())}
              style={{
                marginLeft: space.sm,
                paddingHorizontal: space.sm,
                justifyContent: 'center',
              }}
            >
              <Text
                class="text-foreground"
                style={{fontSize: type.caption, fontWeight: '500'}}
              >
                {tr('Reply')}
              </Text>
            </Pressable>
          </If>
        </View>
        <If when={replying()}>
          <View style={{paddingTop: space.sm}}>
            <Composer
              hint={tr('Reply to {0}…', props.comment.author)}
              autoFocus
              draft={thread().draft}
              onSubmit={reply}
              onCancel={() => thread().replying.set(false)}
            />
          </View>
        </If>
        <If when={!props.reply && props.comment.repliesToken}>
          <View style={{flexDirection: 'row', paddingTop: space.xs}}>
            <Pressable
              look={open() ? 'plain' : 'inline'}
              hitSlop={{top: 10, bottom: 10}}
              accessibilityLabel={repliesLabel()}
              onPress={toggle}
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: 2,
                paddingHorizontal: open() ? 0 : 10,
                paddingVertical: 6,
              }}
            >
              <If when={open()}>
                <Icon name="caretUp" size={18} tone="primary" />
              </If>
              <Text
                class="text-primary"
                style={{fontSize: type.caption, fontWeight: '600'}}
              >
                {repliesLabel()}
              </Text>
              <If when={!open()}>
                <Icon name="caretRight" size={14} tone="primary" />
              </If>
            </Pressable>
          </View>
        </If>
        <If when={open()}>
          <View
            class="bg-foreground/5 rounded-lg"
            style={{
              marginTop: space.xs,
              paddingLeft: 10,
              paddingRight: space.sm,
              paddingVertical: 2,
            }}
          >
            <Reveal gap={space.xs}>
              <Each of={replies()} key={(r: CommentRow) => r.id}>
                {reply => (
                  <CommentView
                    comment={reply()}
                    threadOf={props.threadOf}
                    creator={props.creator}
                    post={props.post}
                    onSeek={props.onSeek}
                    reply
                  />
                )}
              </Each>
              <If when={loading()}>
                <SkeletonRows rows={2} avatar={REPLY_AVATAR} />
              </If>
              <If when={!loading() && failed() !== undefined}>
                <ErrorBanner
                  text={tr("Couldn't load replies: {0}", trMessage(failed()))}
                  onRetry={loadNext}
                />
              </If>
              <If when={!loading() && failed() === undefined && next()}>
                <View style={{flexDirection: 'row'}}>
                  <Button
                    label={tr('More replies')}
                    variant="ghost"
                    size="sm"
                    onPress={loadNext}
                  />
                </View>
              </If>
            </Reveal>
          </View>
        </If>
      </View>
    </View>
  );
}

/** What the user just wrote, shown as a comment of the account. */
function ownComment(text: string): CommentRow {
  return {
    id: `own:${Date.now()}`,
    author: account().name ?? tr('Me'),
    text: text.trim(),
    emojis: [],
    avatar: account().avatar ?? '',
    published: tr('Just now'),
    likes: '',
    replies: 0,
    channelId: '',
    pinned: false,
    hearted: false,
    heartAvatar: '',
    heartTooltip: '',
    byUploader: false,
  };
}

/** A box to write a comment or a reply in (lib/ui/comments_view.dart
 * `CommentComposer`): Publish, or Retry the text that failed; Cancel when
 * [onCancel] is given, and Super Thanks when [thanksFor] names the video. */
function Composer(props: {
  hint: string;
  autoFocus?: boolean;
  onSubmit: (text: string) => Promise<boolean>;
  onCancel?: () => void;
  thanksFor?: string;
  /** Where the words are kept, when not with the box. */
  draft?: ReturnType<typeof newDraft>;
}) {
  const local = newDraft();
  const draft = () => props.draft ?? local;
  const text = () => draft().text();
  const sending = () => draft().sending();
  const failedText = () => draft().failedText();
  const send = async () => {
    const into = draft();
    const value = text().trim();
    if (!value || sending()) return;
    into.sending.set(true);
    const posted = await props.onSubmit(value);
    into.sending.set(false);
    into.failedText.set(posted ? null : value);
    if (posted) into.text.set('');
  };
  /** The lines the words take, as the field last measured them. */
  const written = signal(1);
  const lines = () =>
    text() === '' ? 1 : Math.max(1, Math.min(written(), COMPOSER_LINES));
  let field: InputRef | undefined;
  const put = (picked: string) => {
    if (field) field.insertText(picked);
    else draft().text.set(text() + picked);
    field?.focus();
  };
  return (
    <View style={{gap: space.xs, paddingBottom: space.sm}}>
      <TextInput
        ref={r => (field = r)}
        value={text()}
        placeholder={props.hint}
        accessibilityLabel={props.hint}
        autoFocus={props.autoFocus}
        disabled={sending()}
        maxLength={10000}
        multiline
        onChange={e => draft().text.set(e.value)}
        onContentSizeChange={e =>
          written.set(Math.round(e.size.height / COMPOSER_LINE))
        }
        style={{
          height: control.field + COMPOSER_LINE * (lines() - 1),
          lineHeight: COMPOSER_LINE,
          paddingVertical: (control.field - COMPOSER_LINE) / 2,
        }}
      />
      <If
        when={
          failedText() !== null && failedText() === text().trim() && !sending()
        }
      >
        <Text
          role="status"
          class="text-destructive"
          style={{fontSize: type.caption}}
        >
          {tr("Couldn't post")}
        </Text>
      </If>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          justifyContent: 'flex-end',
          gap: space.xs,
        }}
      >
        <If when={!sending()}>
          <EmojiButton onPick={put} />
        </If>
        <If when={props.thanksFor}>
          {video => (
            <Button
              label={tr(
                'Super Thanks: pay and comment on YouTube in your browser',
              )}
              icon="handHeart"
              iconOnly
              variant="ghost"
              size="sm"
              onPress={() =>
                void openUrl(`https://www.youtube.com/watch?v=${video()}`)
              }
            />
          )}
        </If>
        <View style={{flex: 1}} />
        <If when={props.onCancel}>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            size="sm"
            disabled={sending()}
            onPress={props.onCancel}
          />
        </If>
        <Button
          label={
            failedText() === text().trim() && failedText() !== null
              ? tr('Retry')
              : tr('Publish')
          }
          variant="primary"
          size="sm"
          busy={sending()}
          disabled={sending() || !text().trim()}
          onPress={() => void send()}
        />
      </View>
    </View>
  );
}
