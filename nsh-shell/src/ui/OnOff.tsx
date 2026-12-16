import {Switch} from 'nsh/base';
import {moving} from './tokens';

/** A switch (Flutter's Switch), named [label] for screen readers. */
export function OnOff(props: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <Switch
      checked={props.checked}
      disabled={props.disabled}
      accessibilityLabel={props.label}
      onChange={e => props.onChange(e.checked)}
      trackClass={`w-10 h-6 rounded-full bg-input checked:bg-primary justify-center px-[2px] ${moving('transition-colors')}`}
      thumbClass={`w-5 h-5 rounded-full bg-background checked:translate-x-4 ${moving('transition-transform')}`}
    />
  );
}
