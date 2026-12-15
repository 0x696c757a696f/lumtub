import { signal, Text, View } from "nsh";
import { Input, TitleBar as WindowTitleBar } from "nsh/base";
import { titleBar } from "nsh/desktop";
import { navigate, page } from "../app/nav";
import { Button, Icon, space, type } from "../ui";
import { Button as BaseButton } from "nsh/base";
import { tr } from "../app/l10n";
import { incognito } from "../app/preferences";
import { rememberSearch } from "../app/searches";
import { bindShortcuts } from "../app/shortcuts";

/** The bar's height: the Flutter app's top bar. */
export const TOP_BAR_HEIGHT = 64;

/** The bar across the window's top, as the Flutter app's (lib/ui/app_shell.dart
 * `_topBar`): the logo going home, the search box, and the page buttons. */
export function TopBar() {
  let field: { focus(): void } | undefined;
  const text = signal("");
  // Settings' keys for Search and Incognito mode (Controls & shortcuts).
  bindShortcuts({ search: () => field?.focus(), incognito: () => incognito.set(!incognito()) });

  function submit(value: string) {
    const query = value.trim();
    if (!query) return;
    rememberSearch(query);
    navigate({ name: "search", query });
  }

  return (
    <WindowTitleBar>
      <View
        style={{
          flex: 1,
          height: titleBar().height || TOP_BAR_HEIGHT,
          flexDirection: "row",
          alignItems: "center",
          paddingLeft: titleBar().left + space.lg,
          paddingRight: titleBar().right + space.sm,
          gap: space.lg,
        }}
      >
        <BaseButton
          accessibilityLabel={tr("Home")}
          onPress={() => navigate({ name: "home" })}
          class="rounded-(--radius-lg) hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
          style={{ flexDirection: "row", alignItems: "center", gap: space.sm, padding: 4 }}
        >
          <View class="bg-primary" style={{ width: 30, height: 30, borderRadius: 8, alignItems: "center", justifyContent: "center" }}>
            <Icon name="playFill" size={22} tone="primary-foreground" />
          </View>
          <Text class="text-foreground font-display" style={{ fontSize: 22, fontWeight: "700", letterSpacing: -0.3 }}>
            Lumtub
          </Text>
        </BaseButton>
        <View style={{ flex: 1, alignItems: "center" }}>
          <View
            testID="top-search"
            class="bg-card border border-input rounded-(--radius-lg) focus-within:border-ring"
            style={{ width: "100%", maxWidth: 640, height: 40, flexDirection: "row", alignItems: "center", paddingHorizontal: space.md, gap: space.md }}
          >
            <Icon name="magnifyingGlass" size={20} tone="muted-foreground" />
            <Input
              ref={(node) => (field = node)}
              value={text()}
              placeholder={tr("Search YouTube, or paste a video link")}
              accessibilityLabel={tr("Search YouTube")}
              returnKeyType="search"
              maxLength={500}
              onChange={(e) => text.set(e.value)}
              onSubmit={(e) => submit(e.text)}
              class="text-foreground placeholder:text-muted-foreground bg-transparent"
              style={{ flex: 1, fontSize: 15, borderWidth: 0 }}
            />
            <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
              Ctrl+K
            </Text>
          </View>
        </View>
        <View style={{ flexDirection: "row", alignItems: "center", gap: 2 }}>
          <Button
            label={incognito() ? tr("Incognito mode is on; click to turn it off (Ctrl+Shift+N)") : tr("Incognito mode: don't record watching and searching (Ctrl+Shift+N)")}
            icon="eyeSlash"
            iconOnly
            variant={incognito() ? "secondary" : "ghost"}
            onPress={() => incognito.set(!incognito())}
          />
          <Button label={tr("Check for component updates")} icon="arrowLineDown" iconOnly variant="ghost" />
          <Button label={tr("Notifications")} icon="bell" iconOnly variant="ghost" />
          <Button label={tr("Settings")} icon="gear" iconOnly variant={page().name === "settings" ? "secondary" : "ghost"} onPress={() => navigate({ name: "settings" })} />
          <Button label={tr("Account")} icon="userCircle" iconOnly variant="ghost" />
        </View>
      </View>
    </WindowTitleBar>
  );
}
