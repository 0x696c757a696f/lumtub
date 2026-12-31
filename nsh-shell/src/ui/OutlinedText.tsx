// Text with a solid outline, as libmpv and the Flutter app draw subtitles.
// NSH draws one shadow a text, so the outline is made of dark copies of the
// text under it, each with a sharp shadow: eight directions from four.
import {Text, type TextStyle, View} from 'nsh';
import {tint} from './colors';
import {shadowRoom} from './shadow-room';

export interface OutlinedTextProps {
  /** How wide the outline is, in points; 0 draws none. */
  outline: number;
  /** Lets the letters go without the soft shadow (they have a plate). */
  flat?: boolean;
  style: TextStyle;
  children: string;
}

/** Where the copies stand and where each one's shadow falls from it, for an
 * outline 1 wide: the corners, and from there the sides. */
const D = Math.SQRT1_2;
const COPIES = [
  {x: D, y: D, dx: 1 - D, dy: -D},
  {x: -D, y: D, dx: D, dy: 1 - D},
  {x: -D, y: -D, dx: D - 1, dy: D},
  {x: D, y: -D, dx: -D, dy: D - 1},
];

export function OutlinedText(props: OutlinedTextProps) {
  const dark = () => tint('shadow', 0.9);
  const room = () => (props.flat ? 0 : 7);
  return (
    <View>
      <If when={props.outline > 0}>
        <Each of={COPIES}>
          {copy => (
            <Text
              accessible={false}
              style={{
                ...props.style,
                ...shadowRoom(Math.ceil(props.outline)),
                pointerEvents: 'none',
                position: 'absolute',
                left: copy().x * props.outline,
                right: -copy().x * props.outline,
                top: copy().y * props.outline,
                color: dark(),
                textDecorationLine: 'none',
                textShadow: `${copy().dx * props.outline}px ${copy().dy * props.outline}px 0 ${dark()}`,
              }}
            >
              {props.children}
            </Text>
          )}
        </Each>
      </If>
      <Text
        style={{
          ...props.style,
          ...shadowRoom(room()),
          marginBottom: Number(props.style.marginBottom ?? 0) - room(),
          // The room lies over the words beside it: the box takes the press.
          pointerEvents: 'none',
          textShadow: props.flat
            ? 'none'
            : `0 1.5px 5px ${tint('shadow', 0.78)}`,
        }}
      >
        {props.children}
      </Text>
    </View>
  );
}
