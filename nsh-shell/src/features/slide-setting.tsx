import {signal, Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {
  Button,
  dismiss,
  Modal,
  type PickerItem,
  type,
  ValueSlider,
} from '../ui';

/** A setting that is a number on a scale (`pickWithSlider`). */
export interface Slide {
  /** What a screen reader calls it, where the row's title alone does not
   * tell which one it is. */
  label?: string;
  value: number;
  min: number;
  max: number;
  step: number;
  /** Decimals kept and shown. */
  digits?: number;
  /** The unit after the number, with the space it takes. */
  suffix?: string;
  onChange: (value: number) => void;
  /** Shows a value while the thumb moves, without keeping it. */
  onPreview?: (value: number) => void;
}

/** The widest spread of a scale's list on a TV, in values. */
const LISTED = 26;
const WIDTH = 320;
/** The value over the thumb, and how far the slider's track keeps from the
 * ends of its box. */
const BUBBLE = {width: 72, height: 28};
const TRACK_INSET = 7;

const worded = (slide: Slide, value: number) =>
  `${value.toFixed(slide.digits ?? 0)}${slide.suffix ?? ''}`;

/** The values of [slide] a TV lists instead, round ones where it has too
 * many, and always the ends and the one set: a remote picks from a list
 * more easily than it moves a thumb. */
export function slideItems(slide: Slide): PickerItem[] {
  const every = [1, 2, 5, 10, 20, 50, 100].find(
    n => (slide.max - slide.min) / (slide.step * n) < LISTED,
  );
  const gap = slide.step * (every ?? 100);
  const values = new Set(
    [slide.min, slide.max, slide.value].map(v => +v.toFixed(2)),
  );
  for (let i = Math.ceil(slide.min / gap); i * gap < slide.max; i++)
    values.add(+(i * gap).toFixed(2));
  return [...values]
    .sort((a, b) => a - b)
    .map(v => ({value: String(v), title: worded(slide, v)}));
}

/** The dialog that sets [slide] (`SliderDialog`): OK keeps what the slider
 * shows, everything else leaves the setting as it was. */
export function SlideDialog(props: {
  title: string;
  slide: Slide;
  onDone: () => void;
}) {
  const {min, max, step, digits} = props.slide;
  const at = signal(Math.min(Math.max(props.slide.value, min), max));
  const move = (value: number) => at.set(Number(value.toFixed(digits ?? 0)));
  return (
    <Modal
      open
      width={WIDTH}
      title={props.title}
      onClose={props.onDone}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(props.onDone)}
          />
          <Button
            label={tr('OK')}
            variant="primary"
            onPress={() =>
              dismiss(() => {
                const {value, onChange} = props.slide;
                props.onDone();
                if (at() !== value) onChange(at());
              })
            }
          />
        </>
      }
    >
      <View
        style={{
          paddingHorizontal: BUBBLE.width / 2 - TRACK_INSET,
          paddingTop: BUBBLE.height,
        }}
      >
        <View style={{flexDirection: 'row', alignItems: 'center'}}>
          <View
            importantForAccessibility="no-hide-descendants"
            style={{
              pointerEvents: 'none',
              position: 'absolute',
              left: TRACK_INSET,
              right: TRACK_INSET,
              top: -BUBBLE.height,
              height: BUBBLE.height,
            }}
          >
            <View
              class="bg-primary rounded-full"
              style={{
                position: 'absolute',
                start: `${((at() - min) / (max - min)) * 100}%`,
                marginStart: -BUBBLE.width / 2,
                width: BUBBLE.width,
                height: BUBBLE.height,
                alignItems: 'center',
                justifyContent: 'center',
              }}
            >
              <Text
                class="text-primary-foreground"
                style={{fontSize: type.caption, fontWeight: '600'}}
              >
                {worded(props.slide, at())}
              </Text>
            </View>
          </View>
          <ValueSlider
            label={props.slide.label ?? props.title}
            value={at()}
            min={min}
            max={max}
            step={step}
            onChange={move}
            onChangeEnd={move}
          />
        </View>
      </View>
    </Modal>
  );
}
