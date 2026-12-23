// The subtitles drawn by the app instead of mpv's libass, while Settings'
// "Subtitles rendered by mpv (libass)" is off (lib/ui/pages/watch_page.dart
// `subtitleViewFor`): plain text with the look of Settings, which takes
// fewer resources than libass but draws no styled (ASS) subtitles.
import {SubtitleStyle} from 'lumtub-native';
import {Text, View} from 'nsh';
import {
  secondColor,
  secondFont,
  secondOpacity,
  secondScale,
  subtitleLook,
} from '../app/preferences';
import {tint} from '../ui';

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
  // Sizes and room below as the Flutter subtitle view's (Rust).
  const drawn = () => {
    look();
    return SubtitleStyle.drawn(props.height);
  };
  const size = () => drawn()[0] ?? 0;
  const bottom = () => {
    const place = drawn()[1] ?? 0;
    return props.bars ? Math.max(place, BARS) : place;
  };
  const outline = () => {
    const [o, edge] = [drawn()[2] ?? 0, tint('shadow', 0.9)];
    const ring = o
      ? [`${o}px 0`, `-${o}px 0`, `0 ${o}px`, `0 -${o}px`].map(
          at => `${at} 0 ${edge}, `,
        )
      : [];
    return `${ring.join('')}0 1.5px 5px ${tint('shadow', 0.78)}, 0 0 10px ${tint('shadow', 0.35)}`;
  };
  const color = (rgb: number) => `#${rgb.toString(16).padStart(6, '0')}`;
  const line = (
    text: string,
    scale: number,
    rgb: () => number,
    opacity: () => number,
    height: number,
    font: () => string,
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
          lineHeight: size() * scale * height,
          fontWeight: look().bold ? '700' : '400',
          fontFamily: font() || undefined,
          color: color(rgb()),
          textAlign: 'center',
          textShadow: look().background ? 'none' : outline(),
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
        gap: 8,
        paddingHorizontal: 16,
        pointerEvents: 'none',
      }}
    >
      <If when={props.second}>
        {line(
          props.second,
          secondScale(),
          secondColor,
          secondOpacity,
          1.28,
          secondFont,
        )}
      </If>
      <If when={props.text}>
        {line(
          props.text,
          1,
          () => look().color,
          () => look().opacity,
          1.32,
          () => look().font,
        )}
      </If>
    </View>
  );
}
