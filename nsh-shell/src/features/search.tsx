import { signal, View } from "nsh";
import { YouTube, type VideoSummary } from "lumtub-native";
import { Button, Choice, Notice, space, VideoGrid } from "../ui";
import { ChannelRow } from "./channel";
import { PagedList } from "./feed";
import { language, tr } from "../app/l10n";

/** The search filters (lib/search_options.dart), each with "any" first. */
const KINDS = [
  { value: "all", label: "All" },
  { value: "videos", label: "Videos" },
  { value: "shorts", label: "Shorts" },
  { value: "live", label: "Live" },
  { value: "channels", label: "Channel" },
  { value: "playlists", label: "Playlist" },
];
const SORTS = [
  { value: "relevance", label: "Relevance" },
  { value: "date", label: "Upload date" },
  { value: "views", label: "Views" },
  { value: "rating", label: "Rating" },
];
const DATES = [
  { value: "any", label: "Any time" },
  { value: "hour", label: "Last hour" },
  { value: "today", label: "Today" },
  { value: "week", label: "This week" },
  { value: "month", label: "This month" },
  { value: "year", label: "This year" },
];
const DURATIONS = [
  { value: "any", label: "Any duration" },
  { value: "short", label: "Under 4 minutes" },
  { value: "medium", label: "4–20 minutes" },
  { value: "long", label: "Over 20 minutes" },
];

const translated = (items: { value: string; label: string }[]) => items.map((i) => ({ value: i.value, title: tr(i.label) }));

/** The results of [query] under the search filters
 * (lib/ui/pages/video_pages.dart `SearchResultsPage`): the channels found
 * first, then the playlists and videos in a grid; more load at the end. */
export function SearchResults(props: { query: string; onOpen: (video: VideoSummary) => void }) {
  const kind = signal("all");
  const sort = signal("relevance");
  const date = signal("any");
  const duration = signal("any");
  const ask = (token: string | null) => YouTube.searchFiltered(props.query, kind(), sort(), date(), duration(), token, language());
  const header = () => (
    <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "center", gap: space.sm, paddingTop: space.lg, paddingBottom: space.lg }}>
      <Each of={KINDS}>
        {(k) => (
          <Button label={tr(k().label)} size="sm" variant={kind() === k().value ? "primary" : "secondary"} active={kind() === k().value} onPress={() => kind.set(k().value)} />
        )}
      </Each>
      <View style={{ width: space.md }} />
      <Choice label={tr("Sort")} items={translated(SORTS)} value={sort()} onChange={(v) => sort.set(v)} />
      <Choice label={tr("Upload date")} items={translated(DATES)} value={date()} onChange={(v) => date.set(v)} />
      <Choice label={tr("Duration")} items={translated(DURATIONS)} value={duration()} onChange={(v) => duration.set(v)} />
    </View>
  );
  return (
    <PagedList
      key={`search:${language()}:${props.query}:${kind()}:${sort()}:${date()}:${duration()}`}
      first={() => ask(null)}
      next={(_, token) => (token ? ask(token) : null)}
      items={(page) => page.videos}
      list={(found, onEnd, top, footer) => (
        <VideoGrid
          videos={found().filter((v) => v.kind !== "channel")}
          onOpen={props.onOpen}
          onEnd={onEnd}
          header={
            <View>
              {top}
              <Each of={found().filter((v) => v.kind === "channel")} key={(c: VideoSummary) => c.id}>
                {(c) => <ChannelRow result={c()} />}
              </Each>
            </View>
          }
          footer={footer}
        />
      )}
      header={header}
      empty={<Notice icon="magnifyingGlass" title={tr("Nothing found")} detail={tr("Try other keywords.")} />}
    />
  );
}
