import {View} from 'nsh';
import {Input} from 'nsh/base';
import {Button} from './Button';
import {Icon} from './Icon';
import {control, space, type} from './tokens';
import {tr} from '../app/l10n';

export interface SearchFieldProps {
  value: string;
  placeholder: string;
  onChange: (value: string) => void;
  onSubmit?: (value: string) => void;
  autoFocus?: boolean;
  /** A rounded, filled box with no line round it (a settings list's). */
  pill?: boolean;
  /** Filled with the page's colour (the settings search). */
  page?: boolean;
}

/** A one-line search box with its icon and a clear button. */
export function SearchField(props: SearchFieldProps) {
  return (
    <View
      testID="search-box"
      class={
        props.pill
          ? 'bg-muted rounded-full focus-within:ring-2 focus-within:ring-ring'
          : `${props.page ? 'bg-background border-border' : 'bg-card border-input'} border rounded-(--radius) focus-within:border-ring`
      }
      style={{
        height: control.field,
        flexDirection: 'row',
        alignItems: 'center',
        // The settings search's icon and words stand where Flutter's
        // `prefixIcon` puts them.
        paddingLeft: props.page ? space.md + 1 : space.md,
        gap: props.page ? space.lg + 3 : space.sm,
      }}
    >
      <Icon name="magnifyingGlass" size={20} tone="muted-foreground" />
      <Input
        value={props.value}
        placeholder={props.placeholder}
        accessibilityLabel={props.placeholder}
        returnKeyType="search"
        autoFocus={props.autoFocus}
        maxLength={500}
        onChange={e => props.onChange(e.value)}
        onSubmit={e => props.onSubmit?.(e.text)}
        class="text-foreground placeholder:text-muted-foreground bg-transparent"
        style={{flex: 1, fontSize: type.title, borderWidth: 0}}
      />
      <If when={props.value.length > 0}>
        <Button
          label={tr('Clear')}
          icon="x"
          iconOnly
          variant="ghost"
          size="sm"
          onPress={() => props.onChange('')}
        />
      </If>
    </View>
  );
}
