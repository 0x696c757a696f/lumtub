import { Image, Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import type { VideoSummary } from "lumtub-native";
import { Button } from "./Button";
import { space } from "./tokens";
import { WithVideoMenu } from "./VideoMenu";
import { WatchedBar } from "./WatchedBar";
import { tr } from "../app/l10n";
import { thumbnailFor, titleFor } from "../app/dearrow";

/** The live badge's red, the Flutter app's (lib/ui/video_card.dart). */
const LIVE_RED = "#cc0000";

/** Views, or people watching a live stream, in the language shown. */
export function audience(video: VideoSummary): string {
  if (!video.count) return "";
  return tr(video.live ? "{0} watching" : "{0} views", video.count);
}

/** A video in a grid, as the Flutter app's `VideoCard`
 * (lib/ui/video_card.dart): the picture with its length, the title on two
 * lines, then the channel and views. */
export function VideoCard(props: {
  video: VideoSummary;
  width: number;
  onOpen: (video: VideoSummary) => void;
  /** Takes the video off the list (the history's "Delete from history"),
   * from a button over the picture's corner. */
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
}) {
  const meta = () => [props.video.channel, audience(props.video)].filter((part) => part).join(" · ");
  const badge = () => (props.video.live ? tr("Live now") : props.video.length);
  return (
    <WithVideoMenu video={props.video} width={props.width}>
    <View class="group" style={{ width: props.width }}>
    <BaseButton
      accessibilityLabel={[titleFor(props.video), props.video.channel, badge(), audience(props.video)].filter((part) => part).join(", ")}
      onPress={() => props.onOpen(props.video)}
      class="group rounded-(--radius-lg) focus-visible:ring-2 focus-visible:ring-ring"
      style={{ width: props.width, gap: space.sm, paddingBottom: space.sm }}
    >
      <View class="bg-muted rounded-(--radius-thumbnail)" style={{ width: props.width, height: (props.width * 9) / 16, overflow: "hidden" }}>
        <Image
          src={thumbnailFor(props.video)}
          accessible={false}
          class="transition-transform duration-200 motion-reduce:transition-none group-hover:scale-105"
          style={{ width: "100%", height: "100%", objectFit: "cover" }}
        />
        <WatchedBar id={props.video.id} />
        <If when={badge()}>
          <View
            style={{
              position: "absolute",
              right: 6,
              bottom: 6,
              borderRadius: 4,
              paddingHorizontal: 4,
              paddingVertical: 1,
              backgroundColor: props.video.live ? LIVE_RED : "rgba(0, 0, 0, 0.8)",
            }}
          >
            <Text class="font-mono" style={{ color: "#ffffff", fontSize: 12, fontWeight: "600", fontVariant: ["tabular-nums"] }}>{badge()}</Text>
          </View>
        </If>
      </View>
      <View style={{ paddingHorizontal: 2, gap: space.xs }}>
        <Text class="text-foreground" style={{ fontSize: 14, lineHeight: 19, fontWeight: "500", numberOfLines: 2 }}>
          {titleFor(props.video)}
        </Text>
        <Text class="text-muted-foreground" style={{ fontSize: 12, numberOfLines: 1 }}>
          {meta()}
        </Text>
      </View>
    </BaseButton>
    <If when={props.onRemove}>
      {(remove) => (
        <View class="opacity-0 group-hover:opacity-100 focus-within:opacity-100" style={{ position: "absolute", top: 6, right: 6, borderRadius: 6, backgroundColor: "rgba(0, 0, 0, 0.6)" }}>
          <Button label={props.removeLabel ?? tr("Remove")} icon="x" iconOnly variant="video" size="sm" onPress={() => remove()(props.video)} />
        </View>
      )}
    </If>
    </View>
    </WithVideoMenu>
  );
}
