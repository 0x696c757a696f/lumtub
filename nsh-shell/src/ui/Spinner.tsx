import { Progress } from "nsh/base";

/** Work going on with no known end, read out as [label]. */
export function Spinner(props: { label: string; width?: number }) {
  return (
    <Progress
      indeterminate
      accessibilityLabel={props.label}
      style={{ width: props.width ?? 160, height: 4 }}
      trackClass="bg-muted rounded-full"
      indicatorClass="bg-primary rounded-full"
    />
  );
}
