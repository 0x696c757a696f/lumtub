import {View} from 'nsh';
import {unseen} from '../app/page-away';

/** Work going on with no known end, read out as [label] (none: part of a
 * control that says so itself): a turning ring, also while the system asks
 * for less motion (a still one looks stuck), still only while unseen. */
export function Spinner(props: {
  label?: string;
  size?: number;
  onPrimary?: boolean;
}) {
  const size = () => props.size ?? 24;
  const hidden = unseen();
  return (
    <View
      accessible={props.label !== undefined}
      role={props.label !== undefined ? 'progressbar' : undefined}
      accessibilityLabel={props.label}
      accessibilityState={{busy: true}}
      class={`${hidden() ? '' : 'animate-spin'} rounded-full border-2 border-t-transparent ${props.onPrimary ? 'border-primary-foreground' : 'border-primary'}`}
      style={{width: size(), height: size()}}
    />
  );
}
