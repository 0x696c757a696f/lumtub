import {
  cleanup,
  colorScheme,
  computed,
  Image,
  type ImageAsset,
  type JSX,
  signal,
  token,
  type ViewStyle,
  View,
} from 'nsh';
import {type SkinPicture, Skins, type SurfaceEdges} from 'lumtub-native';
import {skin, warmNow} from '../app/appearance';
import {PictureWarmth} from './PictureWarmth';
import {touchFirst} from '../app/form';
import {glassAlpha, glassOn, glassState} from '../app/glass';
import {drawing, forgetDrawing} from './drawing';

/** How a picture drawn at its box's own size is fitted. A phone draws a
 * stretched vector picture with its short side as long as the box's long
 * side, which for a page-high one is several times the pixels shown and
 * past what it will draw; at its own size it is drawn once per pixel. A
 * window being resized stretches the last picture until the next is made. */
const DRAWN_FIT = touchFirst ? 'none' : 'fill';

/** Low resource mode (and Reduce Transparency): skins drawn plainly, without
 * patterns, the window's pictures or ornaments (`SurfaceDecoration.plain`,
 * `SkinBackdrop.plain`). Set by the app's looks. */
export const plainSkin = signal(false);

/** iOS's Reduce Transparency: the window's patterns, pictures and ornaments
 * are left out, as the Flutter app's `SkinBackdrop`; bars and cards keep
 * theirs. */
export const solidBackdrop = signal(false);

/** Skin background (`skinBackground`): the skin's pictures, landscape and
 * ornaments behind the pages; off leaves the page colour. Set by the
 * app's looks. */
export const skinBackdrop = signal(true);

/** How solid a glass skin's panes are drawn, 0.3 to 1 (`glassOpacity`,
 * `SkinGlass.opacity`). Set by the app's looks. */
export const skinGlass = signal(1);
/** The clearest a glass skin's glass may be made. */
export const SKIN_GLASS_MIN = 0.3;

/** Counts the times the user's skins were read again: what was drawn of
 * them before is drawn anew. */
export const skinRevision = signal(0);

/** The panes a glass skin lets the backdrop through (`Skin._glaze`). */
const GLASS_PARTS = new Set([
  'titleBar',
  'titleBarInactive',
  'menuBar',
  'topBar',
  'sideBar',
  'statusBar',
  'tabBar',
  'card',
  'panel',
]);

/** How solid the panes are drawn: the chosen value, or solid with the
 * system's Reduce Transparency. */
function paneGlass(): number {
  return solidBackdrop() ? 1 : skinGlass();
}

/** How much of a glass skin's page colour stays over its backdrop: all
 * of it down to the clearest its glass stays readable at, less below
 * (`SkinGlass.thinning`). */
export function glassThinning(): number {
  const least = token('skin-glass-min');
  return token('skin-glass') === 1 && paneGlass() < least
    ? paneGlass() / least
    : 1;
}

/** Forgets what was drawn of the skins, as after the user's skins were
 * read again. */
export function forgetSkinDrawings(): void {
  for (const fill of fills.values()) retire(fill);
  fills.clear();
  edgeCache.clear();
  stateCache.clear();
  pictureCache.clear();
  skinRevision.set(skinRevision() + 1);
}

/** The desktop shows through the window: the skin's pictures and
 * ornaments would cover it (`SkinBackdrop` under glass). */
function glassShown(): boolean {
  return glassOn() && glassState().shown;
}

/** Fills drawn so far, by skin, part, appearance, warmth and size, the
 * latest used last: a page shows many boxes alike, each drawn once. */
const fills = new Map<string, ImageAsset | null>();
const MAX_FILLS = 160;
/** Pictures taken out of [fills], which a box may still show: the last ones
 * are kept, the older ones let go. */
const retired: (ImageAsset | null)[] = [];
const MAX_RETIRED = 40;

function retire(fill: ImageAsset | null): void {
  retired.push(fill);
  if (retired.length > MAX_RETIRED) forgetDrawing(retired.shift() ?? null);
}

function keepFill(key: string, svg: string): ImageAsset | null {
  const fill = drawing(svg);
  if (fills.size >= MAX_FILLS) {
    const [oldest, drawn] = fills.entries().next().value!;
    fills.delete(oldest);
    retire(drawn);
  }
  fills.set(key, fill);
  return fill;
}

const edgeCache = new Map<string, SurfaceEdges | null>();
const stateCache = new Map<string, boolean>();
/** The window's frame, which the desktop shows through with window transparency. */
const FRAME_PARTS = new Set([
  'window',
  'titleBar',
  'titleBarInactive',
  'menuBar',
  'topBar',
  'sideBar',
  'statusBar',
  'tabBar',
]);
/** How long a box keeps its old fill, stretched, while it is resized. */
const RESIZE_SETTLE_MS = 150;

function fillOf(
  part: string,
  dark: boolean,
  width: number,
  height: number,
): ImageAsset | null {
  if (part.startsWith('window') && !skinBackdrop()) return null;
  const plain = plainSkin() || (part.startsWith('window') && solidBackdrop());
  const key = `${skin()}|${skinRevision()}|${part}|${dark}|${warmNow()}|${plain}|${width}x${height}`;
  const kept = fills.get(key);
  if (kept === undefined)
    return keepFill(
      key,
      Skins.surface(skin(), part, dark, width, height, plain),
    );
  fills.delete(key);
  fills.set(key, kept);
  return kept;
}

function edgesOf(part: string, dark: boolean): SurfaceEdges | null {
  if (!part) return null;
  const key = `${skin()}|${skinRevision()}|${part}|${dark}|${warmNow()}`;
  if (!edgeCache.has(key)) edgeCache.set(key, Skins.edges(skin(), part, dark));
  return edgeCache.get(key) ?? null;
}

/** Whether the skin draws a look of its own for [part] in [state]. */
export function skinHasState(
  part: string,
  state: string,
  dark = colorScheme() === 'dark',
): boolean {
  const key = `${skin()}|${skinRevision()}|${part}|${state}|${dark}`;
  let has = stateCache.get(key);
  if (has === undefined) {
    has = Skins.hasState(skin(), part, state, dark);
    stateCache.set(key, has);
  }
  return has;
}

const pictureCache = new Map<string, SkinPicture[]>();

/** The pictures the skin lays under [part]'s fill (`Skins.pictures`). */
function picturesOf(part: string, dark: boolean): SkinPicture[] {
  // The window's pictures cost memory to decode: low resource mode leaves them
  // out, and the glass shows the desktop in their place.
  if (
    !part ||
    (part.startsWith('window') &&
      (plainSkin() || solidBackdrop() || glassShown() || !skinBackdrop()))
  )
    return [];
  const key = `${skin()}|${skinRevision()}|${part}|${dark}`;
  let found = pictureCache.get(key);
  if (!found) {
    found = Skins.pictures(skin(), part, dark);
    pictureCache.set(key, found);
  }
  return found;
}

/** The style of a surface's box: its shadows and its own corner radius. */
function edgeStyle(e: SurfaceEdges | null): ViewStyle {
  const style: ViewStyle = {};
  if (e?.shadow) style.boxShadow = e.shadow;
  if (e?.radius != null) style.borderRadius = e.radius;
  return style;
}

/** The line round a surface, on the sides it names. It is painted over the
 * fill and takes no room, as the Flutter app paints it: a border of the box
 * itself would leave the box's own colour showing between the two where a
 * scaled screen rounds them to different pixels. */
function lineStyle(e: SurfaceEdges): ViewStyle {
  const on = (side: string) =>
    e.sides.length === 0 || e.sides.includes(side) ? e.borderWidth : 0;
  return {
    borderColor: e.border ?? undefined,
    ...(e.borderEnd
      ? {borderBottomColor: e.borderEnd, borderRightColor: e.borderEnd}
      : undefined),
    borderTopWidth: on('top'),
    borderBottomWidth: on('bottom'),
    borderLeftWidth: on('left'),
    borderRightWidth: on('right'),
  };
}

/** A skin surface for a box the caller lays out: [style] goes on the box
 * (its shadows and corners), [measure] on its `onLayout`, and [layer] first
 * among its children (its fill and the line round it). [part] names the surface, `:hover` included. */
export function skinSurface(part: () => string, scene?: () => boolean) {
  const size = signal({width: 0, height: 0});
  let settle: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(settle));
  const dark = () => !!scene?.() || colorScheme() === 'dark';
  // Read for each part of the box: worked out once per change.
  const edges = computed(() => edgesOf(part(), dark()));
  const fill = computed(() =>
    part() && size().width > 0
      ? fillOf(part(), dark(), size().width, size().height)
      : null,
  );
  /** How much of the frame's colour stays over the desktop behind, or of
   * a glass skin's pane over its backdrop. */
  const see = () => {
    const name = part().split(':')[0];
    const desktop = FRAME_PARTS.has(name) ? glassAlpha() : 1;
    if (desktop < 1) return desktop;
    return GLASS_PARTS.has(name) && token('skin-glass') === 1 ? paneGlass() : 1;
  };
  const style = (): ViewStyle => ({
    ...edgeStyle(edges()),
    ...(see() < 1 ? {backgroundColor: 'transparent'} : {}),
    ...halo(),
  });
  // Words on the see-through frame keep a glow of the page colour round
  // them, so they read whatever lies behind (`GlassPlate`).
  const halo = (): ViewStyle => {
    const name = part().split(':')[0];
    return name !== 'window' && FRAME_PARTS.has(name) && glassShown()
      ? ({textShadow: `0px 0px 3px ${token('background')}`} as ViewStyle)
      : {};
  };
  const line = () => (edges()?.border ? edges() : null);
  const measure = (width: number, height: number) => {
    const next = {width: Math.round(width), height: Math.round(height)};
    if (next.width === size().width && next.height === size().height) return;
    clearTimeout(settle);
    if (size().width === 0) size.set(next);
    else settle = setTimeout(() => size.set(next), RESIZE_SETTLE_MS);
  };
  // The last fill drawn stays until the next one is, or a box whose look
  // changes (the pointer comes over it, its window loses the focus) would
  // show what lies behind it for a moment.
  let drawn: ImageAsset | undefined;
  const layer = (radius?: number) => (
    <>
      <Each of={picturesOf(part(), dark())}>
        {p => (
          <Image
            src={p().url}
            accessible={false}
            style={{
              position: 'absolute',
              left: 0,
              top: 0,
              width: '100%',
              height: '100%',
              objectFit:
                p().fit === 'fill'
                  ? 'fill'
                  : p().fit === 'contain'
                    ? 'contain'
                    : 'cover',
              objectPosition: `${p().focusX * 100}% ${p().focusY * 100}%`,
              opacity: p().opacity * see(),
              borderRadius: style().borderRadius ?? radius,
            }}
          />
        )}
      </Each>
      <If when={picturesOf(part(), dark()).length > 0}>
        <PictureWarmth />
      </If>
      <If when={fill()}>
        {src => (
          <Image
            src={src()}
            placeholder={src() === drawn ? undefined : drawn}
            onLoad={() => (drawn = src())}
            accessible={false}
            testID="skin-fill"
            style={{
              position: 'absolute',
              left: 0,
              top: 0,
              width: '100%',
              height: '100%',
              objectFit: DRAWN_FIT,
              opacity: see(),
              borderRadius: style().borderRadius ?? radius,
            }}
          />
        )}
      </If>
      <If when={line()}>
        {e => (
          <View
            accessible={false}
            style={{
              ...lineStyle(e()),
              position: 'absolute',
              left: 0,
              top: 0,
              right: 0,
              bottom: 0,
              borderRadius: style().borderRadius ?? radius,
              pointerEvents: 'none',
            }}
          />
        )}
      </If>
    </>
  );
  return {
    style,
    measure,
    layer,
    has: () => edges() !== null,
    /** Whether the fill is there to stand in for the box's own colour. */
    filled: () => fill() !== null,
  };
}

/** A box drawn as the skin's [part] (`Skins.surface`: the window, a bar,
 * a button, a card), as the Flutter app's `SurfaceDecoration`: its fill
 * as one picture at the box's size, its border and shadows as styles; with
 * [hover], its hover look while the pointer is on it. */
export function Surface(props: {
  part: string;
  hover?: boolean;
  class?: string;
  /** Its classes where the skin draws no such part. */
  plain?: string;
  style?: ViewStyle;
  /** The theme's radius its corners take, unless the surface sets its
   * own (`SkinBox`'s `radius`). */
  corner?: 'radius' | 'radius-lg';
  /** Hears the box's width as it is laid out. */
  onWidth?: (width: number) => void;
  /** Hears the pointer come over the box and leave it. */
  onHover?: (over: boolean) => void;
  children?: JSX.Element;
}) {
  const hovered = signal(false);
  const over = (now: boolean) => {
    if (props.hover) hovered.set(now);
    props.onHover?.(now);
  };
  const look = skinSurface(() =>
    props.hover && hovered() ? `${props.part}:hover` : props.part,
  );
  const corner = () =>
    props.corner ? parseFloat(String(token(props.corner))) : undefined;
  const boxStyle = computed(
    (): ViewStyle => ({
      borderRadius: corner(),
      ...props.style,
      ...look.style(),
    }),
  );
  return (
    <View
      class={`${props.class ?? ''} ${look.has() ? '' : (props.plain ?? '')}`}
      onLayout={e => {
        props.onWidth?.(e.bounds.size.width);
        look.measure(e.bounds.size.width, e.bounds.size.height);
      }}
      onMouseEnter={props.hover || props.onHover ? () => over(true) : undefined}
      onMouseLeave={
        props.hover || props.onHover ? () => over(false) : undefined
      }
      style={boxStyle()}
    >
      {look.layer(
        typeof boxStyle().borderRadius === 'number'
          ? (boxStyle().borderRadius as number)
          : undefined,
      )}
      {props.children}
    </View>
  );
}

/** The skin's ornaments over the window ([above]: over the content, never
 * catching the mouse; else under it), drawn once per window size
 * (`SkinDecorationPainter`); none in low resource mode or under glass. */
export function SkinDecorations(props: {above: boolean}) {
  const size = signal({width: 0, height: 0});
  let settle: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(settle));
  const dark = () => colorScheme() === 'dark';
  const src = () => {
    const {width, height} = size();
    if (
      width === 0 ||
      plainSkin() ||
      solidBackdrop() ||
      glassShown() ||
      !skinBackdrop()
    )
      return null;
    const key = `${skin()}|${skinRevision()}|decorations:${props.above}|${dark()}|${warmNow()}|${width}x${height}`;
    const kept = fills.get(key);
    if (kept !== undefined) return kept;
    return keepFill(
      key,
      Skins.decorations(skin(), dark(), width, height, props.above),
    );
  };
  return (
    <View
      accessible={false}
      onLayout={e => {
        const next = {
          width: Math.round(e.bounds.size.width),
          height: Math.round(e.bounds.size.height),
        };
        if (next.width === size().width && next.height === size().height)
          return;
        clearTimeout(settle);
        if (size().width === 0) size.set(next);
        else settle = setTimeout(() => size.set(next), RESIZE_SETTLE_MS);
      }}
      style={{
        position: 'absolute',
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
        pointerEvents: 'none',
      }}
    >
      <If when={src()}>
        {url => (
          <Image
            src={url()}
            accessible={false}
            style={{width: '100%', height: '100%', objectFit: DRAWN_FIT}}
          />
        )}
      </If>
    </View>
  );
}
