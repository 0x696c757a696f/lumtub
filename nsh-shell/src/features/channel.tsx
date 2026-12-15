import { effect, Image, type JSX, Scroll, signal, Text, untracked, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { YouTube, type ChannelSummary, type VideoSummary } from "lumtub-native";
import { follow, follows, isFollowing, unfollow } from "../app/follows";
import { language, tr, trMessage } from "../app/l10n";
import { navigate } from "../app/nav";
import { feedError, feedLoading, feedVideos, openFeed, refreshFeed } from "../app/feed";
import { say } from "../app/say";
import { Button, Icon, Modal, Notice, SearchField, SideRail, Spinner, space, type, VideoGrid } from "../ui";
import { WIDE_LAYOUT } from "./explore";
import { exportFollows, importFollows } from "./follow-import";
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

/** The subscription rail's narrowest and widest, in points
 * (`_ChannelStrip.railWidth`). */
const RAIL_MIN = 92;
const RAIL_MAX = 360;
/** How many channels the rail or the row holds; the rest are in the full
 * list (`_ChannelStrip.shown`). */
const SHOWN = 60;
/** The rail's width, kept while the app runs (`PageMemory`). */
const railWidth = signal(RAIL_MIN);
/** The channel the feed is narrowed to. */
const narrowed = signal<ChannelSummary | null>(null);

/** A channel's round picture, its initial while there is none. */
function Avatar(props: { channel: ChannelSummary; size: number }) {
  return (
    <View class="bg-muted rounded-full" style={{ width: props.size, height: props.size, overflow: "hidden", alignItems: "center", justifyContent: "center" }}>
      <If when={props.channel.avatar} else={<Text class="text-muted-foreground" style={{ fontSize: props.size / 2.4 }}>{(props.channel.name || "?").slice(0, 1)}</Text>}>
        <Image src={props.channel.avatar} accessible={false} style={{ width: "100%", height: "100%", objectFit: "cover" }} />
      </If>
    </View>
  );
}

/** One channel in the rail or the row: its picture ringed when chosen, or
 * red with a Live tag while it streams (`_StripItem`). */
function StripItem(props: { label: string; width: number; selected: boolean; live?: boolean; picture: JSX.Element; onPress: () => void }) {
  return (
    <BaseButton
      accessibilityLabel={props.label}
      accessibilityState={{ selected: props.selected }}
      tooltip={props.label}
      onPress={props.onPress}
      class="hover:bg-accent rounded-(--radius)"
      style={{ width: props.width, paddingVertical: space.xs, alignItems: "center", gap: space.xs }}
    >
      <View class={`rounded-full border-2 ${props.selected ? "border-primary" : props.live ? "border-[#cc0000]" : "border-transparent"}`} style={{ padding: 2 }}>
        {props.picture}
      </View>
      <If when={props.live}>
        <Text class="bg-[#cc0000] text-white rounded-sm" style={{ marginTop: -10, paddingHorizontal: 4, fontSize: 11, fontWeight: "700" }}>
          {tr("Live")}
        </Text>
      </If>
      <Text
        class={props.selected ? "text-primary" : "text-muted-foreground"}
        style={{ fontSize: type.caption, fontWeight: props.selected ? "600" : "400", textAlign: "center", paddingHorizontal: 4, numberOfLines: props.width > 100 ? 2 : 1 }}
      >
        {props.label}
      </Text>
    </BaseButton>
  );
}

/** The followed channels down the left of a wide page or across the top
 * of a narrow one, All first and the full list last (`_ChannelStrip`). */
function ChannelStrip(props: { vertical: boolean; itemWidth: number; live: Set<string>; onShowAll: () => void }) {
  const ordered = () => {
    const picked = narrowed();
    const first = follows().slice(0, SHOWN);
    return picked && !first.some((c) => c.id === picked.id) ? [picked, ...first.slice(0, SHOWN - 1)] : first;
  };
  const icon = (name: "stackSimple" | "listMagnifyingGlass") => (
    <View class="bg-muted rounded-full" style={{ width: 44, height: 44, alignItems: "center", justifyContent: "center" }}>
      <Icon name={name} size={22} fill={name === "stackSimple"} tone="muted-foreground" />
    </View>
  );
  const items = (
    <>
      <StripItem label={tr("All")} width={props.itemWidth} selected={!narrowed()} picture={icon("stackSimple")} onPress={() => narrowed.set(null)} />
      <Each of={ordered()} key={(c: ChannelSummary) => c.id}>
        {(c) => (
          <StripItem
            label={c().name || c().id}
            width={props.itemWidth}
            selected={narrowed()?.id === c().id}
            live={props.live.has(c().id)}
            picture={<Avatar channel={c()} size={44} />}
            onPress={() => narrowed.set(narrowed()?.id === c().id ? null : c())}
          />
        )}
      </Each>
    </>
  );
  const showAll = <StripItem label={tr("Show all {0}", follows().length)} width={props.itemWidth} selected={false} picture={icon("listMagnifyingGlass")} onPress={props.onShowAll} />;
  return (
    <If
      when={props.vertical}
      else={
        <View style={{ flexDirection: "row", alignItems: "center" }}>
          <Scroll horizontal style={{ flex: 1 }}>
            <View style={{ flexDirection: "row" }}>{items}</View>
          </Scroll>
          {showAll}
        </View>
      }
    >
      <View style={{ flex: 1 }}>
        <Scroll style={{ flex: 1, paddingTop: space.sm, paddingHorizontal: 6 }}>{items}</Scroll>
        <View class="border-t border-border" style={{ paddingHorizontal: 6 }}>
          {showAll}
        </View>
      </View>
    </If>
  );
}

/** Every followed channel, searched by name: a pick narrows the page to
 * it, the arrow opens its page (`_AllChannels`). */
function AllChannels(props: { onClose: () => void }) {
  const query = signal("");
  const matches = () => follows().filter((c) => c.name.toLowerCase().includes(query().trim().toLowerCase()));
  return (
    <Modal open width={520} title={tr("Show all {0}", follows().length)} onClose={props.onClose}>
      <SearchField value={query()} placeholder={tr("Search {0} followed channels", follows().length)} autoFocus onChange={(v) => query.set(v)} />
      <Scroll style={{ height: 420 }}>
        <If when={matches().length > 0} else={<Notice icon="magnifyingGlassMinus" title={tr("No matching channels")} />}>
          <Each of={matches()} key={(c: ChannelSummary) => c.id}>
            {(c) => (
              <View style={{ flexDirection: "row", alignItems: "center", gap: space.sm }}>
                <BaseButton
                  accessibilityLabel={c().name || c().id}
                  onPress={() => {
                    props.onClose();
                    narrowed.set(c());
                  }}
                  class="hover:bg-accent rounded-(--radius)"
                  style={{ flex: 1, flexDirection: "row", alignItems: "center", gap: space.md, padding: space.sm }}
                >
                  <Avatar channel={c()} size={36} />
                  <Text class="text-foreground" style={{ flex: 1, fontSize: type.body, numberOfLines: 1 }}>
                    {c().name || c().id}
                  </Text>
                </BaseButton>
                <Button
                  label={`${tr("Open channel")}: ${c().name || c().id}`}
                  icon="arrowSquareOut"
                  iconOnly
                  variant="ghost"
                  onPress={() => {
                    props.onClose();
                    openChannel(c());
                  }}
                />
              </View>
            )}
          </Each>
        </If>
      </Scroll>
    </Modal>
  );
}

/** Subscriptions (lib/ui/pages/library_pages.dart `SubscriptionsPage`,
 * signed out): the followed channels' latest videos, streams on now first;
 * on a wide page the channels are a column down the left, and picking one
 * narrows the videos to it. */
export function SubscriptionsPage(props: { onOpen: (video: VideoSummary) => void }) {
  // Read again only as Settings' "Refresh automatically" says.
  effect(() => {
    follows();
    language();
    untracked(openFeed);
  });
  const width = signal(0);
  const listing = signal(false);
  const wide = () => width() >= WIDE_LAYOUT;
  const live = () => new Set(feedVideos().filter((v) => v.live).map((v) => v.channelId));
  const picked = () => {
    const c = narrowed();
    return c && follows().some((f) => f.id === c.id) ? c : null;
  };
  const videos = () => {
    const c = picked();
    const chosen = c ? feedVideos().filter((v) => v.channelId === c.id) : feedVideos();
    return [...chosen.filter((v) => v.live), ...chosen.filter((v) => !v.live)];
  };
  const strip = (vertical: boolean) => <ChannelStrip vertical={vertical} itemWidth={vertical ? railWidth() - 12 : 72} live={live()} onShowAll={() => listing.set(true)} />;
  const header = () => (
    <View style={{ paddingTop: space.lg, paddingBottom: space.lg, gap: space.md }}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: space.sm }}>
        <View style={{ flex: 1, gap: 2 }}>
          <Text role="header" class="text-foreground font-display" style={{ fontSize: type.heading, fontWeight: "700" }}>
            {tr("Subscriptions")}
          </Text>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
            {tr("{0} channels · Saved on this device only", follows().length)}
          </Text>
        </View>
        <If when={!feedLoading()} else={<Spinner label={tr("Loading…")} />}>
          <Button label={tr("Import from file")} icon="downloadSimple" iconOnly variant="ghost" onPress={() => void importFollows().then((s) => s && say(s))} />
          <Button label={tr("Export subscriptions")} icon="fileArrowUp" iconOnly variant="ghost" onPress={() => void exportFollows().then(say)} />
          <Button label={tr("Refresh")} icon="arrowsClockwise" variant="ghost" onPress={() => void refreshFeed()} />
        </If>
      </View>
      <If when={!wide()}>{strip(false)}</If>
      <If when={picked()}>
        {(c) => (
          <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "center", gap: space.sm }}>
            <Text class="text-foreground" style={{ flex: 1, minWidth: 160, fontSize: type.title, fontWeight: "600", numberOfLines: 1 }}>
              {tr("New from {0}", c().name || c().id)}
            </Text>
            <Button label={tr("Show all")} variant="ghost" onPress={() => narrowed.set(null)} />
            <Button label={tr("Open channel")} icon="caretRight" onPress={() => openChannel(c())} />
          </View>
        )}
      </If>
    </View>
  );
  const empty = () => (
    <If when={picked()} else={<Notice icon="tray" title={tr("No new videos yet")} />}>
      {(c) => <Notice icon="tray" title={tr("No recent videos from this channel")} action={{ label: tr("Open the channel for all its videos"), icon: "caretRight", onPress: () => openChannel(c()) }} />}
    </If>
  );
  const page = () => (
    <VideoGrid
      videos={videos()}
      onOpen={props.onOpen}
      header={header()}
      footer={
        <If when={feedError()} else={<If when={videos().length === 0}>{feedLoading() ? <View style={{ padding: space.xl, alignItems: "center" }}><Spinner label={tr("Loading…")} /></View> : empty()}</If>}>
          <Notice icon="warningCircle" title={trMessage(feedError())} action={{ label: tr("Retry"), icon: "arrowClockwise", onPress: () => void refreshFeed() }} />
        </If>
      }
    />
  );
  return (
    <View style={{ flex: 1 }} onLayout={(e) => width.set(e.bounds.size.width)}>
      <If
        when={follows().length > 0}
        else={
          <Notice
            icon="stack"
            title={tr("No followed channels yet")}
            detail={tr('Tap "Follow" on a player or channel page, and the channel\'s new videos will show up here. You can also import your follow list from a NewPipe, FreeTube or Google Takeout file, or sign in to YouTube to import your subscriptions. Your follow list is stored only on this device.')}
            action={{ label: tr("Import from file"), icon: "downloadSimple", onPress: () => void importFollows().then((s) => s && say(s)) }}
          />
        }
      >
        <If when={wide()} else={page()}>
          <SideRail width={railWidth()} min={RAIL_MIN} max={RAIL_MAX} label={tr("Subscriptions")} onResize={(w) => railWidth.set(Math.min(RAIL_MAX, Math.max(RAIL_MIN, w)))} rail={strip(true)}>
            {page()}
          </SideRail>
        </If>
      </If>
      <If when={listing()}>
        <AllChannels onClose={() => listing.set(false)} />
      </If>
    </View>
  );
}
