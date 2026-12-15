import { Image, List, openUrl, Text, View } from "nsh";
import type { ChannelSummary, PostSummary, VideoSummary } from "lumtub-native";
import { tr } from "../app/l10n";
import { Button, Icon, VideoRow, space, type } from "../ui";
import type { ListOf } from "./feed";

/** The widest a post is shown, in points. */
const POST_WIDTH = 720;
/** The height of a post's pictures, in points (`_PostCard`). */
const PICTURE = 240;

/** A channel's community post (lib/ui/pages/channel_page.dart
 * `_PostCard`): who and when, its text, pictures, poll and video, its
 * likes and comments, and View in browser. */
function PostCard(props: { post: PostSummary; channel: ChannelSummary; onOpen: (video: VideoSummary) => void }) {
  return (
    <View class="bg-card border border-border rounded-(--radius-lg)" style={{ maxWidth: POST_WIDTH, padding: space.lg, gap: space.sm, marginBottom: space.md }}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: space.sm }}>
        <Text class="text-foreground" style={{ fontSize: type.body, fontWeight: "600", flexShrink: 1, numberOfLines: 1 }}>
          {props.channel.name}
        </Text>
        <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
          {props.post.published}
        </Text>
      </View>
      <If when={props.post.text}>
        <Text class="text-foreground" style={{ fontSize: type.body, lineHeight: 21 }}>
          {props.post.text}
        </Text>
      </If>
      <If when={props.post.images.length > 0}>
        <View style={{ flexDirection: "row", flexWrap: "wrap", gap: space.sm }}>
          <Each of={props.post.images}>
            {(src) => <Image src={src()} accessible={false} class="bg-muted rounded-(--radius-thumbnail)" style={{ height: PICTURE, width: PICTURE, objectFit: "cover" }} />}
          </Each>
        </View>
      </If>
      <Each of={props.post.poll}>
        {(choice) => (
          <Text class="text-foreground border border-border rounded-(--radius)" style={{ paddingHorizontal: space.md, paddingVertical: space.sm, fontSize: type.body }}>
            {choice()}
          </Text>
        )}
      </Each>
      <If when={props.post.video}>{(video) => <VideoRow video={video()} onOpen={props.onOpen} />}</If>
      <View style={{ flexDirection: "row", alignItems: "center", gap: space.lg }}>
        <View style={{ flexDirection: "row", alignItems: "center", gap: space.xs }}>
          <Icon name="thumbsUp" size={16} tone="muted-foreground" />
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{props.post.likes}</Text>
        </View>
        <View style={{ flexDirection: "row", alignItems: "center", gap: space.xs }}>
          <Icon name="chatCircle" size={16} tone="muted-foreground" />
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{props.post.comments || tr("Comments")}</Text>
        </View>
        <View style={{ flex: 1 }} />
        <Button
          label={tr("View in browser")}
          icon="arrowSquareOut"
          variant="ghost"
          size="sm"
          onPress={() => void openUrl(`https://www.youtube.com/post/${encodeURIComponent(props.post.id)}`)}
        />
      </View>
    </View>
  );
}

/** The posts of [channel] as a list for a paged feed. */
export function postList(channel: () => ChannelSummary, onOpen: (video: VideoSummary) => void): ListOf<PostSummary> {
  return (posts, onEnd, header, footer) => (
    <List each={posts()} keyExtractor={(p) => p.id} onLoadMore={onEnd} header={header} footer={footer} style={{ flex: 1 }} contentClass="px-6 pb-6">
      {(post) => <PostCard post={post()} channel={channel()} onOpen={onOpen} />}
    </List>
  );
}
