import { Image, List, signal, Text, View } from "nsh";
import { AlertDialog, Checkbox } from "nsh/base";
import type { VideoSummary } from "lumtub-native";
import { formatAgo } from "../app/ago";
import { thumbnailFor, titleFor } from "../app/dearrow";
import { forget, forgetAll, history, HISTORY_LIMIT } from "../app/history";
import { tr } from "../app/l10n";
import { navigate } from "../app/nav";
import { Button, Icon, Notice, SearchField, space, type, VideoGrid } from "../ui";

/** The width of a picture in 选择 mode, in points (16:9). */
const PICTURE = 152;

/** The search typed, there again after a video (`PageMemory`). */
const query = signal("");

/** Watch history (lib/ui/pages/history_page.dart): the videos played on
 * this device, newest first, with a search by title or channel, each one's
 * delete button, a 选择 mode to delete several at once, the watch
 * statistics, and Clear all after a question. */
export function HistoryPage(props: { onOpen: (video: VideoSummary) => void }) {
  const selecting = signal(false);
  const selected = signal<ReadonlySet<string>>(new Set());
  const shown = () => {
    const q = query().trim().toLowerCase();
    const all = history().map((e) => e.video);
    if (!q) return all;
    return all.filter((v) => v.title.toLowerCase().includes(q) || v.channel.toLowerCase().includes(q));
  };
  const watched = () => new Map(history().map((e) => [e.video.id, formatAgo(e.at)]));
  const allSelected = () => shown().length > 0 && shown().every((v) => selected().has(v.id));
  const toggle = (id: string) => {
    const next = new Set(selected());
    if (!next.delete(id)) next.add(id);
    selected.set(next);
  };
  const stopSelecting = () => {
    selecting.set(false);
    selected.set(new Set());
  };
  const deleteSelected = () => {
    const ids = selected();
    stopSelecting();
    for (const id of ids) forget(id);
  };
  const clear = async () => {
    const answer = await AlertDialog.show({
      title: tr("Clear watch history?"),
      description: tr("All watch history saved on this device will be deleted. This can't be undone."),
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
      <View style={{ flexDirection: "row", alignItems: "center", gap: space.md, flexWrap: "wrap" }}>
        <View style={{ flex: 1, gap: 2, minWidth: 200 }}>
          <Text role="header" class="text-foreground font-display" style={{ fontSize: type.heading, fontWeight: "700" }}>
            {tr("Watch history")}
          </Text>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
            {selecting() ? tr("{0} selected", selected().size) : tr("{0} videos · Saved on this device only", history().length)}
          </Text>
        </View>
        <If
          when={selecting()}
          else={
            <View style={{ flexDirection: "row", gap: space.xs }}>
              <Button label={tr("Watch statistics")} icon="chartLineUp" variant="ghost" onPress={() => navigate({ name: "watchStats" })} />
              <Button label={tr("Select")} icon="listChecks" variant="ghost" onPress={() => selecting.set(true)} />
              <Button label={tr("Clear all")} icon="trashSimple" variant="ghost" disabled={history().length === 0} onPress={() => void clear()} />
            </View>
          }
        >
          <View style={{ flexDirection: "row", gap: space.xs }}>
            <Button
              label={allSelected() ? tr("Untick all") : tr("Tick all")}
              variant="ghost"
              disabled={shown().length === 0}
              onPress={() => selected.set(allSelected() ? new Set() : new Set(shown().map((v) => v.id)))}
            />
            <Button label={tr("Delete selected")} icon="trash" variant="primary" disabled={selected().size === 0} onPress={deleteSelected} />
            <Button label={tr("Done")} variant="ghost" onPress={stopSelecting} />
          </View>
        </If>
      </View>
      <View style={{ maxWidth: 420 }}>
        <SearchField value={query()} placeholder={tr("Search history by title or channel")} onChange={(v) => query.set(v)} />
      </View>
    </View>
  );
  const nothingFound = (
    <If when={shown().length === 0}>
      <Notice icon="magnifyingGlassMinus" title={tr("No matching history")} detail={tr("Try other keywords.")} />
    </If>
  );
  return (
    <View style={{ flex: 1 }}>
      <If when={history().length === 0}>
        <Notice icon="clockCounterClockwise" title={tr("No watch history yet")} detail={tr("Played videos are saved on this device, up to {0} entries.", HISTORY_LIMIT)} />
      </If>
      <If when={history().length > 0 && !selecting()}>
        <VideoGrid
          videos={shown()}
          onOpen={props.onOpen}
          onRemove={(video) => forget(video.id)}
          removeLabel={tr("Delete from history")}
          watched={watched()}
          header={header}
          footer={nothingFound}
        />
      </If>
      <If when={history().length > 0 && selecting()}>
        <List each={shown()} keyExtractor={(v) => v.id} header={header} footer={nothingFound} style={{ flex: 1 }} contentClass="px-6 pb-6">
          {(video) => <SelectRow video={video()} selected={selected().has(video().id)} onToggle={() => toggle(video().id)} />}
        </List>
      </If>
    </View>
  );
}

/** One history entry in 选择 mode: a checkbox, the picture and the title
 * (`_SelectRow`); pressing anywhere on it ticks it. */
function SelectRow(props: { video: VideoSummary; selected: boolean; onToggle: () => void }) {
  return (
    <Checkbox
      checked={props.selected}
      accessibilityLabel={titleFor(props.video)}
      onChange={props.onToggle}
      class="rounded-(--radius-lg) hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
      style={{ flexDirection: "row", alignItems: "center", gap: space.md, paddingVertical: space.xs, paddingLeft: space.sm }}
      indicatorClass="w-[18px] h-[18px] rounded-sm border-2 border-muted-foreground checked:bg-primary checked:border-primary items-center justify-center"
      indicator={
        <If when={props.selected}>
          <Icon name="check" size={14} tone="primary-foreground" />
        </If>
      }
    >
      <View class="bg-muted" style={{ width: PICTURE, height: (PICTURE * 9) / 16, borderRadius: 8, overflow: "hidden" }}>
        <Image src={thumbnailFor(props.video)} accessible={false} style={{ width: "100%", height: "100%", objectFit: "cover" }} />
      </View>
      <View style={{ flex: 1, gap: space.xs }}>
        <Text class="text-foreground" style={{ fontSize: type.body, fontWeight: "500", numberOfLines: 2 }}>
          {titleFor(props.video)}
        </Text>
        <Text class="text-muted-foreground" style={{ fontSize: type.caption, numberOfLines: 1 }}>
          {props.video.channel || tr("YouTube")}
        </Text>
      </View>
    </Checkbox>
  );
}
