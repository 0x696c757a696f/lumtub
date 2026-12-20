import {type JSX, View} from 'nsh';
import {tick} from '../app/haptics';
import {Button} from './Button';
import type {IconName} from './icons';
import {space} from './tokens';

/** A wrapping row of choice chips, the chosen one filled (the Flutter app's
 * `ChoiceChip` rows), with [trailing] after them. */
export function Chips<T>(props: {
  items: T[];
  label: (item: T) => string;
  selected: (item: T) => boolean;
  onPick: (item: T) => void;
  icon?: (item: T) => IconName | undefined;
  /** Chips that cannot be picked now. */
  disabled?: (item: T) => boolean;
  trailing?: JSX.Element;
}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        gap: space.sm,
        alignItems: 'center',
        maxWidth: '100%',
      }}
    >
      <Each of={props.items}>
        {item => (
          <Button
            label={props.label(item())}
            icon={props.icon?.(item())}
            size="sm"
            variant={props.selected(item()) ? 'primary' : 'secondary'}
            part={props.selected(item()) ? 'chipSelected' : 'chip'}
            active={props.selected(item())}
            disabled={props.disabled?.(item())}
            onPress={() => {
              tick();
              props.onPick(item());
            }}
          />
        )}
      </Each>
      {props.trailing}
    </View>
  );
}
