import { Scroll, View } from "nsh";
import { YouTube, type VideoSummary } from "lumtub-native";
import { forget, history } from "../app/history";
import { language, tr } from "../app/l10n";
import { navigate } from "../app/nav";
import { focusHome, homeContinue, homeFeed, homeRecent } from "../app/preferences";
import { forget as forgetProgress, resumeAt } from "../app/progress";
import { Button, Notice, space, VideoShelf } from "../ui";
import { Feed } from "./feed";

/** Each run's home feed starts somewhere else in the topics. */
const seed = Math.floor(Date.now() / 1000) % 100_000;
/** The most videos looked through for unfinished ones. */
const LOOK_BACK = 200;

/** The home page (lib/ui/pages/video_pages.dart `HomeFeedPage`): videos
 * left unfinished, then the last ones watched, then the feed; before there
 * is any history, the Flutter app's start topics
 * (assets/search_phrases.json), a few at a time. */
export function HomePage(props: { onOpen: (video: VideoSummary) => void }) {
  const unfinished = () =>
    homeContinue()
      ? history()
          .slice(0, LOOK_BACK)
          .map((e) => e.video)
          .filter((v) => resumeAt(v.id) > 0)
          .slice(0, 8)
      : [];
  const recent = () => (homeRecent() ? history().slice(0, 12).map((e) => e.video) : []);
  const shelves = () => (
    <View>
      <If when={unfinished().length > 0}>
        <VideoShelf
          title={tr("Continue watching")}
          subtitle={tr("Pick up where you left off")}
          videos={unfinished()}
          onOpen={props.onOpen}
          onRemove={(v) => forgetProgress(v.id)}
          removeLabel={tr("Remove from Continue watching")}
        />
      </If>
      <If when={recent().length > 0}>
        <VideoShelf
          title={tr("Recently watched")}
          subtitle={tr("From your watch history on this device")}
          videos={recent()}
          onOpen={props.onOpen}
          onRemove={(v) => forget(v.id)}
          removeLabel={tr("Remove from watch history")}
          action={<Button label={tr("View all")} variant="ghost" size="sm" onPress={() => navigate({ name: "history" })} />}
        />
      </If>
      <If when={homeFeed() && (unfinished().length > 0 || recent().length > 0)}>
        <VideoShelf title={tr("For you")} videos={[]} onOpen={props.onOpen} />
      </If>
    </View>
  );
  const focus = <Notice icon="personSimpleTaiChi" title={tr("Focus mode")} detail={tr("No videos on the home page. Search for what you want to watch, or open Subscriptions and Watch later.")} />;
  return (
    <If when={!focusHome()} else={focus}>
      <If
        when={homeFeed()}
        else={
          <If when={unfinished().length > 0 || recent().length > 0} else={<Notice icon="house" title={tr("Nothing found")} />}>
            <Scroll style={{ flex: 1 }} contentStyle={{ paddingHorizontal: space.xl, paddingBottom: space.xl }}>
              {shelves()}
            </Scroll>
          </If>
        }
      >
        <Feed
          key={`home:${language()}`}
          first={() => YouTube.home(seed, 0, language())}
          next={(page) => (page < 20 ? YouTube.home(seed, page, language()) : null)}
          onOpen={props.onOpen}
          empty={<Notice icon="house" title={tr("Nothing found")} />}
          header={shelves}
        />
      </If>
    </If>
  );
}
