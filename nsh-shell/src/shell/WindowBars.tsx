import {
  cleanup,
  Clipboard,
  effect,
  type JSX,
  type KeyEvent,
  keymap,
  lifecycle,
  openUrl,
  platform,
  signal,
  Text,
  token,
  untracked,
  View,
  type ViewStyle,
} from 'nsh';
import {LEGACY_SKIN, skin} from '../app/appearance';
import {Skins, type VideoSummary} from 'lumtub-native';
import {shortcutHelpOpen} from '../features/shortcut-help';
import {checkComponents} from '../app/components';
import {
  Menu,
  MenuItem,
  MenuSeparator,
  TitleBar as WindowTitleBar,
  Toolbar,
} from 'nsh/base';
import {
  currentWindow,
  Menu as ApplicationMenu,
  type MenuItem as DesktopMenuItem,
  type ResizeEdge,
  titleBar,
} from 'nsh/desktop';
import {language, tr} from '../app/l10n';
import {
  hideMenuBar,
  hideTitleBar,
  showStatusBar,
  systemTitleBar,
  useLookSwitch,
  useWindowBar,
} from '../app/looks';
import {
  back,
  navigate,
  page,
  playing,
  playingAt,
  timestampLink,
  sectionOf,
  type Page,
} from '../app/nav';
import {contains, toggle, WATCH_LATER} from '../app/playlists';
import {
  danmaku,
  incognito,
  toggleIncognito,
  useDanmaku,
} from '../app/preferences';
import {say} from '../app/say';
import {actionOf, keysOf} from '../app/shortcuts';
import {quit} from '../app/sync';
import {viewChannel} from '../features/video-menu';
import {compact, Icon, Pressable, space, Surface, type} from '../ui';
import {RAIL_ENTRIES} from './Rail';
import {focusSearch} from './TopBar';
import {WindowButtons} from './WindowButtons';
import {askDownload} from '../features/download-dialog';
import {recordLive} from '../features/downloads';

/** One entry of a menu: a label with its `&` key, what it does (none:
 * greyed), the action whose keys it shows (or its own keys), and whether
 * it is ticked. */
interface Entry {
  label: string;
  run?: () => void;
  keys?: string;
  key?: string;
  checked?: boolean;
}
type Item = Entry | 'divider';
interface SkinMenu {
  label: string;
  items: Item[];
  bold?: boolean;
}

function copy(text: string): void {
  void Clipboard.writeText(text).then(() => say(tr('Link copied')));
}

/** The Play menu for the video playing (`_playMenu`). Entries for what this
 * version cannot do yet stay greyed. */
function playMenu(video: VideoSummary | undefined): Item[] {
  const action = (label: string, name: string): Entry => ({
    label,
    run: actionOf(name),
    keys: name,
  });
  const url = video ? `https://www.youtube.com/watch?v=${video.id}` : undefined;
  return [
    action('&Play or pause', 'playPause'),
    action('P&revious video', 'previous'),
    action('&Next video', 'next'),
    'divider',
    action('&Mute', 'mute'),
    action('&Audio only', 'audioOnly'),
    action('Picture in p&icture', 'pip'),
    {
      label: 'Bullet chat',
      run: () => useDanmaku({enabled: !danmaku().enabled}),
      checked: danmaku().enabled,
    },
    action('Screenshot', 'screenshot'),
    'divider',
    ...(url && video
      ? [
          {label: 'Copy link', run: () => copy(url)},
          ...(video.live
            ? []
            : [
                {
                  label: 'Copy link at current time',
                  run: () =>
                    copy(
                      timestampLink(video.id, playingAt(), video.live) ?? url,
                    ),
                },
              ]),
          {
            label: 'Watch later',
            run: () => toggle(WATCH_LATER, video),
            checked: contains(WATCH_LATER, video.id),
          },
          video.live
            ? {label: 'Record the live stream', run: () => recordLive(video)}
            : {label: 'Downloads', run: () => askDownload(video)},
          {label: 'Cast', run: actionOf('cast')},
          {label: 'View channel', run: () => void viewChannel(video)},
        ]
      : []),
  ];
}

/** The menus of the menu bar (lib/ui/app_shell.dart `_menus`): what the
 * window's buttons and keys already do, under File, View, Play (while a
 * video plays), Tools and Help; with [appMenu] (skins after macOS), an
 * app menu first holds About, Settings and Exit. */
function menus(appMenu: boolean): SkinMenu[] {
  const go = (to: Page) => () => navigate(to);
  const primary = platform.os === 'macos' ? 'cmd' : 'ctrl';
  const settings: Entry = {
    label: 'S&ettings',
    run: go({name: 'settings'}),
    key: `${primary}+,`,
  };
  const exit: Entry = {
    label: 'E&xit',
    run: () => void quit(),
    key: appMenu ? `${primary}+q` : undefined,
  };
  const about: Entry = {
    label: '&About Lumtub',
    run: go({name: 'settings', category: 'about'}),
  };
  const now = playing();
  return [
    ...(appMenu
      ? [
          {
            label: 'Lumtub',
            items: [about, 'divider', settings, 'divider', exit] as Item[],
            bold: true,
          },
        ]
      : []),
    {
      label: '&File',
      items: [
        {label: '&Search or open a link…', run: focusSearch, keys: 'search'},
        'divider',
        {label: '&Downloads', run: go({name: 'downloads'})},
        {label: 'History', run: go({name: 'history'})},
        {label: 'Playlist', run: go({name: 'playlists'})},
        'divider',
        {
          label: '&Incognito mode',
          run: () => toggleIncognito(),
          keys: 'incognito',
          checked: incognito(),
        },
        ...(appMenu
          ? []
          : ['divider' as const, settings, 'divider' as const, exit]),
      ],
    },
    {
      label: '&View',
      items: [
        ...RAIL_ENTRIES.map(
          (e): Entry => ({
            label: e.label,
            run: go({name: e.section}),
            checked: sectionOf(page()) === e.section && page().name !== 'watch',
          }),
        ),
        'divider',
        {label: '&Back', run: () => back(), keys: 'back'},
        'divider',
        {
          label: '&Compact mode',
          run: () => useLookSwitch(compact, !compact()),
          checked: compact(),
        },
        {
          label: '&Status bar',
          run: () => useWindowBar('status', !showStatusBar()),
          checked: showStatusBar(),
        },
      ],
    },
    ...(now
      ? [
          {
            label: '&Play',
            items: playMenu('video' in now ? now.video : undefined),
          },
        ]
      : []),
    {
      label: 'Tools',
      items: [
        {
          label: 'Check for component updates',
          run: () => void checkComponents(true),
        },
        {
          label: 'Clear cache',
          run: go({name: 'settings', category: 'storage'}),
        },
        {label: 'Error log', run: go({name: 'logs'})},
        'divider',
        {label: '&Skins folder', run: () => Skins.reveal(null)},
      ],
    },
    {
      label: '&Help',
      items: [
        {
          label: 'Keyboard shortcuts',
          run: () => shortcutHelpOpen.set(true),
          keys: 'help',
        },
        {
          label: 'How to &make a skin',
          run: () =>
            void openUrl(
              'https://github.com/0x696c757a696f/lumtub/blob/main/skins/README.md',
            ),
        },
        {
          label: 'Report a bug or suggest an idea',
          run: () =>
            void openUrl(
              'https://github.com/0x696c757a696f/lumtub/issues/new/choose',
            ),
        },
        ...(appMenu ? [] : ['divider' as const, about]),
      ],
    },
  ];
}

/** The actions whose keys the macOS menu bar shows
 * (lib/ui/mac_menu_bar.dart). */
const MAC_MENU_KEYS = ['search', 'incognito', 'back', 'help'];

/** The application menu macOS shows in its menu bar: the menu bar's own
 * menus, with the app menu's standard items (Hide, Quit) and the Edit and
 * Window menus every Mac app has, whose roles act on the focused field and
 * window. Entries this version cannot do yet stay disabled. */
function applicationMenu(): DesktopMenuItem[] {
  const entry = (item: Item): DesktopMenuItem =>
    item === 'divider'
      ? {type: 'separator'}
      : {
          label: tr(item.label).replace('&', ''),
          onSelect: item.run,
          disabled: !item.run,
          checked: item.checked,
          shortcut:
            item.key ??
            (item.keys && MAC_MENU_KEYS.includes(item.keys)
              ? keysOf(item.keys)[0]
              : undefined),
          // A field that has the keyboard keeps its own keys.
          when: item.key ? undefined : 'notEditing',
        };
  const separator = {type: 'separator'} as const;
  const [app, file, ...rest] = menus(true);
  const help = rest.pop();
  const submenu = (menu: SkinMenu | undefined): DesktopMenuItem[] =>
    menu
      ? [
          {
            label: tr(menu.label).replace('&', ''),
            submenu: menu.items.map(entry),
          },
        ]
      : [];
  return [
    {
      label: app.label,
      submenu: [
        ...app.items.slice(0, -1).map(entry),
        {role: 'hide'},
        {role: 'hideOthers'},
        {role: 'showAll'},
        separator,
        {role: 'quit'},
      ],
    },
    ...submenu(file),
    {
      label: tr('Edit'),
      submenu: [
        {role: 'undo'},
        {role: 'redo'},
        separator,
        {role: 'cut'},
        {role: 'copy'},
        {role: 'paste'},
        {role: 'selectAll'},
      ],
    },
    ...rest.flatMap((menu, index) =>
      // Full Screen ends the View menu, the first of these.
      index === 0
        ? submenu(menu).map(view => ({
            ...view,
            submenu: [
              ...menu.items.map(entry),
              separator,
              {role: 'toggleFullScreen'} as const,
            ],
          }))
        : submenu(menu),
    ),
    {
      label: tr('Window'),
      submenu: [
        {role: 'minimize'},
        {role: 'zoom'},
        separator,
        {role: 'bringAllToFront'},
        separator,
        {role: 'close'},
      ],
    },
    ...submenu(help),
  ];
}

/** [label] without its `&`, the letter after it underlined where the skin
 * underlines access keys (`underlineKeys`). */
function Keyed(props: {label: string; class: string; bold?: boolean}) {
  const parts = () => {
    const text = tr(props.label);
    const at = text.indexOf('&');
    return at < 0
      ? [text, '', '']
      : [text.slice(0, at), text.slice(at + 1, at + 2), text.slice(at + 2)];
  };
  return (
    <Text
      class={props.class}
      style={{
        fontSize: type.menu,
        fontWeight: props.bold ? '700' : '400',
        numberOfLines: 1,
      }}
    >
      {parts()[0]}
      <Text
        style={{
          textDecorationLine:
            token('menubar-underline-keys') && altHeld() ? 'underline' : 'none',
        }}
      >
        {parts()[1]}
      </Text>
      {parts()[2]}
    </Text>
  );
}

/** The time of day at the end of the bar (`clock`), as the desktops of the
 * 1990s showed it, every 15 seconds. */
function Clock() {
  const format = () =>
    new Date().toLocaleTimeString(language(), {
      hour: 'numeric',
      minute: '2-digit',
    });
  const now = signal(format());
  // Not while the window is out of sight; it catches up on return.
  effect(() => {
    if (lifecycle() === 'background') return;
    now.set(format());
    const timer = setInterval(() => now.set(format()), 15_000);
    cleanup(() => clearInterval(timer));
  });
  return (
    <Text
      class="text-menubar-foreground"
      style={{
        fontSize: type.menu,
        fontVariant: ['tabular-nums'],
        marginRight: 10,
      }}
    >
      {now()}
    </Text>
  );
}

/** The hidden menu bar, shown for a moment until a menu is used. */
const peek = signal(false);
let altAlone = false;
/** Alt is held: access keys show underlined (`MenuAcceleratorLabel`). */
const altHeld = signal(false);
/** The menu of the bar that is open, by its label. */
const openMenu = signal('');

/** macOS has its menus in the system's bar unless the skin copies a Windows
 * desktop (`drawsMenuBar`). */
export const drawsMenuBar = () =>
  platform.os !== 'macos' || token('titlebar-own-buttons-on-mac') === 1;

/** The app draws the window's title bar. The legacy look keeps the
 * system's frame until "Hide the title bar" puts its menu bar there. */
export const ownTitle = () =>
  token('titlebar-height') > 0 &&
  !systemTitleBar() &&
  (skin() !== LEGACY_SKIN ||
    (hideTitleBar() && !hideMenuBar() && drawsMenuBar()));

/** A press on the page at [y] puts the peeking menu bar away; [bars] is
 * where the window's bars end. */
export function pressedAt(y: number, bars: number) {
  if (peek() && openMenu() === '' && y > bars) peek.set(false);
}
/** Where the window's bars end. */
export const barsHeight = signal(0);

/** Alt pressed and let go on its own shows the hidden menu bar for a
 * moment, and hides it again (`_WindowChromeState._onKey`); for the
 * window's root view. */
export const menuBarKeys = {
  onKeyDown: (e: KeyEvent) => {
    altHeld.set(e.key === 'Alt' || e.modifiers.alt === true);
    altAlone =
      e.key === 'Alt' &&
      !e.modifiers.control &&
      !e.modifiers.shift &&
      !e.modifiers.platform;
    if (e.key === 'Escape') peek.set(false);
  },
  onKeyUp: (e: KeyEvent) => {
    if (e.key === 'Alt') altHeld.set(false);
    if (e.key === 'Alt' && altAlone && hideMenuBar()) peek.set(!peek());
    altAlone = false;
  },
};

/** The skin's menu bar: its menus' titles in a row, as a desktop's, its
 * clock at the end where the skin has one. */
function MenuRow() {
  const open = openMenu;
  cleanup(() => open.set(''));
  const round = () => token('menu-radius') > 0;
  return (
    <View style={{flexDirection: 'row', alignItems: 'center', height: '100%'}}>
      <Toolbar
        accessibilityLabel={tr('Show the menu bar')}
        style={{
          flex: 1,
          flexDirection: 'row',
          alignItems: 'center',
          height: '100%',
          paddingHorizontal: space.xs,
        }}
      >
        <Each of={menus(token('menubar-app-menu') === 1)}>
          {menu => (
            <Menu
              offset={0}
              open={open() === menu().label}
              popupClass={`bg-menu border border-menu-border min-w-45 ${round() ? 'rounded-b-(--menu-radius) p-1' : 'p-0.5'}`}
              onOpenChange={e => {
                // Another menu may have taken its place already.
                if (e.open) open.set(menu().label);
                else if (open() === menu().label) open.set('');
              }}
              trigger={
                <View
                  role="button"
                  accessibilityLabel={tr(menu().label).replace('&', '')}
                  accessibilityState={{expanded: open() === menu().label}}
                  class={
                    open() === menu().label
                      ? 'bg-menubar-highlight'
                      : 'hover:bg-menubar-highlight'
                  }
                  style={{
                    height: token('menubar-height') - 2,
                    justifyContent: 'center',
                    paddingHorizontal: 10,
                  }}
                >
                  <Keyed
                    label={menu().label}
                    bold={menu().bold}
                    class={
                      open() === menu().label
                        ? 'text-menubar-highlight-foreground'
                        : 'text-menubar-foreground'
                    }
                  />
                </View>
              }
            >
              <Each of={menu().items}>
                {item => <MenuEntry item={item()} />}
              </Each>
            </Menu>
          )}
        </Each>
      </Toolbar>
      <If when={token('menubar-clock')}>
        <Clock />
      </If>
    </View>
  );
}

function MenuEntry(props: {item: Item}): JSX.Element {
  const round = () => token('menu-radius') > 0;
  const keys = (entry: Entry) =>
    entry.key ?? (entry.keys ? keysOf(entry.keys)[0] : undefined);
  return (
    <If
      when={props.item !== 'divider' ? props.item : null}
      else={<MenuSeparator class="bg-menu-foreground/30 h-px my-0.75 mx-1" />}
    >
      {entry => (
        <MenuItem
          class={`group h-7.5 px-2 flex-row items-center gap-2 hover:bg-menubar-highlight focus:bg-menubar-highlight disabled:hover:bg-transparent ${round() ? 'rounded-sm' : ''}`}
          disabled={!entry().run}
          checked={entry().checked}
          onSelect={() => {
            // What it switches may make the menus anew, which would leave
            // this one open.
            openMenu.set('');
            peek.set(false);
            entry().run?.();
          }}
          indicator={<Icon name="check" size={16} tone="menu-foreground" />}
          indicatorClass={
            entry().checked === undefined
              ? 'w-4 opacity-0'
              : 'w-4 opacity-0 checked:opacity-100'
          }
        >
          <Keyed
            label={entry().label}
            class="text-menu-foreground group-hover:text-menubar-highlight-foreground group-focus:text-menubar-highlight-foreground group-disabled:opacity-40 flex-1"
          />
          <If when={keys(entry())}>
            {key => (
              <Text
                class="text-menu-foreground group-hover:text-menubar-highlight-foreground group-disabled:opacity-40"
                style={{
                  fontSize: type.caption,
                  marginLeft: space.lg,
                  opacity: 0.7,
                }}
              >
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
  // macOS's own menu bar carries the app's commands too (the NSH design
  // guide's application menu); it follows the language and what plays.
  if (platform.os === 'macos') {
    effect(() => ApplicationMenu.setApplicationMenu(applicationMenu()));
  }
  const win = currentWindow();
  const menuBar = () =>
    ownTitle() && token('menubar-height') > 0 && drawsMenuBar();
  // Alt and a menu's letter opens it, showing a hidden bar.
  if (platform.os !== 'macos') {
    let unbind: (() => void) | undefined;
    effect(() => {
      const table: Record<string, () => void> = {};
      if (menuBar()) {
        for (const menu of menus(token('menubar-app-menu') === 1)) {
          const word = tr(menu.label);
          const letter = word[word.indexOf('&') + 1];
          if (!word.includes('&') || !letter) continue;
          table[`alt+${letter.toLowerCase()}`] = () => {
            if (hideMenuBar()) peek.set(true);
            openMenu.set(menu.label);
          };
        }
      }
      untracked(() => {
        unbind?.();
        unbind = keymap.bind(table);
      });
    });
    cleanup(() => unbind?.());
  }
  const menuShown = () => menuBar() && (!hideMenuBar() || peek());
  const merged = () => menuShown() && hideTitleBar();
  /** macOS keeps its red, amber and green buttons unless the skin copies a
   * Windows desktop (`buttons.onMac: own`). */
  const systemButtons = () =>
    platform.os === 'macos' && !token('titlebar-own-buttons-on-mac');
  const height = () =>
    merged()
      ? Math.max(token('menubar-height'), token('window-button-height') + 4)
      : token('titlebar-height');
  effect(() =>
    win.set(
      ownTitle()
        ? systemButtons()
          ? {frame: 'default', titleBar: {style: 'hidden', height: height()}}
          : {frame: 'none', titleBar: {style: 'default'}}
        : {frame: 'default', titleBar: {style: 'default'}},
    ),
  );
  const active = () => win.state()?.focused !== false;
  const split = () => token('titlebar-buttons-split') === 1;
  const left = () => !split() && token('titlebar-buttons-left') === 1;
  const ink = () =>
    active() || merged()
      ? 'text-titlebar-foreground'
      : 'text-titlebar-inactive-foreground';
  const showMenus = () => (
    <If when={menuBar() && hideMenuBar()}>
      <Pressable
        look="bar"
        accessibilityLabel={tr('Show the menu bar')}
        tip={tr('Show the menu bar')}
        onPress={() => peek.set(!peek())}
        style={{
          width: Math.max(token('window-button-width'), 24),
          height: Math.max(token('window-button-height'), 24),
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <Icon name="listFill" size={16} tone="titlebar-foreground" />
      </Pressable>
    </If>
  );
  const title = () => (
    <View
      style={{
        flex: 1,
        flexDirection: 'row',
        justifyContent: token('titlebar-center') ? 'center' : 'flex-start',
      }}
    >
      <View
        class={token('titlebar-plate-shown') ? 'bg-titlebar-plate' : undefined}
        style={{
          paddingHorizontal: token('titlebar-plate-shown') ? 8 : 0,
          flexShrink: 1,
        }}
      >
        <Text
          class={ink()}
          style={{fontSize: type.menu, fontWeight: '700', numberOfLines: 1}}
        >
          Lumtub
        </Text>
      </View>
    </View>
  );
  const middle = () =>
    merged() ? (
      <View style={{flex: 1, height: '100%'}}>
        <MenuRow />
      </View>
    ) : (
      title()
    );
  const icon = () => (
    <If when={!merged() && token('titlebar-icon')}>
      <View style={{marginLeft: 6}}>
        <Icon name="playFill" size={16} tone="titlebar-foreground" />
      </View>
    </If>
  );
  const layout = () =>
    systemButtons() ? 'system' : split() ? 'split' : left() ? 'left' : 'right';
  const row = () => (
    <>
      <If when={layout() === 'system'}>
        {icon()}
        <View style={{width: 8}} />
        {middle()}
        {showMenus()}
      </If>
      <If when={layout() === 'split'}>
        <View style={{width: 8}} />
        <WindowButtons only="close" />
        <View style={{width: merged() ? 8 : 4}} />
        {middle()}
        <View style={{width: 4}} />
        {showMenus()}
        <WindowButtons only="others" />
        <View style={{width: 8}} />
      </If>
      <If when={layout() === 'left'}>
        <View style={{width: 9}} />
        <WindowButtons />
        <View style={{width: 6}} />
        <If when={!merged()}>{showMenus()}</If>
        {icon()}
        <View style={{width: merged() ? 0 : 8}} />
        {middle()}
        <If when={!merged() && token('titlebar-center')}>
          <View style={{width: token('window-button-width') * 3 + 23}} />
        </If>
      </If>
      <If when={layout() === 'right'}>
        {icon()}
        <View style={{width: merged() ? 0 : 8}} />
        {middle()}
        <If when={!merged()}>{showMenus()}</If>
        <WindowButtons />
        <View style={{width: 3}} />
      </If>
    </>
  );
  // The skin's paint goes under macOS's own buttons too: NSH's row keeps
  // only what it holds clear of them.
  const bar = () => (
    <Surface
      part={
        merged()
          ? 'menuBar'
          : active() || !token('titlebar-inactive-shown')
            ? 'titleBar'
            : 'titleBarInactive'
      }
      plain="border-b border-titlebar-border bg-titlebar"
      style={{height: titleBar().height || height()}}
    >
      <WindowTitleBar style={{flex: 1, alignItems: 'center'}}>
        {row()}
      </WindowTitleBar>
    </Surface>
  );
  // Above the title bar or below it, its empty part moves the window too.
  const menuRow = () => (
    <View desktop={{windowDrag: true}}>
      <Surface
        part="menuBar"
        plain="bg-menubar"
        style={{height: token('menubar-height')}}
      >
        <MenuRow />
      </Surface>
    </View>
  );

  return (
    <If when={ownTitle()}>
      <View onLayout={e => barsHeight.set(e.bounds.size.height)}>
        <If when={menuShown() && !merged() && token('menubar-top')}>
          {menuRow()}
        </If>
        {bar()}
        <If when={menuShown() && !merged() && !token('menubar-top')}>
          {menuRow()}
        </If>
      </View>
    </If>
  );
}

/** Frameless windows (a skin drawing its own title bar off Windows, where
 * the system keeps its invisible borders) resize by thin edges and corners
 * the app lays over the window's sides. */
export function ResizeEdges() {
  const shown = () =>
    ownTitle() &&
    platform.os === 'linux' &&
    currentWindow().state()?.mode === 'normal';
  const EDGE = 5;
  const edges: {edge: ResizeEdge; style: ViewStyle}[] = [
    {edge: 'top', style: {top: 0, left: EDGE, right: EDGE, height: EDGE}},
    {edge: 'bottom', style: {bottom: 0, left: EDGE, right: EDGE, height: EDGE}},
    {edge: 'left', style: {left: 0, top: EDGE, bottom: EDGE, width: EDGE}},
    {edge: 'right', style: {right: 0, top: EDGE, bottom: EDGE, width: EDGE}},
    {
      edge: 'topLeft',
      style: {left: 0, top: 0, width: EDGE * 2, height: EDGE * 2},
    },
    {
      edge: 'topRight',
      style: {right: 0, top: 0, width: EDGE * 2, height: EDGE * 2},
    },
    {
      edge: 'bottomLeft',
      style: {left: 0, bottom: 0, width: EDGE * 2, height: EDGE * 2},
    },
    {
      edge: 'bottomRight',
      style: {right: 0, bottom: 0, width: EDGE * 2, height: EDGE * 2},
    },
  ];
  return (
    <If when={shown()}>
      <Each of={edges}>
        {e => (
          <View
            accessible={false}
            desktop={{windowResize: e().edge}}
            style={{position: 'absolute', ...e().style}}
          />
        )}
      </Each>
    </If>
  );
}
