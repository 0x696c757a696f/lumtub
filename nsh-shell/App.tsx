// Lumtub on NSH, a test shell (never merged into the Flutter app): the
// search and watch pages in TSX over Lumtub's Rust core (`lumtub-native`).
// Pages compose the ui layer (`src/ui`); colours come from the skins.

import { keymap, mount, setTheme, signal, View } from "nsh";
import { Window } from "nsh/desktop";
import { Bench, Skins, type VideoSummary } from "lumtub-native";
import { GalleryPage } from "./src/features/gallery";
import { SearchPage } from "./src/features/search";
import { WatchPage, type WatchTarget } from "./src/features/watch";
import { Button, SkinPicker, TitleBar } from "./src/ui";

type Page = { name: "search" } | { name: "watch"; target: WatchTarget } | { name: "gallery" };

/** The skin the app starts in; its theme is also the build's (`nsh.json`). */
const START_SKIN = "mint";

function App() {
  const bench = Bench.video();
  const page = signal<Page>(bench ? { name: "watch", target: { playable: bench } } : { name: "search" });
  const skin = signal(START_SKIN);
  const skins = Skins.list();

  const watching = (): WatchTarget | undefined => {
    const current = page();
    return current.name === "watch" ? current.target : undefined;
  };
  const open = (video: VideoSummary) => page.set({ name: "watch", target: { video } });
  const back = () => page.set({ name: "search" });

  function useSkin(id: string) {
    try {
      setTheme(id === START_SKIN ? null : JSON.parse(Skins.theme(id)));
      skin.set(id);
    } catch (error) {
      console.warn(`skin ${id} was not applied: ${String(error)}`);
    }
  }

  keymap.bind({
    escape: () => page().name !== "search" && back(),
    "ctrl+shift+g": () => page.set(page().name === "gallery" ? { name: "search" } : { name: "gallery" }),
  });

  return (
    <View class="bg-background" style={{ flex: 1 }}>
      <TitleBar title="Lumtub">
        <If when={page().name !== "search"}>
          <Button label="Back" icon="arrow-left" variant="ghost" size="sm" onPress={back} />
        </If>
        <SkinPicker skins={skins} value={skin()} onChange={useSkin} />
      </TitleBar>
      <View style={{ flex: 1 }}>
        <If when={page().name === "search"}>
          <SearchPage onOpen={open} />
        </If>
        <If when={watching()}>
          {(target) => <WatchPage target={target()} />}
        </If>
        <If when={page().name === "gallery"}>
          <GalleryPage />
        </If>
      </View>
    </View>
  );
}

mount(() => <Window id="main">{App}</Window>);
