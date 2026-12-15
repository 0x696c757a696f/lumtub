import { effect, type JSX, type KeyEvent, keymap, openUrl, platform, signal, Text, token, View, type ViewStyle } from "nsh";
import { Button as BaseButton, Menu, MenuItem, MenuSeparator, TitleBar as WindowTitleBar, Toolbar } from "nsh/base";
import { Application, currentWindow, type ResizeEdge, titleBar } from "nsh/desktop";
import { tr } from "../app/l10n";
import { hideMenuBar, hideTitleBar, showStatusBar, systemTitleBar } from "../app/looks";
import { back, navigate, page, sectionOf, type Page } from "../app/nav";
import { incognito } from "../app/preferences";
import { actionOf, keysOf } from "../app/shortcuts";
import { Icon, MENU_ITEM, MENU_POPUP, space, Surface, type } from "../ui";
import { RAIL_ENTRIES } from "./Rail";
import { focusSearch } from "./TopBar";
import { WindowButtons } from "./WindowButtons";

/** One entry of a menu: a label with its `&` key, what it does (none:
 * greyed), the action whose keys it shows, and whether it is ticked. */
interface Entry {
  label: string;
  run?: () => void;
  keys?: string;
  checked?: boolean;
}
type Item = Entry | "divider";

/** The menus of the menu bar (lib/ui/app_shell.dart `_menus`): what the
 * window's buttons and keys already do, under File, View, Play (while a
 * video is open), Tools and Help. */
function menus(): { label: string; items: Item[] }[] {
  const go = (to: Page) => () => navigate(to);
  const action = (label: string, name: string): Entry => ({ label, run: actionOf(name), keys: name });
  const settings: Entry = { label: "S&ettings", run: go({ name: "settings" }) };
  const exit: Entry = { label: "E&xit", run: () => Application.quit() };
  return [
    {
      label: "&File",
      items: [
        { label: "&Search or open a link…", run: focusSearch, keys: "search" },
        "divider",
        { label: "&Downloads", run: go({ name: "downloads" }) },
        { label: "History", run: go({ name: "history" }) },
        { label: "Playlist", run: go({ name: "playlists" }) },
        "divider",
        { label: "&Incognito mode", run: () => incognito.set(!incognito()), keys: "incognito", checked: incognito() },
        "divider",
        settings,
        "divider",
        exit,
      ],
    },
    {
      label: "&View",
      items: [
        ...RAIL_ENTRIES.map((e): Entry => ({ label: e.label, run: go({ name: e.section }), checked: sectionOf(page()) === e.section })),
        "divider",
        { label: "&Back", run: () => back(), keys: "back" },
        "divider",
        { label: "&Status bar", run: () => showStatusBar.set(!showStatusBar()), checked: showStatusBar() },
      ],
    },
    ...(page().name === "watch"
      ? [{ label: "&Play", items: [action("&Play or pause", "playPause"), action("P&revious video", "previous"), action("&Next video", "next"), "divider" as const, action("&Mute", "mute")] }]
      : []),
    {
      label: "Tools",
      items: [{ label: "Clear cache", run: go({ name: "settings", category: "storage" }) }],
    },
    {
      label: "&Help",
      items: [
        { label: "Keyboard shortcuts", run: go({ name: "settings", category: "controls" }), keys: "help" },
        { label: "How to &make a skin", run: () => void openUrl("https://github.com/0x696c757a696f/lumtub/blob/main/skins/README.md") },
        { label: "Report a bug or suggest an idea", run: () => void openUrl("https://github.com/0x696c757a696f/lumtub/issues/new/choose") },
        "divider",
        { label: "&About Lumtub", run: go({ name: "settings", category: "about" }) },
      ],
    },
  ];
}

/** [label] without its `&`, the letter after it underlined. */
function Keyed(props: { label: string; class: string }) {
  const parts = () => {
    const text = tr(props.label);
    const at = text.indexOf("&");
    return at < 0 ? [text, "", ""] : [text.slice(0, at), text.slice(at + 1, at + 2), text.slice(at + 2)];
  };
  return (
    <Text class={props.class} style={{ fontSize: 13, numberOfLines: 1 }}>
      {parts()[0]}
      <Text style={{ textDecorationLine: "underline" }}>{parts()[1]}</Text>
      {parts()[2]}
    </Text>
  );
}

/** The hidden menu bar, shown for a moment until a menu is used. */
const peek = signal(false);
let altAlone = false;

/** Alt pressed and let go on its own shows the hidden menu bar for a
 * moment, and hides it again (`_WindowChromeState._onKey`); for the
 * window's root view. */
export const menuBarKeys = {
  onKeyDown: (e: KeyEvent) => {
    altAlone = e.key === "Alt" && !e.modifiers.control && !e.modifiers.shift && !e.modifiers.platform;
    if (e.key === "Escape") peek.set(false);
  },
  onKeyUp: (e: KeyEvent) => {
    if (e.key === "Alt" && altAlone && hideMenuBar()) peek.set(!peek());
    altAlone = false;
  },
};

/** The skin's menu bar: its menus' titles in a row, as a desktop's. */
function MenuRow() {
  const open = signal("");
  return (
    <Toolbar accessibilityLabel={tr("Show the menu bar")} style={{ flexDirection: "row", alignItems: "center", height: "100%", paddingHorizontal: space.xs }}>
      <Each of={menus()}>
        {(menu) => (
          <Menu
            offset={2}
            popupClass={MENU_POPUP}
            onOpenChange={(e) => open.set(e.open ? menu().label : "")}
            trigger={
              <View
                class={`rounded-(--radius) ${open() === menu().label ? "bg-menubar-highlight" : "hover:bg-menubar-highlight"}`}
                style={{ height: Math.min(24, token("menubar-height")), justifyContent: "center", paddingHorizontal: 10 }}
              >
                <Keyed label={menu().label} class={open() === menu().label ? "text-menubar-highlight-foreground" : "text-menubar-foreground"} />
              </View>
            }
          >
            <Each of={menu().items}>{(item) => <MenuEntry item={item()} />}</Each>
          </Menu>
        )}
      </Each>
    </Toolbar>
  );
}

function MenuEntry(props: { item: Item }): JSX.Element {
  return (
    <If when={props.item !== "divider" ? props.item : null} else={<MenuSeparator class="bg-border h-px my-1" />}>
      {(entry) => (
        <MenuItem
          class={`${MENU_ITEM} disabled:opacity-50`}
          disabled={!entry().run}
          checked={entry().checked}
          onSelect={() => {
            peek.set(false);
            entry().run?.();
          }}
          indicator={<Icon name="check" size={16} />}
          indicatorClass={entry().checked === undefined ? "hidden" : "opacity-0 checked:opacity-100"}
        >
          <Keyed label={entry().label} class="text-popover-foreground flex-1" />
          <If when={entry().keys ? keysOf(entry().keys!)[0] : undefined}>
            {(key) => (
              <Text class="text-muted-foreground" style={{ fontSize: type.caption, marginLeft: space.lg }}>
                {keymap.label(key())}
              </Text>
            )}
          </If>
        </MenuItem>
      )}
    </If>
  );
}

/** The window's own title and menu bars as the skin draws them
 * (lib/ui/window_chrome.dart): the title bar (the app's icon and name,
 * the window buttons) and under it, or above it, the menu bar. A skin
 * without a title bar, or Settings' "Use the system title bar", leaves
 * the system's title bar and no menu bar; "Hide the title bar" puts the
 * menus in the title bar's place, "Hide the menu bar" leaves a button
 * there that shows it for a moment. */
export function WindowBars() {
  const win = currentWindow();
  const ownTitle = () => token("titlebar-height") > 0 && !systemTitleBar();
  const menuBar = () => ownTitle() && token("menubar-height") > 0;
  const menuShown = () => menuBar() && (!hideMenuBar() || peek());
  const merged = () => menuShown() && hideTitleBar();
  /** macOS keeps its red, amber and green buttons unless the skin copies a
   * Windows desktop (`buttons.onMac: own`). */
  const systemButtons = () => platform.os === "macos" && !token("titlebar-own-buttons-on-mac");
  const height = () => (merged() ? Math.max(token("menubar-height"), token("window-button-height") + 4) : token("titlebar-height"));
  effect(() =>
    win.set(
      ownTitle()
        ? systemButtons()
          ? { frame: "default", titleBar: { style: "hidden", height: height() } }
          : { frame: "none", titleBar: { style: "default" } }
        : { frame: "default", titleBar: { style: "default" } },
    ),
  );
  const active = () => win.state()?.focused !== false;
  const split = () => token("titlebar-buttons-split") === 1;
  const left = () => !split() && token("titlebar-buttons-left") === 1;
  const ink = () => (active() || merged() ? "text-titlebar-foreground" : "text-titlebar-inactive-foreground");
  const showMenus = () => (
    <If when={menuBar() && hideMenuBar()}>
      <BaseButton
        accessibilityLabel={tr("Show the menu bar")}
        tooltip={tr("Show the menu bar")}
        onPress={() => peek.set(!peek())}
        class="rounded-(--radius) hover:bg-menubar-highlight"
        style={{ width: Math.max(token("window-button-width"), 24), height: Math.max(token("window-button-height"), 24), alignItems: "center", justifyContent: "center" }}
      >
        <Icon name="listFill" size={16} tone="titlebar-foreground" />
      </BaseButton>
    </If>
  );
  const title = () => (
    <View style={{ flex: 1, flexDirection: "row", justifyContent: token("titlebar-center") ? "center" : "flex-start" }}>
      <View class={token("titlebar-plate-shown") ? "bg-titlebar-plate" : undefined} style={{ paddingHorizontal: token("titlebar-plate-shown") ? 8 : 0, flexShrink: 1 }}>
        <Text class={ink()} style={{ fontSize: 13, fontWeight: "700", numberOfLines: 1 }}>
          Lumtub
        </Text>
      </View>
    </View>
  );
  const middle = () => (merged() ? <View style={{ flex: 1, height: "100%" }}><MenuRow /></View> : title());
  const icon = () => (
    <If when={!merged() && token("titlebar-icon")}>
      <View style={{ marginLeft: 6 }}>
        <Icon name="playFill" size={16} tone="titlebar-foreground" />
      </View>
    </If>
  );
  const layout = () => (systemButtons() ? "system" : split() ? "split" : left() ? "left" : "right");
  const row = () => (
    <>
      <If when={layout() === "system"}>
        {icon()}
        <View style={{ width: 8 }} />
        {middle()}
        {showMenus()}
      </If>
      <If when={layout() === "split"}>
        <View style={{ width: 8 }} />
        <WindowButtons only="close" />
        <View style={{ width: merged() ? 8 : 4 }} />
        {middle()}
        <View style={{ width: 4 }} />
        {showMenus()}
        <WindowButtons only="others" />
        <View style={{ width: 8 }} />
      </If>
      <If when={layout() === "left"}>
        <View style={{ width: 9 }} />
        <WindowButtons />
        <View style={{ width: 6 }} />
        <If when={!merged()}>{showMenus()}</If>
        {icon()}
        <View style={{ width: merged() ? 0 : 8 }} />
        {middle()}
        <If when={!merged() && token("titlebar-center")}>
          <View style={{ width: token("window-button-width") * 3 + 23 }} />
        </If>
      </If>
      <If when={layout() === "right"}>
        {icon()}
        <View style={{ width: merged() ? 0 : 8 }} />
        {middle()}
        <If when={!merged()}>{showMenus()}</If>
        <WindowButtons />
        <View style={{ width: 3 }} />
      </If>
    </>
  );
  const bar = () => (
    <Surface
      part={merged() ? "menuBar" : active() || !token("titlebar-inactive-shown") ? "titleBar" : "titleBarInactive"}
      class="border-b border-titlebar-border bg-titlebar"
      style={{ flex: 1, height: titleBar().height || height(), flexDirection: "row", alignItems: "center", paddingLeft: systemButtons() ? titleBar().left : 0 }}
    >
      {row()}
    </Surface>
  );
  const menuRow = () => (
    <Surface part="menuBar" class="bg-menubar" style={{ height: token("menubar-height") }}>
      <MenuRow />
    </Surface>
  );

  return (
    <If when={ownTitle()}>
      <View>
        <If when={menuShown() && !merged() && token("menubar-top")}>{menuRow()}</If>
        <WindowTitleBar>{bar()}</WindowTitleBar>
        <If when={menuShown() && !merged() && !token("menubar-top")}>{menuRow()}</If>
      </View>
    </If>
  );
}

/** Frameless windows (a skin drawing its own title bar off Windows, where
 * the system keeps its invisible borders) resize by thin edges and corners
 * the app lays over the window's sides. */
export function ResizeEdges() {
  const shown = () => token("titlebar-height") > 0 && !systemTitleBar() && platform.os === "linux" && currentWindow().state()?.mode === "normal";
  const EDGE = 4;
  const edges: { edge: ResizeEdge; style: ViewStyle }[] = [
    { edge: "top", style: { top: 0, left: EDGE, right: EDGE, height: EDGE } },
    { edge: "bottom", style: { bottom: 0, left: EDGE, right: EDGE, height: EDGE } },
    { edge: "left", style: { left: 0, top: EDGE, bottom: EDGE, width: EDGE } },
    { edge: "right", style: { right: 0, top: EDGE, bottom: EDGE, width: EDGE } },
    { edge: "topLeft", style: { left: 0, top: 0, width: EDGE * 2, height: EDGE * 2 } },
    { edge: "topRight", style: { right: 0, top: 0, width: EDGE * 2, height: EDGE * 2 } },
    { edge: "bottomLeft", style: { left: 0, bottom: 0, width: EDGE * 2, height: EDGE * 2 } },
    { edge: "bottomRight", style: { right: 0, bottom: 0, width: EDGE * 2, height: EDGE * 2 } },
  ];
  return (
    <If when={shown()}>
      <Each of={edges}>{(e) => <View accessible={false} desktop={{ windowResize: e().edge }} style={{ position: "absolute", ...e().style }} />}</Each>
    </If>
  );
}
