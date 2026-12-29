import {View} from 'nsh';
import {RippleButton} from './Ripple';
import {fingerSize, moving} from './tokens';

/** A round patch of [rgb] (0xRRGGBB). With [onPress] it is a choice named
 * [label], ringed while [selected]; without, it only shows the colour. */
export function Swatch(props: {
  rgb: number;
  label: string;
  size?: number;
  selected?: boolean;
  onPress?: () => void;
}) {
  const size = () => props.size ?? 36;
  const patch = () => (
    <View
      class={`rounded-full border ${props.selected ? 'border-primary' : 'border-border'}`}
      style={{
        width: size(),
        height: size(),
        borderWidth: props.selected ? 3 : 1,
        backgroundColor: `#${props.rgb.toString(16).padStart(6, '0')}`,
      }}
    />
  );
  return (
    <If when={props.onPress} else={patch()}>
      {press => (
        <RippleButton
          accessibilityLabel={props.label}
          onPress={press()}
          class={`rounded-full items-center justify-center ${fingerSize()} ${moving('transition-colors')} focus-visible:ring-2 focus-visible:ring-ring`}
        >
          {patch()}
        </RippleButton>
      )}
    </If>
  );
}
