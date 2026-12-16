import { Slider } from "nsh/base";

/** A slider over [min] to [max] in [step]s: [onChange] while it moves,
 * [onChangeEnd] once it is let go. */
export function ValueSlider(props: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  disabled?: boolean;
  onChange?: (value: number) => void;
  onChangeEnd: (value: number) => void;
}) {
  const one = (value: number | number[]) => (Array.isArray(value) ? value[0] : value);
  return (
    <Slider
      accessibilityLabel={props.label}
      value={Math.min(Math.max(props.value, props.min), props.max)}
      min={props.min}
      max={Math.max(props.max, props.min + props.step)}
      step={props.step}
      disabled={props.disabled}
      onChange={(e) => props.onChange?.(one(e.value))}
      onChangeEnd={(e) => props.onChangeEnd(one(e.value))}
      style={{ flex: 1, height: 24 }}
      trackClass="h-5 justify-center px-[7px] disabled:opacity-50"
      indicatorClass="h-1.5 rounded-full bg-input/40"
      rangeClass="rounded-full bg-primary"
      thumbClass="w-3.5 h-3.5 rounded-full bg-primary border-2 border-card hover:brightness-105 focus-visible:outline-3 focus-visible:outline-ring/50"
    />
  );
}
