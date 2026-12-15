import { colorScheme, Image, type JSX, signal, type ViewStyle, View } from "nsh";
import { Skins, type SurfaceEdges } from "lumtub-native";
import { skin, warmNow } from "../app/appearance";

/** Fills drawn so far, by skin, part, appearance, warmth and size, the
 * latest used last: a page shows many boxes alike, each drawn once. */
const fills = new Map<string, string>();
const MAX_FILLS = 160;
const edgeCache = new Map<string, SurfaceEdges | null>();
/** How long a box keeps its old fill, stretched, while it is resized. */
const RESIZE_SETTLE_MS = 150;

function fillOf(part: string, dark: boolean, width: number, height: number): string {
  const key = `${skin()}|${part}|${dark}|${warmNow()}|${width}x${height}`;
  let url = fills.get(key);
  if (url === undefined) {
    const svg = Skins.surface(skin(), part, dark, width, height, false);
    url = svg ? `data:image/svg+xml;utf8,${encodeURIComponent(svg)}` : "";
    if (fills.size >= MAX_FILLS) fills.delete(fills.keys().next().value ?? "");
  } else {
    fills.delete(key);
  }
  fills.set(key, url);
  return url;
}

function edgesOf(part: string, dark: boolean): SurfaceEdges | null {
  const key = `${skin()}|${part}|${dark}|${warmNow()}`;
  if (!edgeCache.has(key)) edgeCache.set(key, Skins.edges(skin(), part, dark));
  return edgeCache.get(key) ?? null;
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
  const size = signal({ width: 0, height: 0 });
  const hovered = signal(false);
  let settle: ReturnType<typeof setTimeout> | undefined;
  const dark = () => colorScheme() === "dark";
  const part = () => (props.hover && hovered() ? `${props.part}:hover` : props.part);
  const fill = () => (size().width > 0 ? fillOf(part(), dark(), size().width, size().height) : "");
  const edges = () => edgeStyle(edgesOf(part(), dark()));
  const measured = (width: number, height: number) => {
    const next = { width: Math.round(width), height: Math.round(height) };
    if (next.width === size().width && next.height === size().height) return;
    clearTimeout(settle);
    if (size().width === 0) size.set(next);
    else settle = setTimeout(() => size.set(next), RESIZE_SETTLE_MS);
  };
  return (
    <View
      class={props.class}
      onLayout={(e) => {
        props.onWidth?.(e.bounds.size.width);
        measured(e.bounds.size.width, e.bounds.size.height);
      }}
      onMouseEnter={props.hover ? () => hovered.set(true) : undefined}
      onMouseLeave={props.hover ? () => hovered.set(false) : undefined}
      style={{ ...props.style, ...edges() }}
    >
      <If when={fill()}>
        {(src) => (
          <Image
            src={src()}
            accessible={false}
            style={{ position: "absolute", left: 0, top: 0, width: "100%", height: "100%", objectFit: "fill", borderRadius: edges().borderRadius ?? props.style?.borderRadius }}
          />
        )}
      </If>
      {props.children}
    </View>
  );
}
