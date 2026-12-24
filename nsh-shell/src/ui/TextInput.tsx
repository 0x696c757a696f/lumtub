import {split} from 'nsh';
import {Input, type InputProps} from 'nsh/base';
import {TV} from '../app/tv';
import {control, space, type} from './tokens';

/** How a text input looks: `field` a box of its own (the default), `bare`
 * no box, inside a bar that draws one (the top bar's search), `tv` the TV's
 * large search box. */
export type TextInputLook = 'field' | 'bare' | 'tv';

const LOOK: Record<TextInputLook, string> = {
  field:
    'bg-field border border-input rounded-(--radius) text-foreground placeholder:text-muted-foreground focus:border-ring',
  bare: 'bg-transparent text-foreground placeholder:text-muted-foreground',
  tv: 'bg-secondary rounded-(--radius-lg) text-foreground placeholder:text-muted-foreground',
};

/** A text input without a label of its own (the platform's `Input`), in
 * the app's look: one line a control tall, or the height its caller gives
 * a multiline one. The caller's `style` places it (flex, width, margins,
 * a multiline height). [mono] sets it in the theme's `font-mono` stack,
 * [code] in the system's monospace face (cookies, rule lists). */
export function TextInput(
  props: Omit<InputProps, 'class' | 'classList'> & {
    look?: TextInputLook;
    mono?: boolean;
    code?: boolean;
  },
) {
  const [own, rest] = split(props, ['look', 'mono', 'code', 'style']);
  const look = () => own.look ?? 'field';
  return (
    <Input
      {...rest}
      class={`${LOOK[look()]} ${own.mono ? 'font-mono' : ''}`}
      style={[
        look() === 'tv'
          ? {
              height: TV.focusMin,
              paddingHorizontal: space.lg,
              fontSize: type.heading,
            }
          : look() === 'bare'
            ? {fontSize: type.body, borderWidth: 0}
            : {
                height: control.field,
                paddingHorizontal: space.md,
                fontSize: type.title,
              },
        own.code ? {fontFamily: 'monospace'} : null,
        own.style,
      ]}
    />
  );
}
