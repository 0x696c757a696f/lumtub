import {
  computed,
  cleanup,
  Image,
  type InputRef,
  type JSX,
  List,
  openUrl,
  resource,
  signal,
  Text,
  View,
} from 'nsh';
import {
  Church,
  CommentSearch,
  YouTube,
  type CommentPage,
  type CommentRow,
} from 'lumtub-native';
import {account, postComment} from '../app/account';
import {language, tr, trMessage, trn} from '../app/l10n';
import {
  expanding,
  Reveal,
  Button,
  Chips,
  EmojiButton,
  Pressable,
  SearchField,
  space,
  Spinner,
  TextInput,
  type,
} from '../ui';
import {EASE_POINTS, EXPAND} from '../app/motion';
import {ImmersiveSwitch, Translatable} from './translatable';

/** The avatar's size beside a comment, in points. */
const AVATAR = 36;
/** A reply's avatar. */
const REPLY_AVATAR = 24;
/** The most comments "Load all comments and search" reads (`loadAll`). */
const LOAD_ALL_MOST = 3000;
/** How long typing pauses before the search looks through the comments. */
const SEARCH_SETTLE_MS = 250;
/** The panel width from which the orders share the heading's line
 * (`CommentsView`). */
const HEADING_ROW_WIDTH = 520;

/** The comments under video [id], or under community post [id] with
 * [post] (lib/ui/comments_view.dart): popular or latest first, a page at a
 * time, each comment's replies under it on request. [header] goes above
 * them in the same scrolling list. */
export function Comments(props: {
  id: string;
  post?: boolean;
  header?: JSX.Element;
}) {
  const newest = signal(false);
  const more = signal<CommentRow[]>([]);
  const continuation = signal<string | null>(null);
  const loadingMore = signal(false);
  const moreFailed = signal<unknown>(undefined);
  /** 搜索评论: open, the words typed, and whether every page is being read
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
  const first = resource(
    () => `${props.id} ${newest()} ${language()}`,
    async (): Promise<CommentPage> => {
      more.set([]);
      own.set([]);
      moreFailed.set(undefined);
      const page = await (props.post ? YouTube.postComments : YouTube.comments)(
        props.id,
        newest(),
        language(),
      );
      continuation.set(page.continuation ?? null);
      return page;
    },
  );
  const comments = computed(() => [
    ...own(),
    ...(first()?.comments ?? []),
    ...more(),
  ]);
  const shown = computed(() => {
    const all = comments();
    if (!searching() || !searched().trim()) return all;
    return CommentSearch.find(all, searched()).map(at => all[at]);
  });
  const canWrite = () => !props.post && account().active;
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
      more.set([...more(), ...page.comments.filter(c => !seen.has(c.id))]);
      continuation.set(page.continuation ?? null);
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
          paddingHorizontal: space.lg,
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
      <View style={{paddingHorizontal: space.lg}}>
        <Composer
          hint={tr('Add a comment…')}
          onSubmit={publish}
          thanksFor={props.id}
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
          paddingHorizontal: space.lg,
          paddingTop: space.sm,
          paddingBottom: space.xs,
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
        <Spinner label={tr('Loading…')} />
      </If>
      <If when={!first.loading() && first.error()}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, textAlign: 'center'}}
        >
          {trMessage(first.error())}
        </Text>
        <Button
          label={tr('Retry')}
          icon="arrowClockwise"
          variant="secondary"
          size="sm"
          onPress={() => first.refetch()}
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
      <If when={!loadingMore() && moreFailed() !== undefined}>
        <Button
          label={tr('Load more comments')}
          icon="arrowClockwise"
          variant="secondary"
          size="sm"
          onPress={loadMore}
        />
      </If>
    </View>
  );

  return (
    <List
      each={shown()}
      keyExtractor={c => c.id}
      onLoadMore={loadMore}
      header={header}
      footer={footer()}
      style={{flex: 1}}
      contentClass="pb-4"
    >
      {comment => (
        <CommentView
          comment={comment()}
          post={props.post === true}
          video={canWrite() ? props.id : undefined}
        />
      )}
    </List>
  );
}

/** One comment: avatar, author, when, the text, likes, and its replies. */
function CommentView(props: {
  comment: CommentRow;
  post: boolean;
  reply?: boolean;
  video?: string;
}) {
  const open = signal(false);
  const replying = signal(false);
  const replies = signal<CommentRow[]>([]);
  const next = signal<string | null>(null);
  const loading = signal(false);
  const failed = signal<unknown>(undefined);
  const size = () => (props.reply ? REPLY_AVATAR : AVATAR);

  async function load(token: string) {
    loading.set(true);
    failed.set(undefined);
    try {
      const page = await YouTube.moreComments(token, props.post, language());
      expanding(EXPAND.thread, EASE_POINTS);
      replies.set([...replies(), ...page.comments]);
      next.set(page.continuation ?? null);
    } catch (error) {
      failed.set(error);
    } finally {
      loading.set(false);
    }
  }
  function toggle() {
    const token = props.comment.repliesToken;
    expanding(EXPAND.thread, EASE_POINTS);
    if (open()) return open.set(false);
    open.set(true);
    if (replies().length === 0 && token) void load(token);
  }

  const reply = async (text: string): Promise<boolean> => {
    const posted = await postComment(
      props.video ?? '',
      text,
      props.comment.id,
      props.comment.replyParams ?? undefined,
    );
    if (posted) {
      replies.set([...replies(), ownComment(text)]);
      open.set(true);
      replying.set(false);
    }
    return posted;
  };
  const marks = () =>
    [
      props.comment.pinned ? tr('Pinned') : '',
      props.comment.hearted ? tr('Liked by creator') : '',
    ]
      .filter(m => m)
      .join(' · ');
  return (
    <View
      style={{
        flexDirection: 'row',
        gap: space.md,
        paddingHorizontal: props.reply ? 0 : space.lg,
        paddingVertical: space.sm,
      }}
    >
      <If
        when={props.comment.avatar}
        else={
          <View
            class="bg-muted rounded-full"
            style={{width: size(), height: size()}}
          />
        }
      >
        <Image
          src={props.comment.avatar}
          accessible={false}
          class="bg-muted rounded-full"
          style={{width: size(), height: size()}}
        />
      </If>
      <View style={{flex: 1, gap: 2}}>
        <If when={marks()}>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {marks()}
          </Text>
        </If>
        <View
          style={{flexDirection: 'row', gap: space.sm, alignItems: 'baseline'}}
        >
          <Text
            class={
              props.comment.byUploader ? 'text-primary' : 'text-foreground'
            }
            style={{
              fontSize: type.body,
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
        <Translatable
          text={props.comment.text}
          rite={() => (props.post ? '' : Church.playing())}
          render={(text, look) => (
            <Text
              class={`${look || 'text-foreground'} select-text`}
              style={{fontSize: type.body}}
            >
              {text}
            </Text>
          )}
        />
        <If when={props.comment.likes}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption}}
          >{`${tr('Like')} ${props.comment.likes}`}</Text>
        </If>
        <If
          when={
            props.video && !props.reply && !props.comment.id.startsWith('own:')
          }
        >
          <View style={{flexDirection: 'row'}}>
            <Button
              label={tr('Reply')}
              variant="ghost"
              size="inline"
              onPress={() => replying.set(!replying())}
            />
          </View>
        </If>
        <If when={replying()}>
          <Composer
            hint={tr('Reply to {0}…', props.comment.author)}
            autoFocus
            onSubmit={reply}
            onCancel={() => replying.set(false)}
          />
        </If>
        <If when={!props.reply && props.comment.repliesToken}>
          <View style={{flexDirection: 'row', paddingTop: space.xs}}>
            <Pressable
              look="inline"
              hitSlop={{top: 10, bottom: 10}}
              accessibilityLabel={
                open()
                  ? tr('Hide replies')
                  : trn(props.comment.replies, '{0} reply', '{0} replies')
              }
              onPress={toggle}
              style={{paddingHorizontal: space.md, paddingVertical: space.sm}}
            >
              <Text
                class="text-primary"
                style={{fontSize: type.caption, fontWeight: '600'}}
              >
                {open()
                  ? tr('Hide replies')
                  : trn(props.comment.replies, '{0} reply', '{0} replies')}
              </Text>
            </Pressable>
          </View>
        </If>
        <If when={open()}>
          <Reveal gap={space.xs}>
            <Each of={replies()} key={(r: CommentRow) => r.id}>
              {reply => (
                <CommentView comment={reply()} post={props.post} reply />
              )}
            </Each>
            <If when={loading()}>
              <Spinner label={tr('Loading…')} />
            </If>
            <If when={!loading() && (next() || failed() !== undefined)}>
              <View style={{flexDirection: 'row'}}>
                <Button
                  label={
                    failed() !== undefined ? tr('Retry') : tr('More replies')
                  }
                  variant="ghost"
                  size="sm"
                  onPress={() => {
                    const token = next() ?? props.comment.repliesToken;
                    if (token) void load(token);
                  }}
                />
              </View>
            </If>
          </Reveal>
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
    avatar: account().avatar ?? '',
    published: tr('Just now'),
    likes: '',
    replies: 0,
    pinned: false,
    hearted: false,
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
}) {
  const text = signal('');
  const sending = signal(false);
  const failedText = signal<string | null>(null);
  const send = async () => {
    const value = text().trim();
    if (!value || sending()) return;
    sending.set(true);
    const posted = await props.onSubmit(value);
    sending.set(false);
    failedText.set(posted ? null : value);
    if (posted) text.set('');
  };
  let field: InputRef | undefined;
  const put = (picked: string) => {
    if (field) field.insertText(picked);
    else text.set(text() + picked);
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
        onChange={e => text.set(e.value)}
        onSubmit={() => void send()}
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
        <If when={!sending()}>
          <EmojiButton onPick={put} />
        </If>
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
