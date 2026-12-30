import {
  cleanup,
  computed,
  effect,
  type JSX,
  resource,
  signal,
  untracked,
  View,
} from 'nsh';
import {Network, type SearchPage, type VideoSummary} from 'lumtub-native';
import {
  ErrorBanner,
  Notice,
  Reveal,
  SkeletonGrid,
  VideoGrid,
  type VideoLayout,
  space,
} from '../ui';
import {feedFailures, refreshFeed} from '../app/feed';
import {follows} from '../app/follows';
import {hideWatched, type ListKind, stillListed} from '../app/filters';
import {tr, trMessage} from '../app/l10n';
import {pageRefresh} from '../app/page-scroll';
import {finished} from '../app/progress';
import {withoutAi} from '../app/ai-filter';

/** A page of a paged list: its items are read by the list's `items`. */
interface Paged {
  continuation?: string | null;
  /** The first of what was asked for: the next page is on its way. */
  partial?: boolean;
}

/** How a paged list shows its items, made once: [items] as they load,
 * [onEnd] when the end scrolls in, [header] above them, [footer] below. */
export type ListOf<T> = (
  items: () => T[],
  onEnd: () => void,
  header: JSX.Element | undefined,
  footer: JSX.Element,
  refresh: Refresh,
) => JSX.Element;

/** A list's further pages, for a button of the page's own. */
export interface Paging {
  hasMore: () => boolean;
  more: () => void;
}

/** Pulling a list down reads it again (`PullToRefresh`). */
export interface Refresh {
  refreshing: boolean;
  onRefresh: () => void;
}

/** The followed channels Subscriptions could not load, named
 * (`feedFailures`); nothing while all loaded. */
export function FeedFailures() {
  const text = () => {
    const names = new Map(follows().map(c => [c.id, c.name]));
    const failed = feedFailures().map(id => names.get(id) || id);
    return failed.length > 5
      ? tr(
          '{0} and others, {1} channels in all, could not be loaded',
          failed.slice(0, 5).join(tr(', ')),
          failed.length,
        )
      : tr(
          "Couldn't load these channels right now: {0}",
          failed.join(tr(', ')),
        );
  };
  return (
    <If when={feedFailures().length > 0}>
      <View style={{paddingBottom: space.lg}}>
        <ErrorBanner text={text()} onRetry={() => void refreshFeed()} />
      </View>
    </If>
  );
}

const notLoaded = (why: string) => tr("Couldn't load: {0}", why);

/** Waits before an empty first page is read again, in milliseconds. */
const EMPTY_AGAIN = [3000, 10_000];

/** The lists waiting to try again: one that loads shows the network is back
 * and sends them at once. */
const failing = new Set<() => void>();

/** A grid of videos loaded a page at a time (see [PagedList]). */
export function Feed<P extends SearchPage>(props: {
  key: string;
  /** The rules that leave videos out of it as they change. */
  rules?: ListKind;
  halt?: () => boolean;
  paging?: (paging: Paging) => void;
  rest?: (shown: number) => JSX.Element;
  /** Rows of placeholder cards while the first page loads (3). */
  skeletonRows?: number;
  layout?: VideoLayout;
  numberOf?: (index: number, count: number) => number;
  onScroll?: (y: number) => void;
  /** When each video was watched, by id. */
  watched?: Map<string, string>;
  /** What the banner says when the first page failed (see [PagedList]). */
  failure?: (why: string) => string;
  first: () => Promise<P>;
  next?: (page: number, continuation: string | null) => Promise<P> | null;
  onOpen: (video: VideoSummary, from?: VideoSummary[]) => void;
  empty: JSX.Element;
  header?: (shown: () => VideoSummary[], loading: () => boolean) => JSX.Element;
}) {
  return (
    <PagedList
      {...props}
      items={(page: P) => page.videos}
      shown={videos => {
        const rules = props.rules;
        return rules ? stillListed(videos, rules) : videos;
      }}
      list={(videos, onEnd, header, footer, refresh) => (
        <VideoGrid
          videos={videos()}
          onOpen={props.onOpen}
          onEnd={onEnd}
          header={header}
          footer={footer}
          onRefresh={refresh.onRefresh}
          refreshing={refresh.refreshing}
          layout={props.layout}
          numberOf={props.numberOf}
          onScroll={props.onScroll}
          watched={props.watched}
        />
      )}
    />
  );
}

/** Items loaded a page at a time: [first] gives the first page, [next] the
 * page after a continuation or the next numbered page, [items] what a page
 * holds and [list] shows them. Pages that come back after [key] changed
 * are dropped. */
export function PagedList<P extends Paged, T extends {id: string}>(props: {
  key: string;
  first: () => Promise<P>;
  next?: (page: number, continuation: string | null) => Promise<P> | null;
  items: (page: P) => T[];
  list: ListOf<T>;
  /** What of the loaded items is still shown, asked again as the rules
   * change. */
  shown?: (items: T[]) => T[];
  empty: JSX.Element;
  /** Above the items, with what is shown and whether the first page is
   * still loading. Made once and moved from state to state, so that a menu
   * open in it or a press on it outlives the page's arrival. */
  header?: (shown: () => T[], loading: () => boolean) => JSX.Element;
  /** What the banner says when the first page failed, from the error's
   * words ("Couldn't load: {0}"). */
  failure?: (why: string) => string;
  /** The title of a notice in place of that banner, the error its detail. */
  failed?: string;
  /** [items] reads a list that changes by itself: [next] adds to it and
   * its pages are not collected here. */
  live?: boolean;
  /** Reading on waits while this is true, and goes on when it is not. */
  halt?: () => boolean;
  /** Heard once. With it, a list whose loaded items are all hidden reads
   * the next page by itself. */
  paging?: (paging: Paging) => void;
  /** Below the items, after what loading shows. */
  rest?: (shown: number) => JSX.Element;
  /** Rows of placeholder cards while the first page loads (3). */
  skeletonRows?: number;
}) {
  const more = signal<T[]>([]);
  const continuation = signal<string | null>(null);
  const pages = signal(1);
  const loadingMore = signal(false);
  const done = signal(false);
  /** Why the page after the last shown did not load, until a retry. */
  const moreError = signal<unknown>(null);
  /** The key the first page shown was loaded for: a page of another key
   * is not shown while the new one loads. */
  const shownKey = signal<string | null>(null);

  /** Retries after failures and after empty first pages, so far. */
  let tries = 0;
  let empties = 0;
  let tried = props.key;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const stopRetry = () => {
    clearTimeout(timer);
    failing.delete(again);
  };
  function again() {
    stopRetry();
    if (moreError() !== null) {
      moreError.set(null);
      void loadMore();
    } else {
      first.refetch();
    }
  }
  const retryLater = (error: unknown) => {
    const wait = Network.retryAfter(String(error), tries);
    if (wait == null) return;
    stopRetry();
    tries += 1;
    failing.add(again);
    timer = setTimeout(again, wait);
  };
  const succeeded = () => {
    tries = 0;
    for (const other of [...failing]) other();
  };
  cleanup(stopRetry);

  const first = resource(
    () => props.key,
    async () => {
      stopRetry();
      if (tried !== props.key) {
        tried = props.key;
        tries = 0;
        empties = 0;
      }
      more.set([]);
      pages.set(1);
      done.set(false);
      moreError.set(null);
      const asked = props.key;
      const page = await props.first();
      // A load that another key replaced meanwhile shows nothing.
      if (props.key !== asked) return page;
      continuation.set(page.continuation ?? null);
      shownKey.set(asked);
      goesOn = !!page.partial;
      return page;
    },
  );
  /** The last page was the first part of what was asked for: the rest is
   * read as soon as it shows. */
  let goesOn = false;
  effect(() => {
    if (!first.loading() && !first.error() && goesOn)
      untracked(() => void loadMore());
  });

  effect(() => {
    if (first.loading()) return;
    const error = first.error();
    untracked(() => {
      if (error) return retryLater(error);
      const page = first();
      if (!page) return;
      succeeded();
      const nothing =
        !page.partial && !page.continuation && props.items(page).length === 0;
      if (nothing && !props.live && empties < EMPTY_AGAIN.length) {
        timer = setTimeout(() => first.refetch(), EMPTY_AGAIN[empties++]);
      }
    });
  });

  const loaded = (): T[] => {
    const page = first();
    return page && shownKey() === props.key
      ? [...props.items(page), ...more()]
      : [];
  };
  /** What is shown: the loaded items, videos watched to the end left out
   * with Settings' "Hide watched videos" and those labeled as AI with
   * "Hide AI-generated videos". */
  const videos = computed(() => {
    const kept = withoutAi(
      hideWatched() ? loaded().filter(v => !finished(v.id)) : loaded(),
    );
    return props.shown ? props.shown(kept) : kept;
  });

  async function loadMore() {
    const asked = props.key;
    if (
      !props.next ||
      loadingMore() ||
      done() ||
      moreError() !== null ||
      first.loading() ||
      props.halt?.()
    )
      return;
    const call = props.next(pages(), continuation());
    if (!call) return done.set(!props.live);
    goesOn = false;
    loadingMore.set(true);
    try {
      let part: Promise<P> | null = call;
      while (part) {
        const page: P = await part;
        if (props.key !== asked || props.live) return;
        const seen = new Set(loaded().map(v => v.id));
        const fresh = props.items(page).filter(v => !seen.has(v.id));
        more.set([...more(), ...fresh]);
        continuation.set(page.continuation ?? null);
        pages.set(pages() + 1);
        succeeded();
        part = page.partial ? props.next(pages(), continuation()) : null;
        // A load that stopped to be asked is gone on with (Keep looking).
        if (!part && fresh.length === 0 && !props.halt?.()) done.set(true);
      }
    } catch (error) {
      if (props.key === asked) {
        moreError.set(error);
        retryLater(error);
      }
    } finally {
      loadingMore.set(false);
    }
  }

  untracked(() => props.paging)?.({
    hasMore: () => !done() && continuation() != null,
    more: () => void loadMore(),
  });
  // The AI filter and "Hide watched" can leave nothing of what was loaded.
  effect(() => {
    if (!props.paging || first.loading() || first.error()) return;
    const empty = videos().length === 0 && loaded().length > 0;
    if (empty && continuation() != null && !loadingMore())
      untracked(() => void loadMore());
  });

  let halted = false;
  effect(() => {
    const now = props.halt?.() ?? false;
    if (halted && !now) untracked(() => void loadMore());
    halted = now;
  });

  // Pressing the page's button twice opens it and loads it once.
  pageRefresh(() => {
    if (!untracked(first.loading)) first.refetch();
  });

  const head = untracked(() => props.header?.(videos, first.loading));

  /** [content] under the header, for the states without the grid. */
  const framed = (content: JSX.Element) => (
    <View style={{flex: 1}}>
      <If when={head}>
        <View style={{paddingHorizontal: space.xl}}>{head}</View>
      </If>
      <View style={{flex: 1}}>{content}</View>
    </View>
  );

  return (
    <If
      when={!first.loading() || videos().length > 0}
      else={framed(<SkeletonGrid rows={props.skeletonRows} />)}
    >
      <If
        when={!first.error()}
        else={framed(
          props.failed ? (
            <Notice
              failed
              icon="cloudSlash"
              title={props.failed}
              detail={trMessage(first.error())}
              action={{
                label: tr('Retry'),
                icon: 'arrowClockwise',
                onPress: () => first.refetch(),
              }}
            />
          ) : (
            <View style={{paddingHorizontal: space.xl, paddingTop: space.lg}}>
              <ErrorBanner
                text={(props.failure ?? notLoaded)(trMessage(first.error()))}
                onRetry={() => first.refetch()}
              />
            </View>
          ),
        )}
      >
        <If when={videos().length > 0} else={framed(props.empty)}>
          <Reveal fill>
            {untracked(() =>
              props.list(
                videos,
                () => void loadMore(),
                head,
                <View>
                  <If when={loadingMore()}>
                    <SkeletonGrid rows={1} flush />
                  </If>
                  <If when={moreError() !== null}>
                    <View style={{paddingTop: space.lg}}>
                      <ErrorBanner
                        text={tr(
                          "Couldn't load more: {0}",
                          trMessage(moreError()),
                        )}
                        onRetry={() => {
                          moreError.set(null);
                          void loadMore();
                        }}
                      />
                    </View>
                  </If>
                  {props.rest?.(videos().length)}
                </View>,
                {
                  get refreshing() {
                    return first.loading();
                  },
                  onRefresh: () => first.refetch(),
                },
              ),
            )}
          </Reveal>
        </If>
      </If>
    </If>
  );
}
