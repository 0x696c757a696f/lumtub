import { YouTube, type VideoSummary } from "lumtub-native";
import { Notice } from "../ui";
import { Feed } from "./feed";
import { language, tr } from "../app/l10n";

/** Each run's home feed starts somewhere else in the topics. */
const seed = Math.floor(Date.now() / 1000) % 100_000;

/** The home page: before there is any history, the Flutter app's start
 * topics (assets/search_phrases.json), a few at a time. */
export function HomePage(props: { onOpen: (video: VideoSummary) => void }) {
  return (
    <Feed
      key={`home:${language()}`}
      first={() => YouTube.home(seed, 0, language())}
      next={(page) => (page < 20 ? YouTube.home(seed, page, language()) : null)}
      onOpen={props.onOpen}
      empty={<Notice icon="house" title={tr("Nothing found")} />}
    />
  );
}
