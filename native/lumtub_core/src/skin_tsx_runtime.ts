export type Device = "desktop" | "tablet" | "mobile" | "tv";
export type Mode = "light" | "dark";
export type SurfaceState = "hover" | "pressed" | "focused";

/** A colour, gradient, picture or pattern, as skins/README.md describes. */
export type Paint =
  | string
  | { linear: { angle?: number; colors: string[]; stops?: number[] } }
  | { radial: { center?: [number, number]; radius?: number; colors: string[]; stops?: number[] } }
  | { image: string; fit?: "cover" | "contain" | "fill" | "tile"; opacity?: number; focus?: [number, number] }
  | { pattern: { type: string; color: string; spacing?: number; size?: number; angle?: number } };

export interface Shadow {
  color?: string;
  x?: number;
  y?: number;
  blur?: number;
  spread?: number;
}

export interface Bevel {
  light?: string;
  dark?: string;
  width?: number;
  innerLight?: string;
  innerDark?: string;
  sunken?: boolean;
}

/** How a box is drawn: bars, cards, buttons. A bare paint is a fill. */
export type Surface =
  | Paint
  | {
      fill?: Paint | Paint[];
      border?: string | { color?: string; width?: number; sides?: ("top" | "right" | "bottom" | "left")[] };
      bevel?: Bevel;
      radius?: number;
      shadow?: Shadow[];
      gloss?: number;
      glow?: string;
      hover?: Surface;
      pressed?: Surface;
      focused?: Surface;
    };

/** One side of the skin as Lumtub draws it on one kind of device. */
export interface SkinSide {
  brightness: Mode;
  colors?: { page?: string; text?: string; muted?: string; accent?: string; [key: string]: unknown };
  text?: { font?: string; displayFont?: string; monoFont?: string };
  shape?: { cardRadius?: number; controlRadius?: number; thumbnailRadius?: number };
  window?: { [key: string]: unknown };
  controls?: { [key: string]: unknown };
  cards?: { [key: string]: unknown };
  [key: string]: unknown;
}

function isSurfaceObject(s: Surface): s is Exclude<Surface, Paint> {
  return (
    typeof s === "object" &&
    !("linear" in s) &&
    !("radial" in s) &&
    !("image" in s) &&
    !("pattern" in s)
  );
}

function merge(base: Surface, over: Surface | undefined): Surface {
  if (over === undefined) return base;
  if (!isSurfaceObject(base) || !isSurfaceObject(over)) return over;
  return { ...base, ...over };
}

/** CSS layers for one paint: Lumtub's angles are CSS's (0 up, 90 right). */
function paintLayer(paint: Paint, assets: string): string | null {
  if (typeof paint === "string") return `linear-gradient(${paint}, ${paint})`;
  const list = (colors: string[], stops?: number[]) =>
    colors.map((c, i) => (stops?.[i] === undefined ? c : `${c} ${stops[i] * 100}%`)).join(", ");
  if ("linear" in paint) {
    const l = paint.linear;
    return `linear-gradient(${l.angle ?? 180}deg, ${list(l.colors, l.stops)})`;
  }
  if ("radial" in paint) {
    // Lumtub measures the radius on the longer side; CSS here on each side.
    const r = paint.radial;
    const [x, y] = r.center ?? [0.5, 0.5];
    const size = (r.radius ?? 0.5) * 200;
    return `radial-gradient(${size}% ${size}% at ${x * 100}% ${y * 100}%, ${list(r.colors, r.stops)})`;
  }
  if ("image" in paint) return `url("${assets}${paint.image}")`;
  if ("pattern" in paint) {
    const p = paint.pattern;
    const gap = p.spacing ?? 4;
    const size = p.size ?? 1;
    const angle = p.angle ?? 0;
    switch (p.type) {
      case "lines":
      case "scanlines":
        return `repeating-linear-gradient(${angle + (p.type === "scanlines" ? 0 : 90)}deg, ${p.color} 0 ${size}px, transparent ${size}px ${gap}px)`;
      case "grid":
        return `repeating-linear-gradient(0deg, ${p.color} 0 ${size}px, transparent ${size}px ${gap}px), repeating-linear-gradient(90deg, ${p.color} 0 ${size}px, transparent ${size}px ${gap}px)`;
      case "dots":
        return `radial-gradient(circle, ${p.color} ${size / 2}px, transparent ${size / 2 + 0.5}px) 0 0 / ${gap}px ${gap}px`;
      case "checker":
        return `repeating-conic-gradient(${p.color} 0 25%, transparent 0 50%) 0 0 / ${gap * 2}px ${gap * 2}px`;
      default:
        // stitch, grain and noise are drawn by Lumtub alone.
        return null;
    }
  }
  return null;
}

/** The CSS background for a paint or a list of paints (first painted first). */
export function paintStyle(paint: Paint | Paint[] | undefined, assets = ""): CSSProperties {
  if (paint === undefined) return {};
  const paints = Array.isArray(paint) ? paint : [paint];
  // CSS lists the top layer first.
  const layers = paints
    .map((p) => paintLayer(p, assets))
    .filter((l): l is string => l !== null)
    .reverse();
  if (layers.length === 0) return {};
  const style: CSSProperties = { background: layers.join(", ") };
  const image = paints.find((p): p is Extract<Paint, { image: string }> => typeof p === "object" && "image" in p);
  if (image) {
    const fit = image.fit ?? "cover";
    const [x, y] = image.focus ?? [0.5, 0.5];
    style.backgroundSize = fit === "fill" ? "100% 100%" : fit === "tile" ? "auto" : fit;
    style.backgroundRepeat = fit === "tile" ? "repeat" : "no-repeat";
    style.backgroundPosition = `${x * 100}% ${y * 100}%`;
  }
  return style;
}

/** A surface as CSS, in [state] when given: fill, border, bevel, radius, shadow, gloss and glow. */
export function surfaceStyle(surface: Surface | undefined, state?: SurfaceState, assets = ""): CSSProperties {
  if (surface === undefined) return {};
  const look = state && isSurfaceObject(surface) ? merge(surface, surface[state]) : surface;
  if (!isSurfaceObject(look)) return paintStyle(look, assets);
  const style: CSSProperties = { ...paintStyle(look.fill, assets) };
  if (look.gloss) {
    const shine = `linear-gradient(180deg, rgba(255,255,255,${(look.gloss * 0.7).toFixed(2)}), rgba(255,255,255,0) 50%)`;
    style.background = style.background ? `${shine}, ${style.background}` : shine;
  }
  if (typeof look.border === "string") {
    style.border = `1px solid ${look.border}`;
  } else if (look.border) {
    const line = `${look.border.width ?? 1}px solid ${look.border.color ?? "currentColor"}`;
    if (look.border.sides) {
      for (const side of look.border.sides) {
        style[`border${side[0].toUpperCase()}${side.slice(1)}` as "borderTop"] = line;
      }
    } else {
      style.border = line;
    }
  }
  if (look.radius !== undefined) style.borderRadius = look.radius;
  const shadows: string[] = [];
  if (look.bevel) {
    const b = look.bevel;
    const w = b.width ?? 1;
    const sunk = (b.sunken ?? false) !== (state === "pressed");
    const [lit, shade] = sunk ? [b.dark, b.light] : [b.light, b.dark];
    if (lit) shadows.push(`inset ${w}px ${w}px 0 ${lit}`);
    if (shade) shadows.push(`inset -${w}px -${w}px 0 ${shade}`);
    const [innerLit, innerShade] = sunk ? [b.innerDark, b.innerLight] : [b.innerLight, b.innerDark];
    if (innerLit) shadows.push(`inset ${w * 2}px ${w * 2}px 0 ${innerLit}`);
    if (innerShade) shadows.push(`inset -${w * 2}px -${w * 2}px 0 ${innerShade}`);
  }
  for (const s of look.shadow ?? []) {
    shadows.push(`${s.x ?? 0}px ${s.y ?? 0}px ${s.blur ?? 0}px ${s.spread ?? 0}px ${s.color ?? "#0003"}`);
  }
  if (look.glow) shadows.push(`0 0 12px ${look.glow}`);
  if (shadows.length > 0) style.boxShadow = shadows.join(", ");
  return style;
}

/** The skin's colours as CSS custom properties: --lt-page, --lt-text, --lt-accent… */
export function colorVariables(side: SkinSide): CSSProperties {
  const vars: Record<string, string> = {};
  for (const [key, value] of Object.entries(side.colors ?? {})) {
    if (typeof value === "string" || typeof value === "number") {
      vars[`--lt-${key.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`] = String(value);
    }
  }
  return vars as CSSProperties;
}
