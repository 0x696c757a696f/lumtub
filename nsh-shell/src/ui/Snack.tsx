import type {JSX} from 'nsh';
import {Toast} from 'nsh/base';

/** A message a swipe takes away, as a snack bar (Material's, nsh-m3's
 * `Snackbar`): swiped to the end side by 64 points, it asks [onDismiss]. */
export function Snack(props: {onDismiss: () => void; children?: JSX.Element}) {
  return (
    <Toast
      role="status"
      swipeDirection="right"
      swipeThreshold={64}
      onDismissRequest={props.onDismiss}
    >
      {props.children}
    </Toast>
  );
}
