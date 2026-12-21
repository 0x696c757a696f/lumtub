import {type JSX, signal} from 'nsh';
import {ContextMenu} from 'nsh/base';
import {touchFirst} from '../app/form';
import {knock} from '../app/haptics';
import type {VideoSummary} from 'lumtub-native';

/** The items of a video's context menu, which the app gives (Play, the
 * queue, its playlists); [open] plays the video as a press on its card
 * does. None, and videos have no menu. */
export const videoMenu = signal<
  ((video: VideoSummary, open?: () => void) => JSX.Element) | null
>(null);

/** The menu's popup, as the app's other menus. */
export const MENU_POPUP =
  'bg-popover border border-border rounded-(--radius-lg) p-1 min-w-55 max-h-130 shadow-lg';
export const MENU_ITEM =
  'text-popover-foreground rounded-(--radius) px-2 h-8 flex-row items-center gap-2 hover:bg-accent focus:bg-accent active:bg-accent/80 disabled:opacity-38';

/** The look of every select's list: a popup at the trigger on the
 * desktops, a sheet at the bottom on touch screens, whose rows are tall
 * enough for a finger. */
export const SELECT_LOOK = {
  popupClass: touchFirst
    ? 'bg-popover border border-border rounded-t-(--radius-lg) px-2 pt-2 pb-8 max-h-[70%]'
    : 'bg-popover border border-border rounded-(--radius-lg) p-1 max-h-130 shadow-lg',
  backdropClass: 'bg-scrim/40',
  popupStyle: touchFirst ? {} : {minWidth: 160},
  itemClass: `text-popover-foreground rounded-(--radius) px-3 ${touchFirst ? 'py-3' : 'py-1.5'} justify-center hover:bg-accent focus:bg-accent active:bg-accent/80 disabled:opacity-38 selected:bg-selected selected:text-selected-foreground`,
  searchClass: `text-foreground bg-card border border-input rounded-(--radius) px-3 ${touchFirst ? 'h-11 mb-2' : 'h-8 mb-1'}`,
} as const;

/** The list of a pick: a popup at its trigger on a phone too, as Flutter's
 * `PopupMenuButton`, its rows as tall as a finger needs. */
export const POPOVER_LOOK = {
  ...SELECT_LOOK,
  presentation: 'popover',
  popupClass:
    'bg-popover border border-border rounded-(--radius-lg) p-1 max-h-130 shadow-lg',
  popupStyle: {minWidth: 160, maxWidth: 360},
} as const;

/** [children] with the video's context menu (a right click, Shift+F10 or
 * the Menu key), as the Flutter app's video cards
 * (lib/ui/video_context_menu.dart). */
export function WithVideoMenu(props: {
  video: VideoSummary;
  width?: number;
  disabled?: boolean;
  /** What a press on the video does, for the menu's Play. */
  onOpen?: () => void;
  /** Open, as the app asks (a TV card's held OK), with what changes it. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  children: JSX.Element;
}) {
  return (
    <If when={props.disabled ? null : videoMenu()} else={props.children}>
      {menu => (
        <ContextMenu
          trigger={props.children}
          style={props.width ? {width: props.width} : undefined}
          popupClass={MENU_POPUP}
          {...(props.onOpenChange ? {open: props.open ?? false} : {})}
          onOpenChange={e => {
            // A firmer knock as a held finger opens it (`Haptics.menu`).
            if (e.open) knock();
            props.onOpenChange?.(e.open);
          }}
        >
          {menu()(props.video, props.onOpen)}
        </ContextMenu>
      )}
    </If>
  );
}
