import {computed, type JSX} from 'nsh';
import {Select} from 'nsh/base';
import {tvPopup} from '../app/tv';
import {pickLook} from './menu-look';

export interface PickerItem {
  value: string;
  title: string;
  /** What choosing it means, under it in a dialog. */
  detail?: string;
}

/** [children] as the trigger of a list of [items], the way a settings row
 * opens its choices (the Flutter app's `PopupItem`); a long list has a search
 * field. */
export function PickMenu(props: {
  label: string;
  searchLabel?: string;
  items: PickerItem[];
  value: string;
  disabled?: boolean;
  onChange: (value: string) => void;
  /** Opens at the row's end, where its value stands, else under its name. */
  atEnd?: boolean;
  /** The height of the row, which the list opens over. */
  over?: number;
  /** Comes up as a sheet on a phone (`pickFromSheet`), with no search. */
  sheet?: boolean;
  children: JSX.Element;
}) {
  const popup = tvPopup();
  // Kept, since a list and a spread are made anew each time they are read.
  const items = computed(() => props.items);
  const searchable = () => !props.sheet && items().length > 12;
  const pick = computed(() =>
    pickLook({
      items: items(),
      label: props.label,
      sheet: props.sheet,
      searchable: searchable(),
    }),
  );
  return (
    <Select
      onOpenChange={e => popup(e.open)}
      accessibilityLabel={props.label}
      value={props.value}
      disabled={props.disabled}
      searchable={searchable()}
      searchPlaceholder={props.searchLabel}
      onChange={e => e.value && props.onChange(e.value)}
      align={props.atEnd ? 'end' : 'start'}
      offset={-Math.max(0, (props.over ?? 0) - 5)}
      {...pick()}
      trigger={props.children}
    />
  );
}
