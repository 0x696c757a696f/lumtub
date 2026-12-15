import { signal, Text, View } from "nsh";
import { AlertDialog } from "nsh/base";
import type { VideoSummary } from "lumtub-native";
import { forget, forgetAll, history, HISTORY_LIMIT } from "../app/history";
import { tr } from "../app/l10n";
import { Button, Notice, SearchField, space, type, VideoGrid } from "../ui";

/** Watch history (lib/ui/pages/history_page.dart): the videos played on
 * this device, newest first, with a search by title or channel, each one's
 * delete button, and Clear all after a question. */
export function HistoryPage(props: { onOpen: (video: VideoSummary) => void }) {
  const query = signal("");
  const shown = () => {
    const q = query().trim().toLowerCase();
    const all = history().map((e) => e.video);
    if (!q) return all;
    return all.filter((v) => v.title.toLowerCase().includes(q) || v.channel.toLowerCase().includes(q));
  };
  const clear = async () => {
    const answer = await AlertDialog.show({
      title: tr("Clear watch history?"),
      actions: [
        { id: "cancel", label: tr("Cancel"), role: "cancel" },
        { id: "clear", label: tr("Clear all"), role: "destructive" },
      ],
      closeOnEscape: true,
    });
    if (answer.action === "clear") forgetAll();
  };
  const header = (
    <View style={{ paddingTop: space.lg, paddingBottom: space.lg, gap: space.md }}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: space.md }}>
        <View style={{ flex: 1, gap: 2 }}>
          <Text role="header" class="text-foreground font-display" style={{ fontSize: type.heading, fontWeight: "700" }}>
            {tr("Watch history")}
          </Text>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
            {tr("{0} videos · Saved on this device only", history().length)}
          </Text>
        </View>
        <Button label={tr("Clear all")} icon="trashSimple" variant="ghost" disabled={history().length === 0} onPress={() => void clear()} />
      </View>
      <View style={{ maxWidth: 420 }}>
        <SearchField value={query()} placeholder={tr("Search history by title or channel")} onChange={(v) => query.set(v)} onSubmit={() => {}} />
      </View>
    </View>
  );
  return (
    <View style={{ flex: 1 }}>
      <If when={history().length === 0}>
        <Notice icon="clockCounterClockwise" title={tr("No watch history yet")} detail={tr("Played videos are saved on this device, up to {0} entries.", HISTORY_LIMIT)} />
      </If>
      <If when={history().length > 0}>
        <VideoGrid
          videos={shown()}
          onOpen={props.onOpen}
          onRemove={(video) => forget(video.id)}
          removeLabel={tr("Delete from history")}
          header={header}
          footer={
            <If when={shown().length === 0}>
              <Notice icon="magnifyingGlassMinus" title={tr("No matching history")} detail={tr("Try other keywords.")} />
            </If>
          }
        />
      </If>
    </View>
  );
}
