import { Text, View } from "nsh";
import { Select } from "nsh/base";
import type { Chapter } from "lumtub-native";
import { clock } from "../app/clock";
import { tr } from "../app/l10n";
import { space } from "../ui";

/** Back from further than this into a chapter goes to its start, as
 * YouTube does (lib/ui/player_shortcuts.dart `chapter`). */
const BACK_TO_START = 3;

/** The index of the chapter [position] is in, or -1 before the first one
 * (lib/models.dart `Chapter.indexAt`). */
export function chapterAt(chapters: Chapter[], position: number): number {
  let low = 0;
  let high = chapters.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (chapters[middle].start > position) high = middle;
    else low = middle + 1;
  }
  return low - 1;
}

/** The chapter the chapter keys go to from [position], onward when
 * [forward]; undefined when there is none that way. */
export function chapterStep(chapters: Chapter[], position: number, forward: boolean): Chapter | undefined {
  const index = chapterAt(chapters, position);
  const current = index < 0 ? undefined : chapters[index];
  if (forward) return chapters[index + 1];
  if (current && position - current.start > BACK_TO_START) return current;
  return index > 0 ? chapters[index - 1] : current;
}

/** The chapter playing, opening the list of them
 * (lib/ui/player_controls_bottom.dart `_ChapterMenu`). */
export function ChapterMenu(props: { chapters: Chapter[]; position: number; onSeek: (seconds: number) => void }) {
  const index = () => Math.max(0, chapterAt(props.chapters, props.position));
  return (
    <Select
      accessibilityLabel={tr("Chapters")}
      tooltip={tr("Chapters")}
      items={props.chapters.map((c, i) => ({ value: String(i), title: `${clock(c.start)}  ${c.title}` }))}
      value={String(index())}
      onChange={(e) => e.value && props.onSeek(props.chapters[Number(e.value)].start)}
      offset={6}
      placement="top"
      popupClass="bg-popover border border-border rounded-(--radius-lg)"
      itemClass="text-popover-foreground rounded-(--radius) hover:bg-accent aria-selected:bg-selected aria-selected:text-selected-foreground"
      trigger={
        <View class="rounded-(--radius) hover:bg-white/15" style={{ height: 34, flexShrink: 1, minWidth: 0, paddingHorizontal: space.sm, justifyContent: "center" }}>
          <Text style={{ color: "#ffffff", fontSize: 12, numberOfLines: 1 }}>{`·  ${props.chapters[index()]?.title ?? ""}  ›`}</Text>
        </View>
      }
    />
  );
}
