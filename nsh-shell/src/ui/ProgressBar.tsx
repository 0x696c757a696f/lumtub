import {Progress} from 'nsh/base';

/** A thin bar of how far work is (a download), or a moving one while how
 * far is not known; [label] names the work for screen readers. */
export function ProgressBar(props: {
  value: number;
  indeterminate?: boolean;
  label: string;
}) {
  return (
    <Progress
      value={props.value}
      indeterminate={props.indeterminate}
      accessibilityLabel={props.label}
      trackClass="bg-muted rounded-full h-1"
      indicatorClass="bg-primary rounded-full h-1"
    />
  );
}
