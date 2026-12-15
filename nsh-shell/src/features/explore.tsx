import { signal, Text, View } from "nsh";
import { YouTube, type VideoSummary } from "lumtub-native";
import { liveZones, videoZones, type ExploreSub, type ExploreZone } from "../app/explore-topics";
import { language, tr } from "../app/l10n";
import { Button, Notice, space, type } from "../ui";
import { Feed } from "./feed";
import { WanderView } from "./wander";

type Section = "videos" | "live";
/** The modes each section offers, as the Flutter app's `ExploreMode`s
 * that search YouTube directly. */
const MODES: Record<Section, { value: string; label: string }[]> = {
  videos: [
    { value: "popular", label: "Popular" },
    { value: "latest", label: "Latest" },
    { value: "long", label: "Long videos" },
  ],
  live: [
    { value: "liveViewers", label: "Most watched" },
    { value: "liveLatest", label: "Just started" },
  ],
};
/** The periods the most watched are counted over (`explorePeriods`). */
const PERIODS = [
  { value: "today", label: "Today" },
  { value: "week", label: "This week" },
  { value: "month", label: "This month" },
  { value: "year", label: "This year" },
  { value: "any", label: "Any time" },
];
/** How many result pages a zone reads at most. */
const MAX_PAGES = 10;

/** Sub-categories offered to the interface shown (`ExploreSub.shownIn`). */
function shown(subs: ExploreSub[] | undefined): ExploreSub[] {
  const chinese = language().startsWith("zh");
  return (subs ?? []).filter((s) => !s.audience || (s.audience === "chinese") === chinese);
}

function Chips<T>(props: { items: T[]; label: (item: T) => string; selected: (item: T) => boolean; onPick: (item: T) => void; icon?: (item: T) => ExploreZone["icon"] | undefined }) {
  return (
    <View style={{ flexDirection: "row", flexWrap: "wrap", gap: space.sm }}>
      <Each of={props.items}>
        {(item) => (
          <Button
            label={props.label(item())}
            icon={props.icon?.(item())}
            size="sm"
            variant={props.selected(item()) ? "primary" : "secondary"}
            active={props.selected(item())}
            onPress={() => props.onPick(item())}
          />
        )}
      </Each>
    </View>
  );
}

/** Explore (lib/ui/pages/explore_page.dart): videos and live streams by
 * zone and sub-category, most watched over a period, newest, or long. */
export function ExplorePage(props: { onOpen: (video: VideoSummary) => void }) {
  const section = signal<Section>("videos");
  /** Wander, the third half (`_wanderSegment`): collections, not a feed. */
  const wandering = signal(false);
  const zones = () => (section() === "live" ? liveZones : videoZones);
  const zone = signal<ExploreZone>(videoZones[0]!);
  const sub = signal<ExploreSub | null>(null);
  const inner = signal<ExploreSub | null>(null);
  const mode = signal("popular");
  const period = signal("any");
  const pick = (next: Section) => {
    wandering.set(false);
    section.set(next);
    zone.set((next === "live" ? liveZones : videoZones)[0]!);
    sub.set(null);
    inner.set(null);
    mode.set(MODES[next][0]!.value);
  };
  const query = () => inner()?.query ?? sub()?.query ?? zone().query;
  const counted = () => mode() === "popular" || mode() === "long";
  const what = () => tr(inner()?.label ?? sub()?.label ?? zone().label);
  const Halves = () => (
    <Chips<Section | "wander">
      items={["videos", "live", "wander"]}
      label={(s) => tr(s === "live" ? "Live" : s === "wander" ? "Wander" : "Videos")}
      icon={(s) => (s === "live" ? "broadcast" : s === "wander" ? "compass" : "filmReel")}
      selected={(s) => (s === "wander" ? wandering() : !wandering() && s === section())}
      onPick={(s) => (s === "wander" ? wandering.set(true) : pick(s))}
    />
  );
  const wanderHeader = (
    <View style={{ paddingTop: space.lg, paddingBottom: space.lg, gap: space.md }}>
      <View style={{ gap: 2 }}>
        <Text role="header" class="text-foreground font-display" style={{ fontSize: type.heading, fontWeight: "700" }}>
          {tr("Explore")}
        </Text>
        <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
          {tr("Wander · one video at a time from collections people made")}
        </Text>
      </View>
      <Halves />
    </View>
  );
  const header = () => (
    <View style={{ paddingTop: space.lg, paddingBottom: space.lg, gap: space.md }}>
      <View style={{ gap: 2 }}>
        <Text role="header" class="text-foreground font-display" style={{ fontSize: type.heading, fontWeight: "700" }}>
          {tr("Explore")}
        </Text>
        <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
          {section() === "live"
            ? tr(mode() === "liveViewers" ? "{0} live · By viewers" : "{0} live · Just started", what())
            : mode() === "latest"
              ? tr("{0} · Latest uploads", what())
              : `${what()} · ${tr(MODES.videos.find((m) => m.value === mode())?.label ?? "Popular")}`}
        </Text>
      </View>
      <Halves />
      <Chips<ExploreZone>
        items={zones()}
        label={(z) => tr(z.label)}
        icon={(z) => z.icon}
        selected={(z) => z === zone()}
        onPick={(z) => {
          zone.set(z);
          sub.set(null);
          inner.set(null);
        }}
      />
      <If when={shown(zone().subs).length > 0}>
        <Chips<ExploreSub | null>
          items={[null, ...shown(zone().subs)]}
          label={(s) => (s ? tr(s.label) : tr("All"))}
          selected={(s) => s === sub()}
          onPick={(s) => {
            sub.set(s);
            inner.set(null);
          }}
        />
      </If>
      <If when={shown(sub()?.subs).length > 0}>
        <Chips<ExploreSub | null>
          items={[null, ...shown(sub()?.subs)]}
          label={(s) => (s ? tr(s.label) : tr("All"))}
          selected={(s) => s === inner()}
          onPick={(s) => inner.set(s)}
        />
      </If>
      <View style={{ flexDirection: "row", flexWrap: "wrap", gap: space.lg, alignItems: "center" }}>
        <Chips items={MODES[section()]} label={(m) => tr(m.label)} selected={(m) => m.value === mode()} onPick={(m) => mode.set(m.value)} />
        <If when={counted()}>
          <Chips items={PERIODS} label={(p) => tr(p.label)} selected={(p) => p.value === period()} onPick={(p) => period.set(p.value)} />
        </If>
      </View>
    </View>
  );
  return (
    <If when={!wandering()} else={<WanderView header={wanderHeader} onOpen={props.onOpen} />}>
    <Feed
      key={`explore:${query()}:${mode()}:${counted() ? period() : ""}:${language()}`}
      first={() => YouTube.explore(query(), mode(), period(), null, language())}
      next={(page, continuation) => (continuation && page < MAX_PAGES ? YouTube.explore(query(), mode(), period(), continuation, language()) : null)}
      onOpen={props.onOpen}
      header={header}
      empty={<Notice icon="compass" title={section() === "live" ? tr("No live streams in this category right now") : tr("No videos in this category right now")} />}
    />
    </If>
  );
}
