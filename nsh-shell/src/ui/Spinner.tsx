import { View } from "nsh";
import { Icon, type IconTone } from "./Icon";

/** Work going on with no known end, read out as [label] (none: part of a
 * control that says so itself): a turning ring, still while the system
 * asks for less motion. */
export function Spinner(props: { label?: string; size?: number; tone?: IconTone }) {
  return (
    <View
      accessible={props.label !== undefined}
      role={props.label !== undefined ? "progressbar" : undefined}
      accessibilityLabel={props.label}
      accessibilityState={{ busy: true }}
      class="animate-spin motion-reduce:animate-none"
      style={{ width: props.size ?? 24, height: props.size ?? 24 }}
    >
      <Icon name="loader-circle" size={props.size ?? 24} tone={props.tone ?? "primary"} />
    </View>
  );
}
