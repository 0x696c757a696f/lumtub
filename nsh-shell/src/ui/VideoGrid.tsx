import { type JSX, List, signal, Text, View } from "nsh";
import type { VideoSummary } from "lumtub-native";
import { VideoCard } from "./VideoCard";
import { space, type } from "./tokens";

/** The narrowest card, in points (the Flutter app's `cardWidth`), and the
 * gap between cards: its grid (lib/ui/video_card.dart `VideoGrid`). */
export const minCardWidth = signal(250);
const GAP = 16;

/** Cards in rows as wide as the page allows; rows load as they scroll in,
 * and [onEnd] asks for more near the end. */
export function VideoGrid(props: {
  videos: VideoSummary[];
  onOpen: (video: VideoSummary) => void;
  onEnd?: () => void;
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
  /** Why each video is there, by id (the home feed's reasons). */
  reasons?: Map<string, string>;
  /** When each video was watched, by id, on a line under its card. */
  watched?: Map<string, string>;
  header?: JSX.Element;
  footer?: JSX.Element;
}) {
  const width = signal(0);
  const columns = () => Math.max(1, Math.floor((width() + GAP) / (minCardWidth() + GAP)));
  const cardWidth = () => (width() - GAP * (columns() - 1)) / columns();
  const rows = () => {
    const out: VideoSummary[][] = [];
    for (let i = 0; i < props.videos.length; i += columns()) out.push(props.videos.slice(i, i + columns()));
    return out;
  };
  return (
    <View style={{ flex: 1 }} onLayout={(e) => width.set(Math.max(0, e.bounds.size.width - space.xl * 2))}>
      <List
        each={rows()}
        keyExtractor={(row) => row.map((v) => v.id).join()}
        onLoadMore={props.onEnd}
        header={props.header}
        footer={props.footer}
        style={{ flex: 1 }}
        contentClass="px-6 pb-6"
      >
        {(row) => (
          <View style={{ flexDirection: "row", gap: GAP, paddingBottom: space.lg }}>
            <Each of={row()} key={(v: VideoSummary) => v.id}>
              {(video) => (
                <VideoCard
                  video={video()}
                  width={cardWidth()}
                  onOpen={props.onOpen}
                  onRemove={props.onRemove}
                  removeLabel={props.removeLabel}
                  reason={props.reasons?.get(video().id)}
                  watched={props.watched?.get(video().id)}
                />
              )}
            </Each>
          </View>
        )}
      </List>
    </View>
  );
}

/** A titled row of cards above a grid, as many as fit in one row (the
 * Flutter app's home `PageHeader` + `SliverVideoGrid`): Continue watching,
 * Recently watched. [action] sits at the title's end. */
export function VideoShelf(props: {
  title: string;
  subtitle?: string;
  videos: VideoSummary[];
  onOpen: (video: VideoSummary) => void;
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
  action?: JSX.Element;
}) {
  const width = signal(0);
  const columns = () => Math.max(1, Math.floor((width() + GAP) / (minCardWidth() + GAP)));
  const cardWidth = () => (width() - GAP * (columns() - 1)) / columns();
  return (
    <View style={{ paddingTop: space.lg, gap: space.md }} onLayout={(e) => width.set(e.bounds.size.width)}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: space.md }}>
        <View style={{ flex: 1, gap: 2 }}>
          <Text role="header" class="text-foreground font-display" style={{ fontSize: type.title, fontWeight: "700" }}>
            {props.title}
          </Text>
          <If when={props.subtitle}>
            <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
              {props.subtitle}
            </Text>
          </If>
        </View>
        {props.action}
      </View>
      <View style={{ flexDirection: "row", gap: GAP, paddingBottom: space.sm }}>
        <Each of={props.videos.slice(0, columns())} key={(v: VideoSummary) => v.id}>
          {(video) => <VideoCard video={video()} width={cardWidth()} onOpen={props.onOpen} onRemove={props.onRemove} removeLabel={props.removeLabel} />}
        </Each>
      </View>
    </View>
  );
}
