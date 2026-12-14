import { YouTube, type VideoSummary } from "lumtub-native";
import { Notice } from "../ui";
import { Feed } from "./feed";
import { language, tr } from "../app/l10n";

/** The results of [query], as a grid; more load at the end. */
export function SearchResults(props: { query: string; onOpen: (video: VideoSummary) => void }) {
  return (
    <Feed
      key={`search:${language()}:${props.query}`}
      first={() => YouTube.search(props.query, null, language())}
      next={(_, token) => (token ? YouTube.search(props.query, token, language()) : null)}
      onOpen={props.onOpen}
      empty={<Notice icon="magnifyingGlass" title={tr("Nothing found")} detail={tr("Try other keywords.")} />}
    />
  );
}
