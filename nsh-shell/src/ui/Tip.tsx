// The bubble that names what the pointer rests on (Flutter's `Tooltip`,
// `tooltipTheme` in lib/ui/theme.dart).
import {type JSX, Text} from 'nsh';
import {Tooltip} from 'nsh/base';
import {tv} from '../app/tv';
import {tint} from './colors';
import {fingers, moving, space, type} from './tokens';

/** The widest a long text gets before it wraps, in points. */
const WIDEST = 480;

/** A view's `onMouseEnter` where it has nothing else to do there: a
 * plain view lets the pointer through, and so never shows its tooltip. */
export const rests = (): void => undefined;

/** [text] as an element's `tooltip`. Fingers and a TV's remote have no
 * pointer to rest, so nothing is made for them, nor for an empty text. */
export function tip(text: string | undefined): JSX.Element | undefined {
  if (!text || fingers() || tv()) return undefined;
  return (
    <Tooltip
      placement="bottom"
      class={`bg-popover border border-border rounded-(--radius) duration-150 ${moving('transition-opacity')}`}
      startingClass="opacity-0"
      endingClass="opacity-0"
      style={{
        maxWidth: WIDEST,
        paddingHorizontal: space.sm,
        paddingVertical: space.xs,
        boxShadow: `0 2px 8px ${tint('shadow', 0.16)}`,
      }}
    >
      <Text
        class="text-popover-foreground"
        style={{fontSize: type.caption, lineHeight: 16}}
      >
        {text}
      </Text>
    </Tooltip>
  );
}
