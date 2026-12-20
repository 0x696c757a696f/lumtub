import type {JSX} from 'nsh';
import {Toast} from 'nsh/base';
import {rtl} from '../app/l10n';

/** A message a swipe takes away, as a snack bar (Material's, nsh-m3's
 * `Snackbar`): swiped to the end side (right, or left right to left) by 64 points, it asks [onDismiss]. */
export function Snack(props: {onDismiss: () => void; children?: JSX.Element}) {
  return (
    <Toast
      role="status"
      swipeDirection={rtl() ? 'left' : 'right'}
      swipeThreshold={64}
      onDismissRequest={props.onDismiss}
    >
      {props.children}
    </Toast>
  );
}
