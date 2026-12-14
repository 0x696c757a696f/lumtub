import { type JSX, List, resource, signal, View } from "nsh";
import { YouTube, type SearchPage, type VideoSummary } from "lumtub-native";
import { Notice, SearchField, Spinner, VideoRow, space } from "../ui";

/** The search page: a box, then the results; more load at the end of the
 * list. */
export function SearchPage(props: { onOpen: (video: VideoSummary) => void }) {
  const draft = signal("");
  const query = signal("");
  const more = signal<VideoSummary[]>([]);
  const next = signal<string | null>(null);
  const loadingMore = signal(false);

  const first = resource(() => query() || false, async (q): Promise<SearchPage> => {
    more.set([]);
    const page = await YouTube.search(q, null);
    next.set(page.continuation ?? null);
    return page;
  });

  const rows = () => [...(first()?.videos ?? []), ...more()];

  async function loadMore() {
    const token = next();
    const asked = query();
    if (!token || loadingMore()) return;
    loadingMore.set(true);
    try {
      const page = await YouTube.search(asked, token);
      if (query() !== asked) return;
      const seen = new Set(rows().map((v) => v.id));
      more.set([...more(), ...page.videos.filter((v) => !seen.has(v.id))]);
      next.set(page.continuation ?? null);
    } catch {
      next.set(null);
    } finally {
      loadingMore.set(false);
    }
  }

  return (
    <View style={{ flex: 1, padding: space.lg, gap: space.md }}>
      <SearchField
        value={draft()}
        placeholder="Search YouTube"
        autoFocus
        onChange={(value) => draft.set(value)}
        onSubmit={(text) => query.set(text.trim())}
      />
      <If
        when={query().length > 0}
        else={<Notice icon="search" title="Search for a video" detail="Type what you are looking for and press Enter." />}
      >
        <If when={!first.loading()} else={<Center><Spinner label="Searching" /></Center>}>
          <If
            when={!first.error()}
            else={
              <Notice
                icon="circle-alert"
                title="The search did not work"
                detail={message(first.error())}
                action={{ label: "Try again", icon: "rotate-cw", onPress: () => first.refetch() }}
              />
            }
          >
            <List
              each={rows()}
              keyExtractor={(video) => video.id}
              onLoadMore={loadMore}
              empty={<Notice icon="search" title="Nothing found" detail="Try other words." />}
              footer={() => (
                <If when={loadingMore()}>
                  <Center><Spinner label="Loading more" /></Center>
                </If>
              )}
              style={{ flex: 1 }}
            >
              {(video) => <VideoRow video={video()} onOpen={props.onOpen} />}
            </List>
          </If>
        </If>
      </If>
    </View>
  );
}

function Center(props: { children?: JSX.Element }) {
  return <View style={{ padding: space.xl, alignItems: "center" }}>{props.children}</View>;
}

/** The sentence a failed call rejected with. */
export function message(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
