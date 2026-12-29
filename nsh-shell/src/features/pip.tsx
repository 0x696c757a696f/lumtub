import {VideoWindow} from 'lumtub-native';
import {
  type Bounds,
  cleanup,
  computed,
  effect,
  type Size,
  Text,
  untracked,
  View,
} from 'nsh';
import {displays, type WindowPlacement, type WindowRef} from 'nsh/desktop';
import {keepAboveOnKde} from '../app/keep-above';
import {tr} from '../app/l10n';
import {longSeekSeconds} from '../app/preferences';
import {Button, moving, space, tint, type, VideoSeekBar} from '../ui';

/** The picture's short side in picture in picture, and how far from the
 * screen's edges it first opens, in points (lib/app_window.dart). */
const PIP_SIDE = 280;
const PIP_MARGIN = 16;
/** The least short side it may be made, in points. */
const PIP_LEAST = 140;
/** The least short side of a window in the shape of its video, in points. */
const SHAPED_LEAST = 360;
/** The window's least size the rest of the time (nsh.json `window.minSize`). */
const WINDOW_MIN_SIZE = {width: 480, height: 360};
/** The bottom-right corner that resizes it (`PipView`'s 18 points). */
const RESIZE_CORNER = 18;
/** The buttons' backing, 70 % black. */
const BACKING = () => tint('video', 0.7);

/** Where picture in picture was last left, so it opens there next time. */
let lastPip: Bounds | undefined;

/** The window's ratio for a video [aspect] (width over height): 16:9 when
 * unknown, and never extreme (`pipAspectOf`). */
function pipAspectOf(aspect: number): number {
  return Number.isFinite(aspect) && aspect > 0
    ? Math.min(3, Math.max(0.4, aspect))
    : 16 / 9;
}

function sizeFor(
  aspect: number,
  shortSide: number,
): {width: number; height: number} {
  const a = pipAspectOf(aspect);
  return a >= 1
    ? {width: shortSide * a, height: shortSide}
    : {width: shortSide, height: shortSide / a};
}

/**
 * Makes [win] the picture-in-picture window while [on] holds: no frame,
 * above the other windows, the video's ratio kept, 280 points on its short
 * side, in the screen's bottom-right corner or where it was last left. It
 * goes back where and how it was when [on] ends, kept on top when
 * [pinned] (`AppWindow.enterPip` / `exitPip`).
 */
export function usePipWindow(
  win: WindowRef,
  on: () => boolean,
  aspect: () => number,
  pinned: () => boolean,
): void {
  effect(() => {
    if (!on()) return;
    const before: WindowPlacement | undefined = untracked(
      () => win.state()?.placement,
    );
    untracked(() => {
      const state = win.state();
      if (state && state.mode !== 'normal') win.setMode('normal');
      const a = pipAspectOf(aspect());
      const size = lastPip
        ? {width: lastPip.size.width, height: lastPip.size.width / a}
        : sizeFor(a, PIP_SIDE);
      win.set({
        frame: 'none',
        level: 'floating',
        maximizable: false,
        aspectRatio: a,
        minSize: sizeFor(a, PIP_LEAST),
      });
      keepAboveOnKde(true);
      const area = (state?.display ?? displays().find(d => d.primary))
        ?.visibleBounds;
      if (!area) return win.setBounds({size});
      const right = area.origin.x + area.size.width - size.width;
      const bottom = area.origin.y + area.size.height - size.height;
      const origin = lastPip
        ? {
            x: Math.min(
              Math.max(lastPip.origin.x, area.origin.x),
              Math.max(area.origin.x, right),
            ),
            y: Math.min(
              Math.max(lastPip.origin.y, area.origin.y),
              Math.max(area.origin.y, bottom),
            ),
          }
        : {x: right - PIP_MARGIN, y: bottom - PIP_MARGIN};
      win.setBounds({origin, size});
    });
    cleanup(() => {
      lastPip = win.state()?.bounds ?? lastPip;
      keepAboveOnKde(untracked(pinned));
      win.set({
        level: untracked(pinned) ? 'floating' : 'normal',
        maximizable: true,
        aspectRatio: null,
        minSize: WINDOW_MIN_SIZE,
      });
      if (before) win.setPlacement(before);
    });
  });
  // Another video may have another ratio: the window follows it, as wide.
  effect(() => {
    const a = pipAspectOf(aspect());
    untracked(() => {
      const width = win.state()?.contentBounds.size.width;
      if (!on() || !width) return;
      win.set({aspectRatio: a, minSize: sizeFor(a, PIP_LEAST)});
      win.setBounds({size: {width, height: width / a}});
    });
  });
}

/**
 * Gives [win] the shape of the video that fills it while [on] holds, kept as
 * it is resized, so no bars are left round the picture; then the size it had
 * (`VideoShapedWindow`). A maximized or full screen window keeps its size.
 */
export function useVideoShape(
  win: WindowRef,
  on: () => boolean,
  aspect: () => number,
): void {
  let before: Size | undefined;
  const normal = computed(() => win.state()?.mode === 'normal');
  effect(() => {
    const ratio = on() ? VideoWindow.ratio(aspect()) : 0;
    const free = normal();
    untracked(() => {
      const state = win.state();
      if (ratio > 0 && free && state) {
        before ??= state.bounds.size;
        win.set({aspectRatio: ratio, minSize: sizeFor(ratio, SHAPED_LEAST)});
        const {width, height} = state.contentBounds.size;
        const area = state.display?.visibleBounds;
        if (!area) return;
        const next = VideoWindow.fitted(
          {...state.bounds.origin, ...state.bounds.size},
          width,
          height,
          ratio,
          {...area.origin, ...area.size},
        );
        win.setBounds({origin: next, size: next});
      } else if (before) {
        win.set({aspectRatio: null, minSize: WINDOW_MIN_SIZE});
        if (ratio > 0) return;
        if (free) win.setBounds({size: before});
        before = undefined;
      }
    });
  });
}

/**
 * What picture in picture shows over the video while the pointer is over
 * it (lib/ui/pip_view.dart `PipControls`): the title and a button to leave
 * on top, back, play and forward in the middle, the progress bar below,
 * clear of the resize corner. The rest of the picture drags the window.
 */
export function PipControls(props: {
  shown: boolean;
  title: string;
  playing: boolean;
  position: number;
  buffered: number;
  length: number;
  /** The window's short side, which the middle buttons grow with. */
  shortSide: number;
  onToggle: () => void;
  onSeek: (seconds: number) => void;
  onLeave: () => void;
}) {
  const scale = () => Math.min(2, Math.max(0.6, props.shortSide / PIP_SIDE));
  const seek = () => longSeekSeconds();
  const round = (size: number) => ({
    backgroundColor: BACKING(),
    borderRadius: size,
  });
  return (
    <View style={{position: 'absolute', left: 0, top: 0, right: 0, bottom: 0}}>
      <View
        accessible={false}
        testID="pip-press"
        desktop={{windowDrag: true}}
        style={{position: 'absolute', left: 0, top: 0, right: 0, bottom: 0}}
        // The first click of a double click has toggled already: the
        // second puts it back.
        onPress={e => {
          props.onToggle();
          if (e.clickCount === 2) props.onLeave();
        }}
      />
      <View
        class={moving('transition-opacity duration-200')}
        style={{
          flex: 1,
          opacity: props.shown ? 1 : 0,
          pointerEvents: props.shown ? 'box-none' : 'none',
        }}
      >
        <View
          desktop={{windowDrag: true}}
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            paddingLeft: space.sm,
            backgroundImage: `linear-gradient(to bottom, ${tint('video', 0.6)}, transparent)`,
          }}
        >
          <Text
            style={{
              flex: 1,
              color: tint('on-video'),
              fontSize: type.caption,
              numberOfLines: 1,
            }}
          >
            {props.title}
          </Text>
          <View style={round(4)}>
            <Button
              label={tr('Leave picture in picture')}
              icon="arrowsOutSimple"
              iconOnly
              variant="video"
              width={26}
              iconSize={18}
              onPress={props.onLeave}
            />
          </View>
        </View>
        <View
          style={{
            flex: 1,
            flexDirection: 'row',
            alignItems: 'center',
            justifyContent: 'center',
            gap: space.xs,
            pointerEvents: 'box-none',
          }}
        >
          <View style={round(20 * scale())}>
            <Button
              label={tr('Back {0} s', seek())}
              icon="clockCounterClockwise"
              iconOnly
              variant="video"
              width={34 * scale()}
              iconSize={26 * scale()}
              onPress={() => props.onSeek(Math.max(0, props.position - seek()))}
            />
          </View>
          <View style={round(26 * scale())}>
            <Button
              label={props.playing ? tr('Pause (Space)') : tr('Play (Space)')}
              icon={props.playing ? 'pauseCircle' : 'playCircle'}
              fill={!props.playing}
              iconOnly
              variant="video"
              width={46 * scale()}
              iconSize={38 * scale()}
              onPress={props.onToggle}
            />
          </View>
          <View style={round(20 * scale())}>
            <Button
              label={tr('Forward {0} s', seek())}
              icon="clockClockwise"
              iconOnly
              variant="video"
              width={34 * scale()}
              iconSize={26 * scale()}
              onPress={() => props.onSeek(props.position + seek())}
            />
          </View>
        </View>
        <View
          style={{
            backgroundColor: BACKING(),
            paddingLeft: 4,
            paddingRight: RESIZE_CORNER - 2,
            paddingBottom: 2,
          }}
        >
          <VideoSeekBar
            label={tr('Playback progress')}
            position={props.position}
            buffered={props.buffered}
            length={props.length}
            onSeek={props.onSeek}
          />
        </View>
      </View>
      <View
        accessible={false}
        desktop={{windowResize: 'bottomRight'}}
        style={{
          position: 'absolute',
          right: 0,
          bottom: 0,
          width: RESIZE_CORNER,
          height: RESIZE_CORNER,
          cursor: 'nwse-resize',
        }}
      />
    </View>
  );
}
