import {Text, View} from 'nsh';
import {Select} from 'nsh/base';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {control, space, type} from './tokens';

/** A small menu of a few choices, its trigger showing the one chosen (the
 * Flutter app's search and explore filter menus), or only [icon] for a
 * menu of actions. */
export function Choice(props: {
  label: string;
  items: {value: string; title: string}[];
  value: string;
  onChange: (value: string) => void;
  icon?: IconName;
}) {
  const title = () =>
    props.items.find(item => item.value === props.value)?.title ?? props.label;
  return (
    <Select
      accessibilityLabel={props.label}
      items={props.items}
      value={props.value}
      onChange={e => e.value && props.onChange(e.value)}
      offset={4}
      popupClass="bg-popover border border-border rounded-(--radius-lg) p-1"
      itemClass="text-popover-foreground rounded-(--radius) px-2 h-8 hover:bg-accent aria-selected:bg-selected aria-selected:text-selected-foreground"
      trigger={
        <View
          class="bg-card border border-input rounded-(--radius) hover:bg-accent"
          style={{
            height: control.sm,
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.xs,
            paddingLeft: space.sm,
            paddingRight: space.xs,
            ...(props.icon
              ? {
                  width: control.sm,
                  justifyContent: 'center',
                  paddingLeft: 0,
                  paddingRight: 0,
                }
              : {}),
          }}
        >
          <If
            when={props.icon}
            else={
              <Text
                class="text-foreground"
                style={{fontSize: type.body, numberOfLines: 1}}
              >
                {title()}
              </Text>
            }
          >
            {icon => <Icon name={icon()} size={16} />}
          </If>
          <If when={!props.icon}>
            <Icon name="caretDown" size={14} />
          </If>
        </View>
      }
    />
  );
}
