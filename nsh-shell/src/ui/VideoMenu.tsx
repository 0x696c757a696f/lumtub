import {type JSX, signal, View} from 'nsh';
import {ContextMenu, Menu} from 'nsh/base';
import {m3Look} from './m3';
import {fingers, moving, slopFor, STATE_LAYER} from './tokens';
import {touchFirst} from '../app/form';
import {knock} from '../app/haptics';
import {tr} from '../app/l10n';
import {tv, tvPopup} from '../app/tv';
import {Icon} from './Icon';
import type {VideoSummary} from 'lumtub-native';

/** What a card's list lets its menu do. */
export interface CardActions {
  /** Takes the video off the list the card is in. */
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
}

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

/** A menu's popup surface: nsh-m3's (its surface container, a 16-point
 * corner) in the Legacy look, else the app's; [size] its width and height
 * limits and shadow. */
export function popupSurface(size: string): string {
  const move = moving('transition-all duration-300 ease-out');
  return m3Look()
    ? `bg-m3-surface-container border border-border rounded-2xl ${move} ${size}`
    : `bg-popover border border-border rounded-(--radius-lg) ${move} ${size}`;
}

/** A popup coming out of its anchor and going (`PopupMenuButton`: it
 * grows from the corner over its button as it fades in, and only fades
 * out, in two thirds of the time). The sheets of touch screens slide by
 * themselves and take neither. */
export const POPUP_MOTION = {
  popupStartingClass: 'opacity-0 scale-75',
  popupEndingClass: 'opacity-0 duration-200',
};

/** The menu's popup, as the app's other menus. */
export const menuPopup = (origin = 'origin-top-right') =>
  popupSurface(`p-1 min-w-55 max-h-130 shadow-lg ${origin}`);

/** An item of a menu: nsh-m3's in the Legacy look has a 12-point corner. */
export const menuItem = () =>
  `text-popover-foreground ${m3Look() ? 'rounded-xl' : 'rounded-(--radius)'} px-2 ${fingers() ? 'h-12' : 'h-8'} flex-row items-center gap-2 ${STATE_LAYER} focus:bg-foreground/8 disabled:opacity-38`;

/** The class of a select's item, [pad] its padding. */
const selectItem = (pad: string) =>
  `text-popover-foreground ${m3Look() ? 'rounded-xl' : 'rounded-(--radius)'} px-3 ${pad} justify-center ${STATE_LAYER} focus:bg-foreground/8 disabled:opacity-38 selected:bg-selected selected:text-selected-foreground`;

/** The look of every select's list: a popup at the trigger on the
 * desktops, a sheet at the bottom on touch screens, whose rows are tall
 * enough for a finger. Its classes follow the look as a page reads them. */
export const SELECT_LOOK = {
  get popupClass() {
    return touchFirst
      ? 'bg-dialog border border-border rounded-t-(--radius-lg) px-2 pt-2 pb-8 max-h-[70%]'
      : popupSurface('p-1 max-h-130 shadow-lg origin-top');
  },
  ...POPUP_MOTION,
  backdropClass: 'bg-scrim/40',
  popupStyle: touchFirst ? {} : {minWidth: 160},
  get itemClass() {
    return selectItem(touchFirst ? 'py-3 min-h-12' : 'py-1.5');
  },
  searchClass: `text-foreground bg-field border border-input rounded-(--radius) px-3 ${touchFirst ? 'h-11 mb-2' : 'h-8 mb-1'}`,
};

/** The list of a pick on a TV: a sheet of rows as tall as a remote's stop
 * (docs/TV.md: choices open as sheets, not small menus). */
export const TV_SHEET_LOOK = {
  presentation: 'sheet' as const,
  get popupClass() {
    return SELECT_LOOK.popupClass;
  },
  ...POPUP_MOTION,
  backdropClass: SELECT_LOOK.backdropClass,
  get itemClass() {
    return selectItem('py-3 min-h-14');
  },
};

/** The list of a pick: a popup at its trigger on a phone too, as Flutter's
 * `PopupMenuButton`, its rows as tall as a finger needs. */
export const POPOVER_LOOK = {
  presentation: 'popover' as const,
  get popupClass() {
    return popupSurface('p-1 max-h-130 shadow-lg origin-top');
  },
  ...POPUP_MOTION,
  backdropClass: SELECT_LOOK.backdropClass,
  popupStyle: {minWidth: 160, maxWidth: 360},
  get itemClass() {
    return SELECT_LOOK.itemClass;
  },
  searchClass: SELECT_LOOK.searchClass,
};

/** How a pick's list comes up: a TV's sheet, or the popup at its trigger. */
export const pickLook = () => (tv() ? TV_SHEET_LOOK : POPOVER_LOOK);

/** The ⋮ at a card's foot that opens its menu (`CardMenuDots`), wider
 * for a finger. */
export function VideoMenuButton(
  props: CardActions & {video: VideoSummary; onOpen: () => void},
) {
  return (
    <If when={videoMenu()}>
      {menu => (
        <Menu
          accessibilityLabel={tr('More (Menu key)')}
          placement="bottom"
          align="end"
          popupClass={menuPopup()}
          {...POPUP_MOTION}
          trigger={
            <View
              class={`rounded-full ${STATE_LAYER}`}
              hitSlop={{
                top: slopFor(24),
                bottom: slopFor(24),
                left: slopFor(fingers() ? 40 : 24),
                right: slopFor(fingers() ? 40 : 24),
              }}
              style={{
                width: fingers() ? 40 : 24,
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
          }
        >
          {menu()(props.video, props.onOpen, props)}
        </Menu>
      )}
    </If>
  );
}

/** [children] with the video's context menu (a right click, Shift+F10 or
 * the Menu key), as the Flutter app's video cards
 * (lib/ui/video_context_menu.dart). */
export function WithVideoMenu(
  props: CardActions & {
    video: VideoSummary;
    width?: number;
    disabled?: boolean;
    /** What a press on the video does, for the menu's Play. */
    onOpen?: () => void;
    /** Open, as the app asks (a TV card's held OK), with what changes it. */
    open?: boolean;
    onOpenChange?: (open: boolean) => void;
    children: JSX.Element;
  },
) {
  const popup = tvPopup();
  return (
    <If when={props.disabled ? null : videoMenu()} else={props.children}>
      {menu => (
        <ContextMenu
          trigger={props.children}
          style={props.width ? {width: props.width} : undefined}
          popupClass={menuPopup('origin-top-left')}
          {...POPUP_MOTION}
          {...(props.onOpenChange ? {open: props.open ?? false} : {})}
          onOpenChange={e => {
            // A firmer knock as a held finger opens it (`Haptics.menu`).
            if (e.open) knock();
            props.onOpenChange?.(e.open);
            popup(e.open);
          }}
        >
          {menu()(props.video, props.onOpen, props)}
        </ContextMenu>
      )}
    </If>
  );
}
