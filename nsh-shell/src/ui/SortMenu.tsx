import {tr} from '../app/l10n';
import {Choice} from './Choice';

/** What a menu entry does besides picking an order. */
const REVERSE = '\u0000reverse';
const ARRANGE = '\u0000arrange';

/** A menu naming the order a list is in, with the others; it can also turn
 * the list around and open the dialog that arranges it by hand
 * (`SortMenu`). */
export function SortMenu(props: {
  label: string;
  orders: readonly {id: string; name: string}[];
  value: string;
  onChange: (order: string) => void;
  /** Whether the list is shown last to first; with [onReverse], the menu
   * offers Reverse order. */
  reversed?: boolean;
  onReverse?: (reversed: boolean) => void;
  onArrange?: () => void;
}) {
  const items = () => [
    ...props.orders.map(o => ({
      value: o.id,
      title:
        o.id === props.value && props.reversed
          ? tr('{0}, reversed', tr(o.name))
          : tr(o.name),
    })),
    ...(props.onReverse ? [{value: REVERSE, title: tr('Reverse order')}] : []),
    ...(props.onArrange
      ? [{value: ARRANGE, title: tr('Arrange by dragging…')}]
      : []),
  ];
  return (
    <Choice
      label={props.label}
      items={items()}
      value={props.value}
      onChange={value => {
        if (value === REVERSE) props.onReverse?.(!props.reversed);
        else if (value === ARRANGE) props.onArrange?.();
        else if (value !== props.value) props.onChange(value);
      }}
    />
  );
}
