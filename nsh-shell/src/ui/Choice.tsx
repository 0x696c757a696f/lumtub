import {tick} from '../app/haptics';
import {Text, View} from 'nsh';
import {Select} from 'nsh/base';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {
  control,
  fingerMargin,
  slopFor,
  fingers,
  pressTarget,
  space,
  STATE_LAYER,
  type,
} from './tokens';
import {POPOVER_LOOK} from './VideoMenu';

/** A small menu of a few choices, its trigger showing the one chosen (the
 * Flutter app's search and explore filter menus), or only [icon] for a
 * menu of actions. */
export function Choice(props: {
  label: string;
  items: {value: string; title: string}[];
  value: string;
  onChange: (value: string) => void;
  icon?: IconName;
  /** An icon before the title, as the Flutter app's `OptionChip`: the
   * first item is the "any" one, and the chip is filled while another is
   * chosen. */
  lead?: IconName;
  /** Fills a [lead] chip or not, where the first item is not the "any"
   * one. */
  changed?: boolean;
  /** An [icon] with no box round it, as Flutter's `IconButton`. */
  bare?: boolean;
}) {
  const title = () =>
    props.items.find(item => item.value === props.value)?.title ?? props.label;
  const changed = () =>
    props.changed ??
    (props.lead !== undefined && props.value !== props.items[0]?.value);
  return (
    <Select
      accessibilityLabel={props.label}
      items={props.items}
      value={props.value}
      onChange={e => {
        if (!e.value) return;
        tick();
        props.onChange(e.value);
      }}
      offset={4}
      {...POPOVER_LOOK}
      trigger={
        <View
          hitSlop={{top: slopFor(control.sm), bottom: slopFor(control.sm)}}
          class={
            props.bare
              ? `rounded-(--radius) ${STATE_LAYER}`
              : changed()
                ? 'bg-primary border border-primary rounded-(--radius) hover:bg-primary/90'
                : `bg-card border border-border rounded-(--radius) ${STATE_LAYER}`
          }
          style={{
            height: control.sm,
            marginVertical: fingerMargin(control.sm),
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.xs,
            paddingLeft: space.sm,
            paddingRight: space.xs,
            ...(props.icon
              ? {
                  width: fingers() ? pressTarget : control.sm,
                  height: fingers() ? pressTarget : control.sm,
                  marginVertical: 0,
                  justifyContent: 'center',
                  paddingLeft: 0,
                  paddingRight: 0,
                }
              : {}),
          }}
        >
          <If when={props.lead}>
            {lead => (
              <Icon
                name={lead()}
                size={16}
                tone={changed() ? 'primary-foreground' : 'foreground'}
              />
            )}
          </If>
          <If
            when={props.icon}
            else={
              <Text
                class={
                  changed() ? 'text-primary-foreground' : 'text-foreground'
                }
                style={{fontSize: type.body, numberOfLines: 1}}
              >
                {title()}
              </Text>
            }
          >
            {icon => <Icon name={icon()} size={16} />}
          </If>
          <If when={!props.icon}>
            <Icon
              name="caretDown"
              size={14}
              tone={changed() ? 'primary-foreground' : 'foreground'}
            />
          </If>
        </View>
      }
    />
  );
}
