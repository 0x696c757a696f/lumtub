import {Slider} from 'nsh/base';
import {tv, tvControl} from '../app/tv';
import {fingers, pressTarget} from './tokens';
import {Slider as M3Slider} from 'nsh-m3';
import {M3_RING, m3Look} from './m3';

/** The size of its thumb. */
const THUMB = 14;

/** A slider over [min] to [max] in [step]s: [onChange] while it moves,
 * [onChangeEnd] once it is let go. */
export function ValueSlider(props: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  disabled?: boolean;
  /** Takes the room of its thumb alone (a slider without Material's
   * overlay): the rest of what can be pressed lies over its neighbours. */
  tight?: boolean;
  onChange?: (value: number) => void;
  onChangeEnd: (value: number) => void;
}) {
  const one = (value: number | number[]) =>
    Array.isArray(value) ? value[0] : value;
  const bounded = () => Math.min(Math.max(props.value, props.min), props.max);
  const top = () => Math.max(props.max, props.min + props.step);
  const height = () => (fingers() ? pressTarget : 24);
  return (
    <If
      when={m3Look() && !tv()}
      else={
        <Slider
          {...tvControl({arrows: 'upDown', off: () => props.disabled})}
          accessibilityLabel={props.label}
          value={Math.min(Math.max(props.value, props.min), props.max)}
          min={props.min}
          max={Math.max(props.max, props.min + props.step)}
          step={props.step}
          disabled={props.disabled}
          onChange={e => props.onChange?.(one(e.value))}
          onChangeEnd={e => props.onChangeEnd(one(e.value))}
          style={{
            flex: 1,
            height: height(),
            marginVertical: props.tight ? (THUMB - height()) / 2 : 0,
          }}
          trackClass={`${fingers() ? 'h-12' : 'h-5'} justify-center px-1.75 disabled:opacity-38`}
          indicatorClass="h-1 rounded-full bg-raised"
          rangeClass="-inset-y-px rounded-full bg-primary"
          thumbClass="w-3.5 h-3.5 rounded-full bg-primary focus-visible:outline-3 focus-visible:outline-ring/50"
        />
      }
    >
      <M3Slider
        class={M3_RING}
        accessibilityLabel={props.label}
        value={bounded()}
        min={props.min}
        max={top()}
        step={props.step}
        disabled={props.disabled}
        valueIndicator={false}
        onChange={e => props.onChange?.(one(e.value))}
        onChangeEnd={e => props.onChangeEnd(one(e.value))}
        style={{flex: 1}}
      />
    </If>
  );
}
