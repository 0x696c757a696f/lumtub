import { type JSX, resource, signal, View } from "nsh";
import type { SearchPage, VideoSummary } from "lumtub-native";
import { Notice, Spinner, VideoGrid, space } from "../ui";
import { hideWatched } from "../app/filters";
import { tr, trMessage } from "../app/l10n";
import { finished } from "../app/progress";

/** A grid of videos loaded a page at a time: [first] gives the first page,
 * [next] the page after a continuation or the next numbered page. Pages
 * that come back after [key] changed are dropped. */
export function Feed(props: {
  key: string;
  first: () => Promise<SearchPage>;
  next?: (page: number, continuation: string | null) => Promise<SearchPage> | null;
  onOpen: (video: VideoSummary) => void;
  empty: JSX.Element;
  /** Above the videos; made again for each state shown. */
  header?: () => JSX.Element;
}) {
  const more = signal<VideoSummary[]>([]);
  const continuation = signal<string | null>(null);
  const pages = signal(1);
  const loadingMore = signal(false);
  const done = signal(false);

  const first = resource(
    () => props.key,
    async () => {
      more.set([]);
      pages.set(1);
      done.set(false);
      const page = await props.first();
      continuation.set(page.continuation ?? null);
      return page;
    },
  );

  const loaded = () => [...(first()?.videos ?? []), ...more()];
  /** What is shown: the loaded videos, those watched to the end left out
   * with Settings' "Hide watched videos". */
  const videos = () => (hideWatched() ? loaded().filter((v) => !finished(v.id)) : loaded());

  async function loadMore() {
    const asked = props.key;
    if (!props.next || loadingMore() || done() || first.loading()) return;
    const call = props.next(pages(), continuation());
    if (!call) return done.set(true);
    loadingMore.set(true);
    try {
      const page = await call;
      if (props.key !== asked) return;
      const seen = new Set(loaded().map((v) => v.id));
      const fresh = page.videos.filter((v) => !seen.has(v.id));
      more.set([...more(), ...fresh]);
      continuation.set(page.continuation ?? null);
      pages.set(pages() + 1);
      if (fresh.length === 0) done.set(true);
    } catch {
      done.set(true);
    } finally {
      loadingMore.set(false);
    }
  }

  /** [content] under the header, for the states without the grid. */
  const framed = (content: JSX.Element) => (
    <View style={{ flex: 1 }}>
      <If when={props.header}>
        <View style={{ paddingHorizontal: space.xl }}>{props.header?.()}</View>
      </If>
      <View style={{ flex: 1 }}>{content}</View>
    </View>
  );

  return (
    <If when={!first.loading() || videos().length > 0} else={framed(<Centered><Spinner label={tr("Loading…")} /></Centered>)}>
      <If
        when={!first.error()}
        else={framed(
          <Notice
            icon="warningCircle"
            title={trMessage(first.error())}
            action={{ label: tr("Retry"), icon: "arrowClockwise", onPress: () => first.refetch() }}
          />,
        )}
      >
        <If when={videos().length > 0} else={framed(props.empty)}>
          <VideoGrid
            videos={videos()}
            onOpen={props.onOpen}
            onEnd={loadMore}
            header={props.header?.()}
            footer={
              <If when={loadingMore()}>
                <Centered><Spinner label={tr("Loading…")} /></Centered>
              </If>
            }
          />
        </If>
      </If>
    </If>
  );
}

function Centered(props: { children?: JSX.Element }) {
  return <View style={{ flex: 1, padding: space.xl, alignItems: "center", justifyContent: "center" }}>{props.children}</View>;
}
