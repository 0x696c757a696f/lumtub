import {type JSX, View, windowSize} from 'nsh';
import {Sheet} from 'nsh/base';
import {rtl, tr} from '../app/l10n';

import {tv, TV, TvLayer} from '../app/tv';
import {tint} from './colors';
import {space} from './tokens';

/** The grabber, and the room round it: a finger's 48 points high. */
const GRABBER = {width: 32, height: 4, around: 22};

/** The dimming of the page beside a sheet (`Colors.black26`). */
const BESIDE = 0.26;

/** The height a sheet from the bottom may take: the room under a video
 * across the top, or half the window (`showPanel`). */
export function underVideo(): number {
  const window = windowSize();
  return Math.max(window.height / 2, window.height - (window.width * 9) / 16);
}

/** What a sheet at the side is wider than its content on a TV, whose
 * screen's edge may be cut off: with the content's own padding it is the
 * safe area. */
export const safeBeside = () => (tv() ? TV.safeX - space.lg : 0);

/** A sheet over the page: from the window's end edge, as high as it and
 * [width] wide (`showSideSheet`), or from the [bottom] with a grabber, up
 * to a video across the top, as high as its content unless [whole]. A
 * press beside it, Back and a swipe ask to [onClose] it; [onGone] once it
 * has slid away. */
export function EdgeSheet(props: {
  open: boolean;
  label: string;
  bottom: boolean;
  width: number;
  whole?: boolean;
  /** The most of the window's height it takes from the bottom, where it is
   * not kept under a video. */
  most?: `${number}%`;
  onClose: () => void;
  onGone: () => void;
  children: JSX.Element;
}) {
  const beside = () =>
    tv()
      ? safeBeside()
      : rtl()
        ? 'env(safe-area-inset-left)'
        : 'env(safe-area-inset-right)';
  return (
    <Sheet
      open={props.open}
      side={props.bottom ? 'bottom' : rtl() ? 'left' : 'right'}
      closeOnSwipe
      grabber={props.bottom}
      grabberStyle={{
        alignSelf: 'center',
        paddingVertical: GRABBER.around,
        paddingHorizontal: GRABBER.around,
      }}
      grabberContent={
        <View
          class="bg-muted-foreground rounded-full"
          style={{width: GRABBER.width, height: GRABBER.height}}
        />
      }
      grabberAccessibilityLabel={tr('Close')}
      accessibilityLabel={props.label}
      backdropStyle={{backgroundColor: tint('video', BESIDE)}}
      popupClass={
        props.bottom
          ? 'bg-dialog border-t border-border rounded-t-(--radius-lg)'
          : rtl()
            ? 'bg-dialog border-r border-border'
            : 'bg-dialog border-l border-border'
      }
      popupStyle={
        props.bottom
          ? {
              ...(props.whole ? {height: underVideo()} : {}),
              maxHeight: props.most ?? (props.whole ? '90%' : underVideo()),
              paddingBottom: 'env(safe-area-inset-bottom)',
            }
          : {
              width: props.width + safeBeside(),
              paddingTop: tv() ? TV.safeY : 'env(safe-area-inset-top)',
              paddingBottom: tv() ? TV.safeY : 'env(safe-area-inset-bottom)',
              paddingLeft: rtl() ? beside() : 0,
              paddingRight: rtl() ? 0 : beside(),
            }
      }
      onOpenChange={e => !e.open && props.onClose()}
      onClose={() => props.onGone()}
    >
      <TvLayer.Provider value="none">{props.children}</TvLayer.Provider>
    </Sheet>
  );
}
