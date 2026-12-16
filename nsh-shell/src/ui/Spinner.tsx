import {View} from 'nsh';

/** Work going on with no known end, read out as [label] (none: part of a
 * control that says so itself): a turning ring, still while the system
 * asks for less motion. */
export function Spinner(props: {
  label?: string;
  size?: number;
  onPrimary?: boolean;
}) {
  const size = () => props.size ?? 24;
  return (
    <View
      accessible={props.label !== undefined}
      role={props.label !== undefined ? 'progressbar' : undefined}
      accessibilityLabel={props.label}
      accessibilityState={{busy: true}}
      class={`animate-spin motion-reduce:animate-none rounded-full border-2 border-t-transparent ${props.onPrimary ? 'border-primary-foreground' : 'border-primary'}`}
      style={{width: size(), height: size()}}
    />
  );
}
