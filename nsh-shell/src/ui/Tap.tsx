import {type JSX} from 'nsh';
import {fingers, moving, pressTarget, space, STATE_LAYER} from './tokens';
import {RippleButton} from './Ripple';
import {tv, tvStop, TV} from '../app/tv';

/** A block of content that can be pressed, named [label] for screen
 * readers: a row of a list, with the hover look of one; [selected] marks
 * the chosen one of a group of radio buttons. */
export function Tap(props: {
  label: string;
  onPress: () => void;
  selected?: boolean;
  disabled?: boolean;
  children?: JSX.Element;
}) {
  // On a TV a stop of the remote, as tall as one (docs/TV.md section 2).
  const stop = tv() ? tvStop({off: () => props.disabled}) : null;
  return (
    <RippleButton
      {...stop?.props}
      role={props.selected == null ? undefined : 'radio'}
      selected={props.selected}
      disabled={props.disabled}
      accessibilityLabel={props.label}
      onPress={props.onPress}
      class={`rounded-(--radius) ${STATE_LAYER} ${moving('transition-colors')} focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-38 ${stop ? 'focus:bg-foreground/20' : ''}`}
      style={{
        minHeight: stop ? TV.focusMin : fingers() ? pressTarget : undefined,
        justifyContent: stop || fingers() ? 'center' : undefined,
        paddingVertical: space.sm,
        paddingHorizontal: space.xs,
        gap: space.xs,
        alignItems: 'stretch',
      }}
    >
      {props.children}
    </RippleButton>
  );
}
