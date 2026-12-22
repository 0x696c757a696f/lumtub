// The subtitles drawn by the app instead of mpv's libass, while Settings'
// "Subtitles rendered by mpv (libass)" is off (lib/ui/pages/watch_page.dart
// `subtitleViewFor`): plain text with the look of Settings, which takes
// fewer resources than libass but draws no styled (ASS) subtitles.
import {Text, View} from 'nsh';
import {
  secondColor,
  secondOpacity,
  secondScale,
  subtitleLook,
} from '../app/preferences';
import {tint} from '../ui';

/** mpv's margin under a line, in canvas units of 720 (`sub-margin-y`). */
const MARGIN = 34;
/** The player's bars: a line sits above them while they show. */
const BARS = 92;
/** The most characters of a line drawn. */
const MAX_TEXT = 600;

/** The subtitle line [text] and the second one [second], the picture's
 * [height] tall. Either may be empty, or left to another view. */
export function UiSubtitle(props: {
  text: string;
  second: string;
  height: number;
  bars: boolean;
}) {
  const look = () => subtitleLook();
  const size = () => Math.max(14, props.height * 0.05 * look().scale);
  const bottom = () => {
    const place =
      (props.height * (100 - look().position)) / 100 +
      (props.height * MARGIN) / 720;
    return props.bars ? Math.max(place, BARS) : place;
  };
  const color = (rgb: number) => `#${rgb.toString(16).padStart(6, '0')}`;
  const line = (
    text: string,
    scale: number,
    rgb: () => number,
    opacity: () => number,
  ) => (
    <View
      style={{
        opacity: opacity(),
        paddingHorizontal: look().background ? Math.max(8, size() * 0.36) : 0,
        paddingVertical: look().background ? Math.max(2, size() * 0.14) : 0,
        borderRadius: Math.max(8, size() * 0.24),
        backgroundColor: look().background
          ? tint('video', 0.62)
          : 'transparent',
      }}
    >
      <Text
        style={{
          fontSize: size() * scale,
          fontWeight: look().bold ? '700' : '400',
          fontFamily: look().font || undefined,
          color: color(rgb()),
          textAlign: 'center',
          textShadow: look().background
            ? 'none'
            : `0 0 ${look().border}px ${tint('shadow', 0.9)}, 0 1px ${look().border + 2}px ${tint('shadow', 0.78)}`,
        }}
      >
        {text.slice(0, MAX_TEXT)}
      </Text>
    </View>
  );
  return (
    <View
      accessible={false}
      style={{
        position: 'absolute',
        left: 0,
        right: 0,
        bottom: bottom(),
        alignItems: 'center',
        gap: 4,
        paddingHorizontal: 12,
        pointerEvents: 'none',
      }}
    >
      <If when={props.second}>
        {line(props.second, secondScale(), secondColor, secondOpacity)}
      </If>
      <If when={props.text}>
        {line(
          props.text,
          1,
          () => look().color,
          () => look().opacity,
        )}
      </If>
    </View>
  );
}
