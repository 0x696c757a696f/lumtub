import {type JSX, signal, View} from 'nsh';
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

/** The ⋮ at a card's foot that opens its menu (`CardMenuDots`), wider
 * for a finger. */
export function VideoMenuButton(
  props: CardActions & {video: VideoSummary; onOpen: () => void},
) {
  return (
    <If when={videoMenu()}>
      {menu => (
        <Menu
          placement="bottom"
          align="end"
          {...menuLook(asSheet())}
          trigger={
            <View
              role="button"
              accessibilityLabel={tr('More (Menu key)')}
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
          <MenuBody sheet={asSheet()} title={titleFor(props.video)}>
            {menu()(props.video, props.onOpen, props)}
          </MenuBody>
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
          {...menuLook(asSheet(), 'origin-top-left')}
          {...(props.onOpenChange ? {open: props.open ?? false} : {})}
          onOpenChange={e => {
            // A firmer knock as a held finger opens it (`Haptics.menu`).
            if (e.open) knock();
            props.onOpenChange?.(e.open);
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
