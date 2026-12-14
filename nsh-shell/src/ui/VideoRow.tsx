import { Image, Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import type { VideoSummary } from "lumtub-native";
import { space, type } from "./tokens";

/** The width of a row's picture, in points (16:9). */
const PICTURE = 168;

/** A video in a list: picture, title, channel and details; pressing it
 * opens the video. */
export function VideoRow(props: { video: VideoSummary; onOpen: (video: VideoSummary) => void }) {
  return (
    <BaseButton
      accessibilityLabel={`${props.video.title}, ${props.video.channel}, ${props.video.details}`}
      onPress={() => props.onOpen(props.video)}
      class="rounded-(--radius-lg) hover:bg-accent active:bg-accent/80 focus-visible:ring-2 focus-visible:ring-ring"
      style={{ flexDirection: "row", gap: space.md, padding: space.sm, alignItems: "flex-start" }}
    >
      <Image
        src={props.video.thumbnail}
        accessible={false}
        class="bg-muted rounded-(--radius-thumbnail)"
        style={{ width: PICTURE, height: (PICTURE * 9) / 16, objectFit: "cover" }}
      />
      <View style={{ flex: 1, gap: space.xs, paddingTop: 2 }}>
        <Text class="text-foreground" style={{ fontSize: type.title, fontWeight: "600", numberOfLines: 2 }}>
          {props.video.title}
        </Text>
        <Text class="text-muted-foreground" style={{ fontSize: type.body, numberOfLines: 1 }}>
          {props.video.channel}
        </Text>
        <Text class={props.video.live ? "text-primary" : "text-muted-foreground"} style={{ fontSize: type.caption }}>
          {props.video.details}
        </Text>
      </View>
    </BaseButton>
  );
}
