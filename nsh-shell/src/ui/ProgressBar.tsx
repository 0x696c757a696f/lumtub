import {Progress} from 'nsh/base';
import {LinearProgressIndicator} from 'nsh-m3';
import {m3Look} from './m3';

/** A thin bar of how far work is (a download), or a moving one while how
 * far is not known; [label] names the work for screen readers. */
export function ProgressBar(props: {
  value: number;
  indeterminate?: boolean;
  label: string;
}) {
  return (
    <If
      when={m3Look()}
      else={
        <Progress
          value={props.value}
          indeterminate={props.indeterminate}
          accessibilityLabel={props.label}
          trackClass="bg-raised rounded-full h-1"
          indicatorClass="bg-primary rounded-full h-1"
        />
      }
    >
      <LinearProgressIndicator
        value={props.indeterminate ? null : props.value}
        accessibilityLabel={props.label}
      />
    </If>
  );
}
