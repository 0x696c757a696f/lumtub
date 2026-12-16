import {type JSX} from 'nsh';
import {Button as BaseButton} from 'nsh/base';
import {moving, space} from './tokens';

/** A block of content that can be pressed, named [label] for screen
 * readers: a row of a list, with the hover look of one. */
export function Tap(props: {
  label: string;
  onPress: () => void;
  children?: JSX.Element;
}) {
  return (
    <BaseButton
      accessibilityLabel={props.label}
      onPress={props.onPress}
      class={`rounded-(--radius) hover:bg-accent ${moving('transition-colors')} focus-visible:ring-2 focus-visible:ring-ring`}
      style={{
        paddingVertical: space.sm,
        paddingHorizontal: space.xs,
        gap: space.xs,
        alignItems: 'stretch',
      }}
    >
      {props.children}
    </BaseButton>
  );
}
