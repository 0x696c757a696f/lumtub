import {Text, token} from 'nsh';
import {fillOnly, icons, type IconName} from './icons';
import {shadowRoom} from './shadow-room';
import {plainSkin} from './Surface';

/** The theme roles an icon is drawn in. */
export type IconTone =
  | 'foreground'
  | 'muted-foreground'
  | 'primary'
  | 'inverse-primary'
  | 'primary-foreground'
  | 'primary-wash-foreground'
  | 'destructive'
  | 'danger-wash-foreground'
  | 'titlebar-foreground'
  | 'topbar-foreground'
  | 'topbar-search'
  | 'button-foreground'
  | 'primary-button-foreground'
  | 'chip-foreground'
  | 'chip-selected-foreground'
  | 'rail-foreground'
  | 'nav-selected-foreground'
  | 'tab-foreground'
  | 'tab-selected-foreground'
  | 'background'
  | 'selected-foreground'
  | 'menu-foreground'
  | 'on-video'
  | 'learn-foreground'
  | 'scene-button-foreground'
  | 'scene-primary-button-foreground'
  | 'video'
  | 'tv-focus-foreground';

export interface IconProps {
  name: IconName;
  /** Its size in points (20 by default). */
  size?: number;
  /** The role it is drawn in (`foreground` by default). */
  tone?: IconTone;
  /** Drawn filled: a selected state or a player control. */
  fill?: boolean;
  /** A colour that means something by itself (a word's state), over the tone. */
  color?: string;
}

/** Marks of a few strokes, which the filled font cuts out of a solid box: a
 * list of them would be a column of black squares. */
const MARKS: ReadonlySet<IconName> = new Set<IconName>([
  'check',
  'dotsSixVertical',
  'dotsThreeVertical',
  'equals',
  'minus',
  'plus',
  'x',
]);

/** A Phosphor icon in a theme colour, the Flutter app's icon font. A glyph
 * of a font made for icons, on a box of its size: it does not move with the
 * text's baseline, nor grow with the text size. Decorative: the control around it carries the label. */
export function Icon(props: IconProps) {
  const size = () => props.size ?? 20;
  const code = () =>
    props.name in fillOnly
      ? fillOnly[props.name as keyof typeof fillOnly]
      : icons[props.name as keyof typeof icons];
  /** The skin's icon style and finish (`SkinIcons`): every icon filled but
   * the marks, with its shadows, left out in Low resource mode. */
  const filled = () =>
    props.fill ||
    props.name in fillOnly ||
    (!MARKS.has(props.name) && Number(token('icon-filled')) === 1);
  // Without a shadow of its own the glyph takes the one round it (the glow
  // of a see-through frame).
  const shadow = () =>
    plainSkin()
      ? 'none'
      : /^#\w{6}00$/.test(token('icon-shadow'))
        ? undefined
        : [
            {
              x: Number(token('icon-shadow-x')),
              y: Number(token('icon-shadow-y')),
              blur: Number(token('icon-shadow-blur')),
              color: token('icon-shadow'),
            },
          ];
  const room = () =>
    Array.isArray(shadow())
      ? Math.ceil(
          Number(token('icon-shadow-blur')) + Number(token('icon-shadow-y')),
        )
      : 0;
  return (
    <Text
      accessible={false}
      allowFontScaling={false}
      style={{
        fontFamily: filled() ? 'Phosphor-Fill' : 'Phosphor',
        fontSize: size(),
        lineHeight: size(),
        width: size() + 2 * room(),
        height: size() + 2 * room(),
        ...shadowRoom(room()),
        textAlign: 'center',
        pointerEvents: 'none',
        color: props.color ?? token(props.tone ?? 'foreground'),
        textShadow: shadow(),
      }}
    >
      {String.fromCodePoint(code())}
    </Text>
  );
}
