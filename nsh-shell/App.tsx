// Lumtub on NSH, a test shell (never merged into the Flutter app): the
// Flutter app's pages in TSX over Lumtub's Rust core (`lumtub-native`).
// Pages compose the ui layer (`src/ui`); colours come from the skins.

import "./src/fonts";
import { keymap, mount, View } from "nsh";
import { Bench, type VideoSummary } from "lumtub-native";
import { startAppearance } from "./src/app/appearance";
import { startLanguage, tr } from "./src/app/l10n";
import { back, navigate, page, type Page } from "./src/app/nav";
import { GalleryPage } from "./src/features/gallery";
import { HomePage } from "./src/features/home";
import { LaterPage } from "./src/features/later";
import { SearchResults } from "./src/features/search";
import { WatchPage, type WatchTarget } from "./src/features/watch";
import { Rail } from "./src/shell/Rail";
import { StatusBar } from "./src/shell/StatusBar";
import { TopBar } from "./src/shell/TopBar";
import { SettingsPage } from "./src/features/settings";

function App() {
  const bench = Bench.video();
  if (bench) page.set({ name: "watch", playable: bench });
  void startLanguage().then(startAppearance);

  const open = (video: VideoSummary) => navigate({ name: "watch", video });

  keymap.bind({
    escape: () => back(),
    "alt+left": () => back(),
    "ctrl+shift+g": () => navigate(page().name === "gallery" ? { name: "home" } : { name: "gallery" }),
  });

  const watching = (): WatchTarget | undefined => {
    const current = page();
    if (current.name !== "watch") return undefined;
    if (current.playable) return { playable: current.playable };
    return current.video ? { video: current.video } : undefined;
  };
  const is = (name: Page["name"]) => page().name === name;
  const query = () => {
    const current = page();
    return current.name === "search" ? current.query : "";
  };

  return (
    <View class="bg-background" style={{ flex: 1 }}>
      <TopBar />
      <View style={{ flex: 1, flexDirection: "row" }}>
        <Rail />
        <View style={{ flex: 1 }}>
          <If when={is("home")}>
            <HomePage onOpen={open} />
          </If>
          <If when={is("search")}>
            <SearchResults query={query()} onOpen={open} />
          </If>
          <If when={watching()}>{(target) => <WatchPage target={target()} />}</If>
          <If when={is("gallery")}>
            <GalleryPage />
          </If>
          <If when={is("settings")}>
            <SettingsPage />
          </If>
          <If when={is("explore")}>
            <LaterPage title={tr("Explore")} icon="compass" />
          </If>
          <If when={is("subscriptions")}>
            <LaterPage title={tr("Subscriptions")} icon="stack" />
          </If>
          <If when={is("history")}>
            <LaterPage title={tr("History")} icon="clockCounterClockwise" />
          </If>
          <If when={is("playlists")}>
            <LaterPage title={tr("Playlist")} icon="filmReel" />
          </If>
          <If when={is("downloads")}>
            <LaterPage title={tr("Downloads")} icon="arrowCircleDown" />
          </If>
        </View>
      </View>
      <StatusBar text={tr("Ready")} />
    </View>
  );
}

mount(App);
