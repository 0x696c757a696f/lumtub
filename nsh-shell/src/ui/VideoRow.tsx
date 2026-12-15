import { Image, Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import type { VideoSummary } from "lumtub-native";
import { space, type } from "./tokens";
import { WithVideoMenu } from "./VideoMenu";
import { WatchedBar } from "./WatchedBar";
import { tr } from "../app/l10n";
import { audience } from "./VideoCard";
import { thumbnailFor, titleFor } from "../app/dearrow";

/** The width of a row's picture, in points (16:9). */
const PICTURE = 168;

/** A video in a list: picture, title, channel and details; pressing it
 * opens the video. */
export function VideoRow(props: { video: VideoSummary; onOpen: (video: VideoSummary) => void }) {
  const details = () =>
    [props.video.live ? tr("Live now") : props.video.length, audience(props.video)].filter((part) => part).join(" · ");
  return (
    <WithVideoMenu video={props.video}>
    <BaseButton
      accessibilityLabel={[titleFor(props.video), props.video.channel, details()].filter((part) => part).join(", ")}
      onPress={() => props.onOpen(props.video)}
      class="rounded-(--radius-lg) hover:bg-accent active:bg-accent/80 focus-visible:ring-2 focus-visible:ring-ring"
      style={{ flexDirection: "row", gap: space.md, padding: space.sm, alignItems: "flex-start" }}
    >
      <View class="bg-muted rounded-(--radius-thumbnail)" style={{ width: PICTURE, height: (PICTURE * 9) / 16, overflow: "hidden" }}>
        <Image src={thumbnailFor(props.video)} accessible={false} style={{ width: "100%", height: "100%", objectFit: "cover" }} />
        <WatchedBar id={props.video.id} />
      </View>
      <View style={{ flex: 1, gap: space.xs, paddingTop: 2 }}>
        <Text class="text-foreground" style={{ fontSize: type.title, fontWeight: "600", numberOfLines: 2 }}>
          {titleFor(props.video)}
        </Text>
        <Text class="text-muted-foreground" style={{ fontSize: type.body, numberOfLines: 1 }}>
          {props.video.channel}
        </Text>
        <Text class={props.video.live ? "text-primary" : "text-muted-foreground"} style={{ fontSize: type.caption }}>
          {details()}
        </Text>
      </View>
    </BaseButton>
    </WithVideoMenu>
  );
}
