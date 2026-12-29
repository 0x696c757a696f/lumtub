// The skin's surfaces as the app draws them (`src/ui/Surface.tsx`): a fill
// drawn by the Rust side as one picture at the box's size, the pictures
// under it, and its border and shadows as styles.
import {Image, type JSX, signal, Text, View, type ViewStyle} from 'nsh';
import {type SkinPicture, Skins, type SurfaceEdges} from 'lumtub-designer';
import {fillOnly, type IconName, icons} from '../../src/ui/icons';
import {dark, revision, tok} from './state';

/** Fills drawn so far, the latest used last: a page shows many boxes alike,
 * each drawn once. */
const fills = new Map<string, string>();
const MAX_FILLS = 160;
const edges = new Map<string, SurfaceEdges | null>();
const pictures = new Map<string, SkinPicture[]>();
const MAX_PARTS = 96;
let drawnFor = -1;

/** Forgets what was drawn when the skin, its files or the device changed. */
function fresh(): void {
  if (drawnFor === revision()) return;
  drawnFor = revision();
  fills.clear();
  edges.clear();
  pictures.clear();
}

function url(svg: string): string {
  return svg ? `data:image/svg+xml;utf8,${encodeURIComponent(svg)}` : '';
}

function kept<T>(cache: Map<string, T>, most: number, key: string, make: () => T): T {
  fresh();
  let value = cache.get(key);
  if (value === undefined) {
    value = make();
    if (cache.size >= most) cache.delete(cache.keys().next().value ?? '');
  } else {
    cache.delete(key);
  }
  cache.set(key, value);
  return value;
}

function fillOf(part: string, width: number, height: number): string {
  return kept(fills, MAX_FILLS, `${part}|${dark()}|${width}x${height}`, () =>
    url(Skins.surface(part, dark(), width, height)),
  );
}

export function edgesOf(part: string): SurfaceEdges | null {
  return kept(edges, MAX_PARTS, `${part}|${dark()}`, () =>
    Skins.edges(part, dark()),
  );
}

function picturesOf(part: string): SkinPicture[] {
  return kept(pictures, MAX_PARTS, `${part}|${dark()}`, () =>
    Skins.pictures(part, dark()),
  );
}

/** Whether the skin draws `part` at all. */
export function draws(part: string): boolean {
  revision();
  return edgesOf(part) !== null;
}

const COVER: ViewStyle = {
  position: 'absolute',
  left: 0,
  top: 0,
  width: '100%',
  height: '100%',
};

/** A box drawn as the skin's `part`; under the pointer its hover look, held
 * down its pressed one, where `live` is set. Without such a part in the
 * skin it is filled with the `plain` token. */
export function SkinBox(props: {
  part: string;
  live?: boolean;
  /** The token that fills it where the skin draws no such part. */
  plain?: string;
  /** Its corner radius, unless the surface sets its own. */
  radius?: number;
  style?: ViewStyle;
  onPress?: () => void;
  /** The pointer came over it. */
  onEnter?: () => void;
  label?: string;
  children?: JSX.Element;
}) {
  const size = signal({width: 0, height: 0});
  const over = signal(false);
  const down = signal(false);
  const part = () =>
    props.live && down()
      ? `${props.part}:pressed`
      : props.live && over()
        ? `${props.part}:hover`
        : props.part;
  const edge = () => (revision(), edgesOf(part()));
  const radius = () => edge()?.radius ?? props.radius;
  const fill = () =>
    revision() >= 0 && size().width > 0
      ? fillOf(part(), size().width, size().height)
      : '';
  const line = () => {
    const e = edge();
    if (!e?.border) return null;
    const on = (side: string) =>
      e.sides.length === 0 || e.sides.includes(side) ? e.borderWidth : 0;
    return {
      borderColor: e.border,
      ...(e.borderEnd
        ? {borderBottomColor: e.borderEnd, borderRightColor: e.borderEnd}
        : undefined),
      borderTopWidth: on('top'),
      borderBottomWidth: on('bottom'),
      borderLeftWidth: on('left'),
      borderRightWidth: on('right'),
    } as ViewStyle;
  };
  return (
    <View
      role={props.onPress ? 'button' : undefined}
      accessibilityLabel={props.label}
      onPress={props.onPress}
      onLayout={e =>
        size.set({
          width: Math.round(e.bounds.size.width),
          height: Math.round(e.bounds.size.height),
        })
      }
      onMouseEnter={
        props.live || props.onEnter
          ? () => {
              if (props.live) over.set(true);
              props.onEnter?.();
            }
          : undefined
      }
      onMouseLeave={
        props.live
          ? () => {
              over.set(false);
              down.set(false);
            }
          : undefined
      }
      onPressDown={props.live ? () => down.set(true) : undefined}
      onPressUp={props.live ? () => down.set(false) : undefined}
      style={{
        backgroundColor:
          edge() === null && props.plain ? tok(props.plain) : undefined,
        borderRadius: radius(),
        boxShadow: edge()?.shadow || undefined,
        ...props.style,
      }}
    >
      <Each of={(revision(), picturesOf(part()))}>
        {p => (
          <Image
            src={p().url}
            accessible={false}
            style={{
              ...COVER,
              objectFit:
                p().fit === 'fill'
                  ? 'fill'
                  : p().fit === 'contain'
                    ? 'contain'
                    : 'cover',
              objectPosition: `${p().focusX * 100}% ${p().focusY * 100}%`,
              opacity: p().opacity,
              borderRadius: radius(),
            }}
          />
        )}
      </Each>
      <If when={fill()}>
        {src => (
          <Image
            src={src()}
            accessible={false}
            style={{...COVER, objectFit: 'fill', borderRadius: radius()}}
          />
        )}
      </If>
      <If when={line()}>
        {style => (
          <View
            accessible={false}
            style={{
              ...style(),
              position: 'absolute',
              left: 0,
              top: 0,
              right: 0,
              bottom: 0,
              borderRadius: radius(),
              pointerEvents: 'none',
            }}
          />
        )}
      </If>
      {props.children}
    </View>
  );
}

/** The skin's ornaments over a window of `width` × `height` points: those
 * over the content (`above`) or under it. */
export function Ornaments(props: {width: number; height: number; above: boolean}) {
  const src = () =>
    kept(
      fills,
      MAX_FILLS,
      `ornaments:${props.above}|${dark()}|${props.width}x${props.height}`,
      () =>
        url(Skins.decorations(dark(), props.width, props.height, props.above)),
    );
  return (
    <If when={(revision(), src())}>
      {address => (
        <Image
          src={address()}
          accessible={false}
          style={{...COVER, objectFit: 'fill', pointerEvents: 'none'}}
        />
      )}
    </If>
  );
}

/** A Phosphor icon, the app's icon font (`src/ui/icons.ts`), in `color`. */
export function Icon(props: {
  name: IconName;
  size?: number;
  fill?: boolean;
  color: string;
}) {
  const size = () => props.size ?? 20;
  const filled = () =>
    props.fill || props.name in fillOnly || tok('icon-filled') === '1';
  const code = () =>
    props.name in fillOnly
      ? fillOnly[props.name as keyof typeof fillOnly]
      : icons[props.name as keyof typeof icons];
  return (
    <Text
      accessible={false}
      allowFontScaling={false}
      style={{
        fontFamily: filled() ? 'Phosphor-Fill' : 'Phosphor',
        fontSize: size(),
        lineHeight: size(),
        width: size(),
        height: size(),
        textAlign: 'center',
        pointerEvents: 'none',
        color: props.color,
      }}
    >
      {String.fromCodePoint(code())}
    </Text>
  );
}
