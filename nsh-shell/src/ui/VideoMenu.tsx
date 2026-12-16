import {type JSX, signal} from 'nsh';
import {ContextMenu} from 'nsh/base';
import type {VideoSummary} from 'lumtub-native';

/** The items of a video's context menu, which the app gives (Favorites,
 * Watch later, its playlists); none, and videos have no menu. */
export const videoMenu = signal<((video: VideoSummary) => JSX.Element) | null>(
  null,
);

/** The menu's popup, as the app's other menus. */
export const MENU_POPUP =
  'bg-popover border border-border rounded-(--radius-lg) p-1 min-w-[220px] max-h-[520px]';
export const MENU_ITEM =
  'text-popover-foreground rounded-(--radius) px-2 h-8 flex-row items-center gap-2 hover:bg-accent focus:bg-accent';

/** [children] with the video's context menu (a right click, Shift+F10 or
 * the Menu key), as the Flutter app's video cards
 * (lib/ui/video_context_menu.dart). */
export function WithVideoMenu(props: {
  video: VideoSummary;
  width?: number;
  disabled?: boolean;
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
          {...(props.onOpenChange
            ? {
                open: props.open ?? false,
                onOpenChange: (e: {open: boolean}) =>
                  props.onOpenChange?.(e.open),
              }
            : {})}
        >
          {menu()(props.video)}
        </ContextMenu>
      )}
    </If>
  );
}
