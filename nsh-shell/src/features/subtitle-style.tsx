// The two dialogs of the first subtitle's style (lib/ui/subtitle_style.dart
// `pickSubtitleFont` and `pickSubtitleColor`).
import {signal, Text, View} from 'nsh';
import {SubtitleStyle} from 'lumtub-native';
import {tr} from '../app/l10n';
import {
  secondColor,
  secondFont,
  secondOpacity,
  secondScale,
  SUBTITLE_COLORS,
  subtitleLook,
} from '../app/preferences';
import {
  dismiss,
  Button,
  Modal,
  Prompt,
  space,
  Swatch,
  TextField,
  tint,
} from '../ui';
import {felt} from '../app/haptics';

/** The label of colour [rgb], `#RRGGBB`. */
export const colorLabel = (rgb: number) =>
  `#${rgb.toString(16).padStart(6, '0').toUpperCase()}`;

/** Asks for the name of a font that is not offered (`Other font`);
 * [onDone] gets the name made fit for mpv, nothing when cancelled. */
export function SubtitleFontPrompt(props: {
  initial: string;
  onDone: (font?: string) => void;
}) {
  return (
    <Prompt
      title={tr('Other font')}
      label={tr('Name of an installed font, such as Noto Sans SC')}
      confirm={tr('Save')}
      initial={props.initial}
      help={text =>
        text.trim() && !SubtitleStyle.cleanFont(text)
          ? tr('A font name cannot contain commas, semicolons or quotes')
          : tr('The default font is used when Windows does not have this one')
      }
      onDone={text =>
        props.onDone(
          text === undefined ? undefined : SubtitleStyle.cleanFont(text),
        )
      }
    />
  );
}

/** The colour [text] is, `#RRGGBB` with or without the `#`; none when it
 * is not one. */
const parse = (text: string) => {
  const hex = text.trim().replace(/^#/, '');
  return /^[0-9a-f]{6}$/i.test(hex) ? parseInt(hex, 16) : undefined;
};

/** A swatch to pick, or a typed #RRGGBB (`_ColorDialog`); [onDone] gets the
 * colour, nothing when cancelled. */
export function SubtitleColorDialog(props: {
  color: number;
  onDone: (color?: number) => void;
}) {
  const color = signal(props.color);
  const text = signal(colorLabel(props.color));
  const pick = (rgb: number) => (color.set(rgb), text.set(colorLabel(rgb)));
  return (
    <Modal
      open
      width={340}
      title={tr('Color')}
      onClose={() => props.onDone()}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(() => props.onDone())}
          />
          <Button
            label={tr('OK')}
            variant="primary"
            onPress={() => dismiss(() => props.onDone(color()))}
          />
        </>
      }
    >
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          gap: space.md,
          marginBottom: space.md,
        }}
      >
        <Each of={SUBTITLE_COLORS}>
          {rgb => (
            <Swatch
              rgb={rgb()}
              label={colorLabel(rgb())}
              selected={rgb() === color()}
              onPress={felt(() => pick(rgb()))}
            />
          )}
        </Each>
      </View>
      <View
        style={{flexDirection: 'row', alignItems: 'flex-end', gap: space.sm}}
      >
        <Swatch rgb={color()} label={colorLabel(color())} size={16} />
        <View style={{flex: 1}}>
          <TextField
            label={tr('Custom color')}
            value={text()}
            placeholder="#RRGGBB"
            onChange={value => {
              text.set(value);
              const rgb = parse(value);
              if (rgb !== undefined) color.set(rgb);
            }}
          />
        </View>
      </View>
    </Modal>
  );
}

/** The preview's letters at size 1.0 (the Flutter view's 32 points, shrunk
 * to the preview). */
const PREVIEW_SIZE = 32 * 0.45;

/** Both subtitles as they will look, over a dark frame
 * (`SubtitlePreview`). */
export function SubtitlePreview() {
  const line = (
    text: string,
    font: () => string,
    scale: () => number,
    color: () => number,
    opacity: () => number,
  ) => (
    <Text
      style={{
        opacity: opacity(),
        fontSize: PREVIEW_SIZE * scale(),
        fontFamily: font() || undefined,
        fontWeight: subtitleLook().bold ? '700' : '400',
        color: colorLabel(color()),
        textAlign: 'center',
        backgroundColor: subtitleLook().background
          ? tint('video', 0.62)
          : 'transparent',
        textShadow: subtitleLook().background
          ? 'none'
          : `0 1.5px 5px ${tint('shadow', 0.78)}`,
      }}
    >
      {text}
    </Text>
  );
  return (
    <View
      style={{
        height: 150,
        marginHorizontal: space.lg,
        marginVertical: space.sm,
        paddingHorizontal: space.md,
        paddingBottom: space.md,
        justifyContent: 'flex-end',
        alignItems: 'center',
        gap: 2,
        borderRadius: 8,
        backgroundImage: 'linear-gradient(#37474f, #101418)',
      }}
    >
      {line(
        tr('The second subtitle shows here'),
        secondFont,
        secondScale,
        secondColor,
        secondOpacity,
      )}
      {line(
        tr('The first subtitle shows here'),
        () => subtitleLook().font,
        () => subtitleLook().scale,
        () => subtitleLook().color,
        () => subtitleLook().opacity,
      )}
    </View>
  );
}
