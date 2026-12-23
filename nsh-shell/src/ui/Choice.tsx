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
  BUTTON_LAYER,
  tvCorner,
  type,
} from './tokens';
import {POPOVER_LOOK, TV_SHEET_LOOK} from './VideoMenu';
import {tv, tvStop, TV} from '../app/tv';
import {createRipple} from './Ripple';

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
  const ripple = createRipple();
  // On a TV a stop of the remote, as tall as one, whose choices come up as
  // a sheet (docs/TV.md sections 2 and 4).
  const stop = tv() ? tvStop({}) : null;
  const tall = stop ? TV.focusMin : control.sm;
  const changed = () =>
    props.changed ??
    (props.lead !== undefined && props.value !== props.items[0]?.value);
  const look = () =>
    props.bare
      ? `rounded-(--radius) ${BUTTON_LAYER}`
      : changed()
        ? 'bg-chip-selected border border-chip-selected-border rounded-(--radius) hover:bg-chip-selected/92 active:bg-chip-selected/70'
        : 'bg-chip border border-chip-border rounded-(--radius) hover:bg-chip/92 active:bg-chip/70';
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
      {...(stop ? TV_SHEET_LOOK : POPOVER_LOOK)}
      trigger={
        <View
          {...stop?.props}
          hitSlop={{top: slopFor(tall), bottom: slopFor(tall)}}
          class={ripple.classes(
            `${look()} ${stop ? 'focus:bg-foreground/20 focus-visible:ring-2 focus-visible:ring-ring' : ''}`,
          )}
          onPressDown={ripple.down}
          onPressUp={ripple.up}
          onLayout={ripple.measure}
          style={{
            height: tall,
            marginVertical: fingerMargin(tall),
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.xs,
            paddingLeft: stop ? space.lg : space.sm,
            paddingRight: stop ? space.md : space.xs,
            ...(stop ? {borderRadius: tvCorner()} : undefined),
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
          {ripple.layer(look)}
          <If when={props.lead}>
            {lead => (
              <Icon
                name={lead()}
                size={16}
                tone={
                  changed() ? 'chip-selected-foreground' : 'chip-foreground'
                }
              />
            )}
          </If>
          <If
            when={props.icon}
            else={
              <Text
                class={
                  changed()
                    ? 'text-chip-selected-foreground'
                    : 'text-chip-foreground'
                }
                style={{
                  fontSize: stop ? type.title : type.body,
                  fontWeight: stop ? '500' : undefined,
                  numberOfLines: 1,
                }}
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
              tone={changed() ? 'chip-selected-foreground' : 'chip-foreground'}
            />
          </If>
        </View>
      }
    />
  );
}
