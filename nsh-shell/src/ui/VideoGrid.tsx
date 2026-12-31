import {computed, type JSX, List, Scroll, signal, untracked, View} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {VideoCard} from './VideoCard';
import {TvVideoCard} from './TvVideoCard';
import {tv, TV} from '../app/tv';
import {pageRefresh, scrollKeys} from '../app/page-scroll';
import {isPhone, textGrowth} from '../app/form';
import {Button} from './Button';
import {pull} from './pull';
import {PageHeading} from './PageHeading';
import {tr} from '../app/l10n';
import {sideScrolled} from '../app/wheel-back';
import {reflow, reflowTransition} from '../app/reflow';
import {VideoRow} from './VideoRow';
import {measuredWidth} from './measured-width';
import {compact, smoothWheel, space} from './tokens';

/** The narrowest card, in points (the Flutter app's `cardWidth`), and the
 * gap between cards: its grid (lib/ui/video_card.dart `VideoGrid`). */
export const minCardWidth = signal(250);

/** Video list style (`VideoLayout`): cards in a grid, rows with a small
 * picture, or rows of text only. */
export const VIDEO_LAYOUTS = [
  {id: 'grid', name: 'Grid (default)'},
  {id: 'list', name: 'List'},
  {id: 'text', name: 'Text only'},
] as const;
export type VideoLayout = (typeof VIDEO_LAYOUTS)[number]['id'];
export const videoLayout = signal<VideoLayout>('grid');
/** The gap between cards and between rows; tighter in compact mode
 * (`gridGap`, `_gridRowGap`). */
export const gap = () => (compact() ? space.sm : space.lg);
export const rowGap = () => (compact() ? space.md : space.lg);

/** How many cards fit in [width]: in compact mode the narrowest card is
 * 0.8 of the chosen width, at most 136 on a phone (`VideoGrid` layout). */
export function columnsIn(width: number): number {
  const base = minCardWidth();
  const narrowest = !compact()
    ? base
    : width < 600
      ? Math.min(base * 0.8, 136)
      : base * 0.8;
  return Math.max(1, Math.floor((width + gap()) / (narrowest + gap())));
}

/** The first of [items] that fill whole rows of [columns]: all of them
 * when the last row is full or there is less than one row. */
function wholeRows<T>(items: T[], columns: number): T[] {
  const whole = items.length - (items.length % columns);
  return whole === 0 ? items : items.slice(0, whole);
}

/** About what a card's text under its picture takes, and a list row with
 * and without a picture, in points: what a list takes an unmeasured row
 * for (`estimatedItemSize`). */
const CARD_TEXT = 104;
const PICTURE_ROW = 106;
const TEXT_ROW = 64;

/** Grids made so far, to tell their cards apart. */
let grids = 0;

/** Cards in rows as wide as the page allows; rows load as they scroll in,
 * and [onEnd] asks for more near the end. */
export function VideoGrid(props: {
  videos: VideoSummary[];
  /** Opens [video]; [from] is the list it was picked from, which becomes
   * the play queue. */
  onOpen: (video: VideoSummary, from?: VideoSummary[]) => void;
  onEnd?: () => void;
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
  /** Why each video is there, by id (the home feed's reasons). */
  reasons?: Map<string, string>;
  /** When each video was watched, by id, on a line under its card. */
  watched?: Map<string, string>;
  header?: JSX.Element;
  footer?: JSX.Element;
  /** Pulling the list down loads it again (`PullToRefresh`); [refreshing]
   * while it loads, whoever asked. */
  onRefresh?: () => void;
  refreshing?: boolean;
  /** More videos may still come: the last row shows only when full
   * (`wholeRows`). */
  wholeRows?: boolean;
  /** The video where the ones seen before a refresh begin: a line, which
   * [onRefresh] also answers, comes before it (`_SeenHere`). */
  seenFrom?: string;
  /** The layout here, over the one chosen in Settings. */
  layout?: VideoLayout;
  /** The number before each row of a list, such as its place in a
   * playlist. */
  numberOf?: (index: number, count: number) => number;
  /** Told how far a list (not a TV's) is scrolled, in points. */
  onScroll?: (y: number) => void;
}) {
  const layout = () => props.layout ?? videoLayout();
  // A caller's expression runs on every read of a prop: keep one result.
  const videos = computed(() => props.videos);
  const reasons = computed(() => props.reasons);
  const watched = computed(() => props.watched);
  const keys = scrollKeys();
  const scroll = (e: Parameters<typeof keys.onScroll>[0]) => {
    keys.onScroll(e);
    props.onScroll?.(e.offset.y);
  };
  const numbers = computed(() => {
    const of = props.numberOf;
    return of
      ? new Map(videos().map((v, i) => [v.id, of(i, videos().length)]))
      : undefined;
  });
  const pulling = pull(
    () => props.onRefresh,
    () => props.refreshing,
  );
  if (untracked(() => props.onRefresh)) {
    // As a pull does, so the ring shows.
    pageRefresh(() => pulling.onRefresh?.());
  }
  const {width, measure} = measuredWidth('grid');
  const columns = () => columnsIn(width());
  const cardWidth = () => (width() - gap() * (columns() - 1)) / columns();
  /** The rows of cards; the line "You were here last time" is a row
   * without cards. */
  const rows = () => {
    const out: VideoSummary[][] = [];
    const at = props.seenFrom
      ? videos().findIndex(v => v.id === props.seenFrom)
      : -1;
    const parts =
      at > 0 ? [videos().slice(0, at), videos().slice(at)] : [videos()];
    parts.forEach((part, p) => {
      if (p > 0) out.push([]);
      const shown =
        props.wholeRows && p === parts.length - 1
          ? wholeRows(part, columns())
          : part;
      for (let i = 0; i < shown.length; i += columns())
        out.push(shown.slice(i, i + columns()));
    });
    return out;
  };
  /** About how tall a row of cards is before it is measured, so the list
   * builds the rows near the window and not every row loaded: a list
   * takes an unmeasured row for 50 points, a sixth of a card's height. */
  const rowHeight = () =>
    Math.round(
      (width() > 0 ? cardWidth() : minCardWidth()) * (9 / 16) +
        CARD_TEXT * textGrowth() +
        rowGap(),
    );
  const open = (video: VideoSummary) => props.onOpen(video, videos());
  /** Cards that change rows are one element moving (`ReflowItem`), within
   * this grid only. */
  const flow = `flow${(grids += 1)}:`;
  /** [props.onRemove], the cards after the one leaving sliding up. */
  const remove = () => {
    const onRemove = props.onRemove;
    return (
      onRemove &&
      ((video: VideoSummary) => {
        reflow();
        onRemove(video);
      })
    );
  };
  return (
    <View
      style={{flex: 1}}
      onLayout={e => measure(Math.max(0, e.bounds.size.width - space.xl * 2))}
    >
      {/* A TV follows the list style too. */}
      <If
        when={!tv() || layout() !== 'grid'}
        else={<TvGrid {...props} width={width()} onOpen={open} />}
      >
        {/* Cards built for a width not known yet would be built twice. */}
        <If when={width() > 0}>
          <If
            when={layout() === 'grid'}
            else={
              <List
                smoothWheel={smoothWheel()}
                each={videos()}
                keyExtractor={v => v.id}
                estimatedItemSize={layout() === 'text' ? TEXT_ROW : PICTURE_ROW}
                onLoadMore={props.onEnd}
                loadMoreThreshold={2}
                header={props.header}
                footer={props.footer}
                onRefresh={pulling.onRefresh}
                refreshing={pulling.refreshing}
                style={{flex: 1}}
                contentClass="px-6 pb-6"
                ref={keys.ref}
                onScroll={scroll}
              >
                {video => (
                  <VideoRow
                    video={video()}
                    text={layout() === 'text'}
                    number={numbers()?.get(video().id)}
                    onOpen={open}
                    onRemove={remove()}
                    removeLabel={props.removeLabel}
                    reason={reasons()?.get(video().id)}
                    watched={watched()?.get(video().id)}
                  />
                )}
              </List>
            }
          >
            <List
              smoothWheel={smoothWheel()}
              each={rows()}
              keyExtractor={row => row.map(v => v.id).join() || 'seen'}
              estimatedItemSize={rowHeight()}
              onLoadMore={props.onEnd}
              loadMoreThreshold={2}
              header={props.header}
              footer={props.footer}
              onRefresh={pulling.onRefresh}
              refreshing={pulling.refreshing}
              style={{flex: 1}}
              contentClass="px-6 pb-6"
              ref={keys.ref}
              onScroll={scroll}
            >
              {row => (
                <If
                  when={row().length > 0}
                  else={
                    <View style={{paddingBottom: rowGap()}}>
                      <Button
                        label={tr('You were here last time · Tap to refresh')}
                        icon="arrowsClockwise"
                        variant="secondary"
                        onPress={() => props.onRefresh?.()}
                      />
                    </View>
                  }
                >
                  <View
                    style={{
                      flexDirection: 'row',
                      gap: gap(),
                      paddingBottom: rowGap(),
                    }}
                  >
                    <Each of={row()} key={(v: VideoSummary) => v.id}>
                      {video => (
                        <View
                          sharedElement={flow + video().id}
                          sharedTransition={reflowTransition()}
                        >
                          <VideoCard
                            video={video()}
                            width={cardWidth()}
                            onOpen={open}
                            onRemove={remove()}
                            removeLabel={props.removeLabel}
                            reason={reasons()?.get(video().id)}
                            watched={watched()?.get(video().id)}
                          />
                        </View>
                      )}
                    </Each>
                  </View>
                </If>
              )}
            </List>
          </If>
        </If>
      </If>
    </View>
  );
}

/** The grid on a TV (`TvGridDelegate`): as many cards of at least
 * `TV.cardWidth` as fit, room round each for a focused one to grow, the
 * rows in a list the remote's focus scrolls. */
function TvGrid(props: {
  /** The width the cards have. */
  width: number;
  videos: VideoSummary[];
  onOpen: (video: VideoSummary) => void;
  onEnd?: () => void;
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
  wholeRows?: boolean;
  reasons?: Map<string, string>;
  watched?: Map<string, string>;
  header?: JSX.Element;
  footer?: JSX.Element;
}) {
  const videos = computed(() => props.videos);
  const reasons = computed(() => props.reasons);
  const watched = computed(() => props.watched);
  const width = () => props.width;
  const columns = () =>
    Math.max(1, Math.floor((width() + TV.gap) / (TV.cardWidth + TV.gap)));
  const cardWidth = () => (width() - TV.gap * (columns() - 1)) / columns();
  const keys = scrollKeys();
  const rows = () => {
    const out: VideoSummary[][] = [];
    const shown = props.wholeRows ? wholeRows(videos(), columns()) : videos();
    for (let i = 0; i < shown.length; i += columns())
      out.push(shown.slice(i, i + columns()));
    return out;
  };
  const rowHeight = () =>
    Math.round(
      (width() > 0 ? cardWidth() : TV.cardWidth) * (9 / 16) +
        CARD_TEXT * textGrowth() +
        TV.gap * 1.5,
    );
  // A list of rows: only those near the window are built.
  return (
    <List
      smoothWheel={smoothWheel()}
      each={width() > 0 ? rows() : []}
      keyExtractor={row => row[0].id}
      estimatedItemSize={rowHeight()}
      onLoadMore={props.onEnd}
      loadMoreThreshold={2}
      header={props.header}
      footer={props.footer}
      style={{flex: 1}}
      contentClass="px-6 pb-6"
      ref={keys.ref}
      onScroll={keys.onScroll}
    >
      {row => (
        <View
          style={{
            flexDirection: 'row',
            gap: TV.gap,
            paddingTop: TV.gap / 2,
            paddingBottom: TV.gap,
          }}
        >
          <Each of={row()} key={(v: VideoSummary) => v.id}>
            {video => (
              <TvVideoCard
                video={video()}
                width={cardWidth()}
                group=""
                onOpen={props.onOpen}
                onRemove={props.onRemove}
                removeLabel={props.removeLabel}
                reason={reasons()?.get(video().id)}
                watched={watched()?.get(video().id)}
              />
            )}
          </Each>
        </View>
      )}
    </List>
  );
}

/** A titled row of cards above a grid, as many as fit in one row (the
 * Flutter app's home `PageHeader` + `SliverVideoGrid`): Continue watching,
 * Recently watched. [action] sits at the title's end. */
export function VideoShelf(props: {
  title: string;
  subtitle?: string;
  videos: VideoSummary[];
  onOpen: (video: VideoSummary, from?: VideoSummary[]) => void;
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
  action?: JSX.Element;
  /** When each video was watched, by id, on a line under its card. */
  watched?: Map<string, string>;
  /** Every video, in as many rows as they take, not one row. */
  all?: boolean;
}) {
  const open = (video: VideoSummary) => props.onOpen(video, props.videos);
  return (
    <If when={!tv()} else={<TvShelf {...props} onOpen={open} />}>
      <DesktopShelf {...props} onOpen={open} />
    </If>
  );
}

/** A row of cards across a TV's page (`TvShelf`): left and right move
 * along it, and coming back to it lands on the card left last. */
function TvShelf(props: {
  title: string;
  videos: VideoSummary[];
  onOpen: (video: VideoSummary) => void;
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
  action?: JSX.Element;
  watched?: Map<string, string>;
}) {
  return (
    <View
      style={{
        // A heading alone (For you's) leaves the rows below it close, as
        // the Flutter app's `PageHeader` does, and its button clear of them.
        paddingTop: props.videos.length > 0 ? space.md : space.xs,
        marginBottom: props.videos.length > 0 ? 0 : -space.sm,
      }}
    >
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}>
        <PageHeading title={props.title} />
        {props.action}
      </View>
      <If when={props.videos.length > 0}>
        <Scroll
          horizontal
          scrollbar={false}
          onScroll={sideScrolled}
          style={{marginHorizontal: -TV.gap}}
        >
          <View style={{flexDirection: 'row', gap: TV.gap, padding: TV.gap}}>
            <Each of={props.videos} key={(v: VideoSummary) => v.id}>
              {video => (
                <TvVideoCard
                  video={video()}
                  width={TV.cardWidth}
                  group={`shelf:${props.title}`}
                  onOpen={props.onOpen}
                  onRemove={props.onRemove}
                  removeLabel={props.removeLabel}
                  watched={props.watched?.get(video().id)}
                />
              )}
            </Each>
          </View>
        </Scroll>
      </If>
    </View>
  );
}

function DesktopShelf(props: {
  title: string;
  subtitle?: string;
  videos: VideoSummary[];
  onOpen: (video: VideoSummary) => void;
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
  action?: JSX.Element;
  watched?: Map<string, string>;
  all?: boolean;
}) {
  const {width, measure} = measuredWidth('shelf');
  const columns = () => columnsIn(width());
  const cardWidth = () => (width() - gap() * (columns() - 1)) / columns();
  return (
    <View
      style={{
        // The heading's ink stands where `PageHeader`'s does.
        paddingTop: isPhone() ? space.sm + 1 : space.sm,
        gap: isPhone() ? space.lg - 1 : space.lg,
      }}
      onLayout={e => measure(e.bounds.size.width)}
    >
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          // Bottoms lined up beside the heading (`HeadingLine`).
          alignItems: isPhone() ? 'center' : 'flex-end',
          // On a phone the action goes under the heading (`PageHeader`).
          gap: isPhone() ? space.xs : space.md,
        }}
      >
        <PageHeading title={props.title} subtitle={props.subtitle} />
        {props.action}
      </View>
      {/* A heading alone (For you's) ends at its own padding. */}
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          gap: gap(),
          paddingBottom: props.videos.length > 0 ? space.sm : 0,
        }}
      >
        <Each
          of={props.videos.slice(
            0,
            width() === 0 ? 0 : props.all ? props.videos.length : columns(),
          )}
          key={(v: VideoSummary) => v.id}
        >
          {video => (
            <VideoCard
              video={video()}
              width={cardWidth()}
              onOpen={props.onOpen}
              onRemove={props.onRemove}
              removeLabel={props.removeLabel}
              watched={props.watched?.get(video().id)}
            />
          )}
        </Each>
      </View>
    </View>
  );
}
