import { colorScheme, Image, type JSX, signal, type ViewStyle, View } from "nsh";
import { type SkinPicture, Skins, type SurfaceEdges } from "lumtub-native";
import { skin, warmNow } from "../app/appearance";
import { glassAlpha, glassOn, glassState } from "../app/glass";

/** 低占用模式 (and Reduce Transparency): skins drawn plainly, without
 * patterns, the window's pictures or ornaments (`SurfaceDecoration.plain`,
 * `SkinBackdrop.plain`). Set by the app's looks. */
export const plainSkin = signal(false);

/** The desktop shows through the window: the skin's pictures and
 * ornaments would cover it (`SkinBackdrop` under glass). */
function glassShown(): boolean {
  return glassOn() && glassState().shown;
}

/** Fills drawn so far, by skin, part, appearance, warmth and size, the
 * latest used last: a page shows many boxes alike, each drawn once. */
const fills = new Map<string, string>();
const MAX_FILLS = 160;
const edgeCache = new Map<string, SurfaceEdges | null>();
/** The window's frame, which the desktop shows through with 窗口透明. */
const FRAME_PARTS = new Set(["window", "titleBar", "titleBarInactive", "menuBar", "topBar", "sideBar", "statusBar"]);
/** How long a box keeps its old fill, stretched, while it is resized. */
const RESIZE_SETTLE_MS = 150;

function fillOf(part: string, dark: boolean, width: number, height: number): string {
  const key = `${skin()}|${part}|${dark}|${warmNow()}|${plainSkin()}|${width}x${height}`;
  let url = fills.get(key);
  if (url === undefined) {
    const svg = Skins.surface(skin(), part, dark, width, height, plainSkin());
    url = svg ? `data:image/svg+xml;utf8,${encodeURIComponent(svg)}` : "";
    if (fills.size >= MAX_FILLS) fills.delete(fills.keys().next().value ?? "");
  } else {
    fills.delete(key);
  }
  fills.set(key, url);
  return url;
}

function edgesOf(part: string, dark: boolean): SurfaceEdges | null {
  if (!part) return null;
  const key = `${skin()}|${part}|${dark}|${warmNow()}`;
  if (!edgeCache.has(key)) edgeCache.set(key, Skins.edges(skin(), part, dark));
  return edgeCache.get(key) ?? null;
}

const pictureCache = new Map<string, SkinPicture[]>();

/** The pictures the skin lays under [part]'s fill (`Skins.pictures`). */
function picturesOf(part: string, dark: boolean): SkinPicture[] {
  // The window's pictures cost memory to decode: 低占用模式 leaves them
  // out, and the glass shows the desktop in their place.
  if (!part || (part.startsWith("window") && (plainSkin() || glassShown()))) return [];
  const key = `${skin()}|${part}|${dark}`;
  let found = pictureCache.get(key);
  if (!found) {
    found = Skins.pictures(skin(), part, dark);
    pictureCache.set(key, found);
  }
  return found;
}

/** The style of a surface's edges: its shadows, its border on the sides
 * it names and its own corner radius. */
function edgeStyle(e: SurfaceEdges | null): ViewStyle {
  if (!e) return {};
  const style: ViewStyle = {};
  if (e.shadow) style.boxShadow = e.shadow;
  if (e.radius != null) style.borderRadius = e.radius;
  if (e.border) {
    style.borderColor = e.border;
    const on = (side: string) => (e.sides.length === 0 || e.sides.includes(side) ? e.borderWidth : 0);
    style.borderTopWidth = on("top");
    style.borderBottomWidth = on("bottom");
    style.borderLeftWidth = on("left");
    style.borderRightWidth = on("right");
  }
  return style;
}

/** A skin surface for a box the caller lays out: [style] goes on the box
 * (its edges), [measure] on its `onLayout`, and [layer] first among its
 * children (its fill). [part] names the surface, `:hover` included. */
export function skinSurface(part: () => string) {
  const size = signal({ width: 0, height: 0 });
  let settle: ReturnType<typeof setTimeout> | undefined;
  const dark = () => colorScheme() === "dark";
  const fill = () => (part() && size().width > 0 ? fillOf(part(), dark(), size().width, size().height) : "");
  /** How much of the frame's colour stays over the desktop behind. */
  const see = () => (FRAME_PARTS.has(part().split(":")[0]) ? glassAlpha() : 1);
  const style = (): ViewStyle => ({ ...edgeStyle(edgesOf(part(), dark())), ...(see() < 1 ? { backgroundColor: "transparent" } : {}) });
  const measure = (width: number, height: number) => {
    const next = { width: Math.round(width), height: Math.round(height) };
    if (next.width === size().width && next.height === size().height) return;
    clearTimeout(settle);
    if (size().width === 0) size.set(next);
    else settle = setTimeout(() => size.set(next), RESIZE_SETTLE_MS);
  };
  const layer = (radius?: number) => (
    <>
    <Each of={picturesOf(part(), dark())}>
      {(p) => (
        <Image
          src={p().url}
          accessible={false}
          style={{
            position: "absolute",
            left: 0,
            top: 0,
            width: "100%",
            height: "100%",
            objectFit: p().fit === "fill" ? "fill" : p().fit === "contain" ? "contain" : "cover",
            objectPosition: `${p().focusX * 100}% ${p().focusY * 100}%`,
            opacity: p().opacity * see(),
            borderRadius: style().borderRadius ?? radius,
          }}
        />
      )}
    </Each>
    <If when={fill()}>
      {(src) => (
        <Image
          src={src()}
          accessible={false}
          style={{ position: "absolute", left: 0, top: 0, width: "100%", height: "100%", objectFit: "fill", opacity: see(), borderRadius: style().borderRadius ?? radius }}
        />
      )}
    </If>
    </>
  );
  return { style, measure, layer, has: () => edgesOf(part(), dark()) !== null };
}

/** A box drawn as the skin's [part] (`Skins.surface`: the window, a bar,
 * a button, a card), as the Flutter app's `SurfaceDecoration`: its fill
 * as one picture at the box's size, its border and shadows as styles; with
 * [hover], its hover look while the pointer is on it. */
export function Surface(props: {
  part: string;
  hover?: boolean;
  class?: string;
  style?: ViewStyle;
  /** Hears the box's width as it is laid out. */
  onWidth?: (width: number) => void;
  children?: JSX.Element;
}) {
  const hovered = signal(false);
  const look = skinSurface(() => (props.hover && hovered() ? `${props.part}:hover` : props.part));
  return (
    <View
      class={props.class}
      onLayout={(e) => {
        props.onWidth?.(e.bounds.size.width);
        look.measure(e.bounds.size.width, e.bounds.size.height);
      }}
      onMouseEnter={props.hover ? () => hovered.set(true) : undefined}
      onMouseLeave={props.hover ? () => hovered.set(false) : undefined}
      style={{ ...props.style, ...look.style() }}
    >
      {look.layer(typeof props.style?.borderRadius === "number" ? props.style.borderRadius : undefined)}
      {props.children}
    </View>
  );
}

/** The skin's ornaments over the window ([above]: over the content, never
 * catching the mouse; else under it), drawn once per window size
 * (`SkinDecorationPainter`); none in 低占用模式 or under glass. */
export function SkinDecorations(props: { above: boolean }) {
  const size = signal({ width: 0, height: 0 });
  let settle: ReturnType<typeof setTimeout> | undefined;
  const dark = () => colorScheme() === "dark";
  const src = () => {
    const { width, height } = size();
    if (width === 0 || plainSkin() || glassShown()) return "";
    const key = `${skin()}|decorations:${props.above}|${dark()}|${warmNow()}|${width}x${height}`;
    let url = fills.get(key);
    if (url === undefined) {
      const svg = Skins.decorations(skin(), dark(), width, height, props.above);
      url = svg ? `data:image/svg+xml;utf8,${encodeURIComponent(svg)}` : "";
      if (fills.size >= MAX_FILLS) fills.delete(fills.keys().next().value ?? "");
      fills.set(key, url);
    }
    return url;
  };
  return (
    <View
      accessible={false}
      onLayout={(e) => {
        const next = { width: Math.round(e.bounds.size.width), height: Math.round(e.bounds.size.height) };
        if (next.width === size().width && next.height === size().height) return;
        clearTimeout(settle);
        if (size().width === 0) size.set(next);
        else settle = setTimeout(() => size.set(next), RESIZE_SETTLE_MS);
      }}
      style={{ position: "absolute", left: 0, top: 0, right: 0, bottom: 0, pointerEvents: "none" }}
    >
      <If when={src()}>{(url) => <Image src={url()} accessible={false} style={{ width: "100%", height: "100%", objectFit: "fill" }} />}</If>
    </View>
  );
}
