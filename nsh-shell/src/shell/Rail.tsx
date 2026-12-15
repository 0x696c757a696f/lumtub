import { Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { navigate, page, sectionOf, type Section } from "../app/nav";
import { Icon, type IconName, space, Surface } from "../ui";
import { tr } from "../app/l10n";
import { railIconsOnly } from "../app/looks";

/** The rail's entries: the Flutter app's `_destinations` (lib/ui/app_shell.dart). */
export const RAIL_ENTRIES: { section: Section; icon: IconName; label: string }[] = [
  { section: "home", icon: "house", label: "Home" },
  { section: "explore", icon: "compass", label: "Explore" },
  { section: "subscriptions", icon: "stack", label: "Subscriptions" },
  { section: "history", icon: "clockCounterClockwise", label: "History" },
  { section: "playlists", icon: "filmReel", label: "Playlist" },
  { section: "downloads", icon: "arrowCircleDown", label: "Downloads" },
];

/** The width of the rail, in points, with the page names and without. */
export const RAIL_WIDTH = 94;
const NARROW_RAIL_WIDTH = 72;

/** The navigation rail at the window's left. */
export function Rail() {
  return (
    <Surface part="sideBar" style={{ flex: 1 }}>
    <View role="tablist" style={{ width: railIconsOnly() ? NARROW_RAIL_WIDTH : RAIL_WIDTH, paddingTop: space.md, gap: space.sm, alignItems: "center" }}>
      <Each of={RAIL_ENTRIES}>
        {(entry) => {
        const selected = () => sectionOf(page()) === entry().section;
        return (
          <BaseButton
            role="tab"
            accessibilityLabel={tr(entry().label)}
            tooltip={railIconsOnly() ? tr(entry().label) : undefined}
            selected={selected()}
            onPress={() => navigate({ name: entry().section })}
            class="group focus-visible:ring-2 focus-visible:ring-ring rounded-(--radius-lg)"
            style={{ width: railIconsOnly() ? 64 : 86, paddingVertical: space.xs, alignItems: "center", gap: 4 }}
          >
            <View
              class={`rounded-full transition-colors motion-reduce:transition-none ${selected() ? "bg-selected" : "group-hover:bg-accent"}`}
              style={{ width: 56, height: 32, alignItems: "center", justifyContent: "center" }}
            >
              <Icon name={entry().icon} size={24} fill={selected()} tone={selected() ? "selected-foreground" : "foreground"} />
            </View>
            <If when={!railIconsOnly()}>
              <Text class={selected() ? "text-foreground" : "text-muted-foreground"} style={{ fontSize: 12, fontWeight: selected() ? "600" : "400", numberOfLines: 1 }}>
                {tr(entry().label)}
              </Text>
            </If>
          </BaseButton>
        );
        }}
      </Each>
    </View>
    </Surface>
  );
}
