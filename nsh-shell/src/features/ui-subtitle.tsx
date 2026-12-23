// The subtitles drawn by the app instead of mpv's libass: while Settings'
// "Subtitles rendered by mpv (libass)" is off, and while learning
// (learning-line.tsx) (lib/ui/pages/watch_page.dart `subtitleViewFor`):
// plain text with the look of Settings, which takes fewer resources than
// libass but draws no styled (ASS) subtitles.
import {SubtitleStyle} from 'lumtub-native';
import {View} from 'nsh';
import {
  secondColor,
  secondFont,
  secondOpacity,
  secondScale,
  subtitleLook,
} from '../app/preferences';
import {OutlinedText, tint} from '../ui';

/** The player's bars: a line sits above them while they show. */
const BARS = 92;
/** The most characters of a line drawn. */
const MAX_TEXT = 600;
/** The widest a line gets, of the picture (`lineWidthFactor`). */
export const LINE_WIDTH = '88%';

/** The sizes of the lines the app draws in a picture [height] tall or a
 * [small] window's, in points, as the Flutter subtitle view's (Rust): the
 * first one's letters, the room below while the [bars] show or not, the
 * outline and the room between the lines. */
export function subtitleSizes(height: number, small: boolean, bars: boolean) {
  const look = subtitleLook();
  const [size = 0, below = 0, outline = 0, gap = 0] = SubtitleStyle.drawn(
    height,
    small,
  );
  return {
    size,
    bottom: bars ? Math.max(below, BARS) : below,
    outline: look.background ? 0 : outline,
    gap,
  };
}

/** A subtitle colour as a style takes it. */
export const subtitleColor = (rgb: number) =>
  `#${rgb.toString(16).padStart(6, '0')}`;

/** One subtitle's line [text], in [language], as Settings has the first or
 * the [second] one, the first one's letters [size] points tall. */
export function SubtitleText(props: {
  text: string;
  second?: boolean;
  language: string;
  size: number;
  outline: number;
}) {
  const look = () => subtitleLook();
  const letters = () => props.size * (props.second ? secondScale() : 1);
  return (
    <View
      style={{
        maxWidth: LINE_WIDTH,
        opacity: props.second ? secondOpacity() : look().opacity,
        paddingHorizontal: look().background
          ? Math.max(8, props.size * 0.36)
          : 0,
        paddingVertical: look().background ? Math.max(2, props.size * 0.14) : 0,
        borderRadius: Math.max(8, props.size * 0.24),
        backgroundColor: look().background
          ? tint('video', 0.62)
          : 'transparent',
      }}
    >
      <OutlinedText
        outline={props.outline}
        flat={look().background}
        style={{
          fontSize: letters(),
          lineHeight: letters() * (props.second ? 1.28 : 1.32),
          fontWeight: look().bold ? '700' : '400',
          fontFamily:
            SubtitleStyle.face(
              props.second ? secondFont() : look().font,
              props.language,
            ) || undefined,
          color: subtitleColor(props.second ? secondColor() : look().color),
          textAlign: 'center',
        }}
      >
        {props.text.slice(0, MAX_TEXT)}
      </OutlinedText>
    </View>
  );
}

/** The subtitle line [text] and the second one [second], the picture's
 * [height] tall. */
export function UiSubtitle(props: {
  text: string;
  second: string;
  language: string;
  secondLanguage: string;
  height: number;
  small: boolean;
  bars: boolean;
}) {
  const sizes = () => subtitleSizes(props.height, props.small, props.bars);
  return (
    <View
      accessible={false}
      style={{
        position: 'absolute',
        left: 0,
        right: 0,
        bottom: sizes().bottom,
        alignItems: 'center',
        gap: sizes().gap,
        pointerEvents: 'none',
      }}
    >
      <If when={props.second}>
        <SubtitleText
          second
          text={props.second}
          language={props.secondLanguage}
          size={sizes().size}
          outline={sizes().outline}
        />
      </If>
      <If when={props.text}>
        <SubtitleText
          text={props.text}
          language={props.language}
          size={sizes().size}
          outline={sizes().outline}
        />
      </If>
    </View>
  );
}
