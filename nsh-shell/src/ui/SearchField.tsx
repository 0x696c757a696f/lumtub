import {View} from 'nsh';
import {Input} from 'nsh/base';
import {Button} from './Button';
import {Icon} from './Icon';
import {control, type} from './tokens';
import {corrects} from '../app/form';
import {tr} from '../app/l10n';
import {tvControl} from '../app/tv';

export interface SearchFieldProps {
  value: string;
  placeholder: string;
  onChange: (value: string) => void;
  onSubmit?: (value: string) => void;
  autoFocus?: boolean;
  /** A rounded, filled box with no line round it (a settings list's). */
  pill?: boolean;
  /** The size of its icon in points (20). */
  iconSize?: number;
}

/** Where the middle of the icon and the words after it start, in points. */
const PREFIX = {middle: 23, words: 52} as const;

/** A one-line search box with its icon and a clear button. */
export function SearchField(props: SearchFieldProps) {
  const icon = () => props.iconSize ?? 20;
  return (
    <View
      testID="search-box"
      class={
        props.pill
          ? 'bg-muted rounded-full focus-within:ring-2 focus-within:ring-ring'
          : 'bg-field border border-input rounded-(--radius) focus-within:border-ring'
      }
      style={{
        height: control.field,
        flexDirection: 'row',
        alignItems: 'center',
        // The icon in the middle of the 48 points Flutter's `prefixIcon`
        // has, the words after them.
        paddingLeft: PREFIX.middle - icon() / 2,
        gap: PREFIX.words - PREFIX.middle - icon() / 2,
      }}
    >
      <Icon name="magnifyingGlass" size={icon()} tone="muted-foreground" />
      <Input
        {...tvControl({arrows: 'upDown'})}
        value={props.value}
        placeholder={props.placeholder}
        accessibilityLabel={props.placeholder}
        returnKeyType="search"
        autoCorrect={corrects}
        autoCapitalize="none"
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
