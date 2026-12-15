import { effect, Image, signal, Text, untracked, View } from "nsh";
import { YouTube, type ChannelSummary, type VideoSummary } from "lumtub-native";
import { follow, follows, isFollowing, unfollow } from "../app/follows";
import { language, tr, trMessage } from "../app/l10n";
import { navigate } from "../app/nav";
import { feedError, feedLoading, feedVideos, openFeed, refreshFeed } from "../app/feed";
import { Button, Notice, Spinner, space, type, VideoGrid } from "../ui";
import { Feed } from "./feed";

/** The size of a channel's picture in its page's header, in points. */
const AVATAR = 72;

/** Follow or Following for [channel], kept on this device. */
export function FollowButton(props: { channel: ChannelSummary }) {
  const status = signal("");
  const toggle = () => {
    if (isFollowing(props.channel.id)) {
      unfollow(props.channel.id);
      status.set(tr("Unfollowed"));
    } else {
      follow(props.channel);
      status.set(tr('Followed. New videos will appear in "Subscriptions"'));
    }
  };
  return (
    <View style={{ flexDirection: "row", alignItems: "center", gap: space.sm }}>
      <Button
        label={isFollowing(props.channel.id) ? tr("Following") : tr("Follow")}
        icon={isFollowing(props.channel.id) ? "check" : "plus"}
        variant={isFollowing(props.channel.id) ? "secondary" : "primary"}
        onPress={toggle}
      />
      <If when={status()}>
        <Text role="status" class="text-muted-foreground" style={{ fontSize: type.caption }}>
          {status()}
        </Text>
      </If>
    </View>
  );
}

/** Opens [channel]'s page. */
export function openChannel(channel: ChannelSummary): void {
  navigate({ name: "channel", channel });
}

/** A channel's page (lib/ui/pages/channel_page.dart): its picture, name and
 * subscribers, Follow, and its uploads newest first, more as they scroll in. */
export function ChannelView(props: { channel: ChannelSummary; onOpen: (video: VideoSummary) => void }) {
  const known = signal<ChannelSummary>(props.channel);
  const header = () => (
    <View style={{ flexDirection: "row", alignItems: "center", gap: space.lg, paddingTop: space.lg, paddingBottom: space.lg }}>
      <View class="bg-muted rounded-full" style={{ width: AVATAR, height: AVATAR, overflow: "hidden" }}>
        <If when={known().avatar}>
          <Image src={known().avatar} accessible={false} style={{ width: "100%", height: "100%", objectFit: "cover" }} />
        </If>
      </View>
      <View style={{ flex: 1, gap: space.xs }}>
        <Text role="header" class="text-foreground font-display" style={{ fontSize: type.heading, fontWeight: "700", numberOfLines: 1 }}>
          {known().name || tr("YouTube")}
        </Text>
        <If when={known().subscribers}>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
            {tr("{0} subscribers", known().subscribers)}
          </Text>
        </If>
        <FollowButton channel={known()} />
      </View>
    </View>
  );
  return (
    <Feed
      key={`channel:${props.channel.id}:${language()}`}
      first={async () => {
        const page = await YouTube.channel(props.channel.id, null, language());
        known.set({ ...page.channel, name: page.channel.name || props.channel.name, avatar: page.channel.avatar || props.channel.avatar });
        return page;
      }}
      next={(_, continuation) => (continuation ? YouTube.channel(props.channel.id, continuation, language()) : null)}
      onOpen={props.onOpen}
      header={header}
      empty={<Notice icon="filmReel" title={tr("Nothing found")} />}
    />
  );
}

/** Subscriptions (lib/ui/pages/subscriptions_page.dart, signed out): the
 * channels followed on this device and their latest videos, newest first. */
export function SubscriptionsPage(props: { onOpen: (video: VideoSummary) => void }) {
  // Read again only as Settings' "Refresh automatically" says.
  effect(() => {
    follows();
    language();
    untracked(openFeed);
  });
  const header = (
    <View style={{ paddingTop: space.lg, paddingBottom: space.lg, gap: space.md }}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: space.md }}>
        <View style={{ flex: 1, gap: 2 }}>
          <Text role="header" class="text-foreground font-display" style={{ fontSize: type.heading, fontWeight: "700" }}>
            {tr("Subscriptions")}
          </Text>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
            {tr("{0} channels · Saved on this device only", follows().length)}
          </Text>
        </View>
        <Button label={tr("Refresh")} icon="arrowClockwise" variant="ghost" disabled={feedLoading()} onPress={() => void refreshFeed()} />
      </View>
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: space.sm }}>
        <Each of={follows()} key={(c: ChannelSummary) => c.id}>
          {(channel) => <Button label={channel().name} variant="secondary" size="sm" onPress={() => openChannel(channel())} />}
        </Each>
      </View>
    </View>
  );
  return (
    <View style={{ flex: 1 }}>
      <If when={follows().length === 0}>
        <Notice
          icon="stack"
          title={tr("No followed channels yet")}
          detail={tr('Tap "Follow" on a player or channel page, and the channel\'s new videos will show up here. You can also sign in with Google to import your YouTube subscriptions. Your follow list is stored only on this device.')}
        />
      </If>
      <If when={follows().length > 0}>
        <If when={!feedError()} else={<Notice icon="warningCircle" title={trMessage(feedError())} action={{ label: tr("Retry"), icon: "arrowClockwise", onPress: () => void refreshFeed() }} />}>
          <VideoGrid
            videos={feedVideos()}
            onOpen={props.onOpen}
            header={header}
            footer={
              <If when={feedLoading()}>
                <View style={{ padding: space.xl, alignItems: "center" }}>
                  <Spinner label={tr("Loading…")} />
                </View>
              </If>
            }
          />
        </If>
      </If>
    </View>
  );
}
