import {
  computed,
  type JSX,
  type Point,
  type PressEvent,
  signal,
  untracked,
  View,
  type ViewRef,
} from 'nsh';
import {ContextMenu, Menu} from 'nsh/base';
import {titleFor} from '../app/dearrow';
import {knock} from '../app/haptics';
import {tr} from '../app/l10n';
import {tvPopup} from '../app/tv';
import {Icon} from './Icon';
import {MenuBody} from './Menu';
import {asSheet, menuLook} from './menu-look';
import {fingers, slopFor, STATE_LAYER} from './tokens';
import type {VideoSummary} from 'lumtub-native';

/** What a card's list lets its menu do. */
export interface CardActions {
  /** Takes the video off the list the card is in. */
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
}

/** What a menu of a video is about. */
type MenuOwner = CardActions & {
  video: VideoSummary;
  /** What a press on the video does, for the menu's Play. */
  onOpen?: () => void;
  /** Takes the keyboard back after a menu it opened. */
  returnFocus?: () => void;
};

/** The items of a video's context menu, which the app gives (Play, the
 * queue, its playlists); [open] plays the video as a press on its card
 * does. None, and videos have no menu. */
export const videoMenu = signal<
  | ((
      video: VideoSummary,
      open?: () => void,
      actions?: CardActions,
    ) => JSX.Element)
  | null
>(null);

/** Where a menu was asked for, in the view it belongs to, and whether by
 * the keyboard, which then starts at its first item. */
interface Asked {
  left: number;
  top: number;
  width: number;
  height: number;
  keyed: boolean;
}

/** The menu of one video, made as it is asked for and gone once closed: a
 * list has a card's two menus dozens of times, and each costs more than the
 * card's picture. */
function createVideoMenu(props: MenuOwner, align: 'start' | 'end') {
  const asked = signal<Asked | null>(null);
  const open = signal(false);
  const look = computed(() =>
    menuLook(
      asSheet(),
      align === 'end' ? 'origin-top-right' : 'origin-top-left',
    ),
  );
  /** Under what asked: a view of its size that takes no touches. */
  const place = (at: Asked) => (
    <View
      style={{
        position: 'absolute',
        left: at.left,
        top: at.top,
        width: at.width,
        height: at.height,
        pointerEvents: 'none',
      }}
    />
  );
  const change = (e: {open: boolean}) => open.set(e.open);
  const closed = () => {
    const keyed = untracked(asked)?.keyed;
    asked.set(null);
    if (keyed) props.returnFocus?.();
  };
  const body = () => (
    <MenuBody sheet={asSheet()} title={titleFor(props.video)}>
      {videoMenu()?.(props.video, props.onOpen, props)}
    </MenuBody>
  );
  return {
    open,
    ask(at: Asked) {
      asked.set(at);
      open.set(true);
    },
    view: () => (
      <If when={asked()}>
        {at => (
          <If
            when={at().keyed}
            else={
              <Menu
                open={open()}
                onOpenChange={change}
                onClose={closed}
                placement="bottom"
                align={align}
                offset={0}
                {...look()}
                trigger={place(at())}
              >
                {body()}
              </Menu>
            }
          >
            <ContextMenu
              open={open()}
              onOpenChange={change}
              onClose={closed}
              {...look()}
              trigger={place(at())}
            >
              {body()}
            </ContextMenu>
          </If>
        )}
      </If>
    ),
  };
}

/** The ⋮ at a card's foot that opens its menu (`CardMenuDots`), wider
 * for a finger. */
export function VideoMenuButton(props: MenuOwner) {
  const width = () => (fingers() ? 40 : 24);
  let dots: ViewRef | undefined;
  const menu = createVideoMenu(
    {
      get video() {
        return props.video;
      },
      get onOpen() {
        return props.onOpen;
      },
      get onRemove() {
        return props.onRemove;
      },
      get removeLabel() {
        return props.removeLabel;
      },
      returnFocus: () => dots?.focus(),
    },
    'end',
  );
  return (
    <If when={videoMenu()}>
      <View>
        <View
          ref={(view: ViewRef) => (dots = view)}
          role="button"
          accessibilityLabel={tr('More (Menu key)')}
          accessibilityState={{expanded: menu.open(), hasPopup: true}}
          class={`rounded-full ${STATE_LAYER}`}
          hitSlop={{
            top: slopFor(24),
            bottom: slopFor(24),
            left: slopFor(width()),
            right: slopFor(width()),
          }}
          onPress={e =>
            menu.ask({
              left: 0,
              top: 0,
              width: width(),
              height: 24,
              keyed: e.clickCount === 0,
            })
          }
          style={{
            width: width(),
            height: 24,
            alignItems: 'center',
            justifyContent: 'center',
          }}
        >
          <Icon
            name="dotsThreeVertical"
            size={fingers() ? 18 : 16}
            tone="muted-foreground"
          />
        </View>
        {menu.view()}
      </View>
    </If>
  );
}

/** [children] with the video's context menu (a right click, a held finger,
 * Shift+F10 or the Menu key), as the Flutter app's video cards
 * (lib/ui/video_context_menu.dart). They give what takes their presses the
 * handler of a held finger they are given. */
export function WithVideoMenu(
  props: MenuOwner & {
    width?: number;
    disabled?: boolean;
    children: (hold?: (e: PressEvent) => void) => JSX.Element;
  },
) {
  const menu = createVideoMenu(props, 'start');
  const at = (point: Point, keyed: boolean, height = 0) => {
    // A firmer knock as a held finger opens it (`Haptics.menu`).
    knock();
    menu.ask({
      left: keyed ? 0 : point.x,
      top: keyed ? 0 : point.y,
      width: 0,
      height,
      keyed,
    });
  };
  const has = () => !props.disabled && !!videoMenu();
  const hold = () =>
    fingers() && has() ? (e: PressEvent) => at(e.position, false) : undefined;
  return (
    <View
      style={props.width ? {width: props.width} : undefined}
      onContextMenu={
        has()
          ? e =>
              // Asked for by the keyboard, it goes under the card, whose
              // bottom is where the event is.
              e.pointerType === null
                ? at(e.position, true, e.position.y)
                : at(e.position, false)
          : undefined
      }
    >
      {props.children(hold())}
      {menu.view()}
    </View>
  );
}

/** [children], a TV card, with the video's menu: OK held or the Menu key
 * opens it, as the app asks ([open]) and is told. */
export function WithTvVideoMenu(
  props: MenuOwner & {
    width?: number;
    open: boolean;
    onOpenChange: (open: boolean) => void;
    children: JSX.Element;
    /** A playlist: it has no video's menu. */
    disabled?: boolean;
  },
) {
  const popup = tvPopup();
  const look = computed(() => menuLook(asSheet(), 'origin-top-left'));
  return (
    <If when={props.disabled ? undefined : videoMenu()} else={props.children}>
      {menu => (
        <ContextMenu
          trigger={props.children}
          style={props.width ? {width: props.width} : undefined}
          {...look()}
          open={props.open}
          onOpenChange={e => {
            if (e.open) knock();
            props.onOpenChange(e.open);
            popup(e.open);
          }}
        >
          <MenuBody sheet={asSheet()} title={titleFor(props.video)}>
            {menu()(props.video, props.onOpen, props)}
          </MenuBody>
        </ContextMenu>
      )}
    </If>
  );
}
