import {Text, token} from 'nsh';
import {fillOnly, icons, type IconName} from './icons';

/** The theme roles an icon is drawn in. */
export type IconTone =
  | 'foreground'
  | 'muted-foreground'
  | 'primary'
  | 'primary-foreground'
  | 'destructive'
  | 'titlebar-foreground'
  | 'button-foreground'
  | 'primary-button-foreground'
  | 'chip-foreground'
  | 'chip-selected-foreground'
  | 'selected-foreground'
  | 'menu-foreground'
  | 'on-video';

/** Over a video the controls are white, whatever the skin, as the Flutter
 * app's are (lib/ui/player_controls_widgets.dart). */
const ON_VIDEO = '#ffffff';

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

/** A Phosphor icon in a theme colour, the Flutter app's icon font. A glyph
 * of a font made for icons, on a box of its size: it does not move with the
 * text's baseline. Decorative: the control around it carries the label. */
export function Icon(props: IconProps) {
  const size = () => props.size ?? 20;
  const code = () =>
    props.name in fillOnly
      ? fillOnly[props.name as keyof typeof fillOnly]
      : icons[props.name as keyof typeof icons];
  const filled = () => props.fill || props.name in fillOnly;
  return (
    <Text
      accessible={false}
      style={{
        fontFamily: filled() ? 'Phosphor-Fill' : 'Phosphor',
        fontSize: size(),
        lineHeight: size(),
        width: size(),
        height: size(),
        textAlign: 'center',
        pointerEvents: 'none',
        color:
          props.color ??
          (props.tone === 'on-video'
            ? ON_VIDEO
            : token(props.tone ?? 'foreground')),
      }}
    >
      {String.fromCodePoint(code())}
    </Text>
  );
}
