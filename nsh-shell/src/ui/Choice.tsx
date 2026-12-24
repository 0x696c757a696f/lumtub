import {tick} from '../app/haptics';
import {Text, View} from 'nsh';
import {Select} from 'nsh/base';
import {Icon, type IconTone} from './Icon';
import type {IconName} from './icons';
import {
  chipIcon,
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
import {pickLook} from './VideoMenu';
import {tv, tvPopup, tvStop, TV} from '../app/tv';
import {createRipple} from './Ripple';

/** The words of a pick in the colour of its icons. */
const INK_TEXT: Partial<Record<IconTone, string>> = {
  'tv-focus-foreground': 'text-tv-focus-foreground',
  foreground: 'text-foreground',
  'chip-selected-foreground': 'text-chip-selected-foreground',
  'chip-foreground': 'text-chip-foreground',
};

/** A small menu of a few choices, its trigger showing the one chosen (the
 * Flutter app's search and explore filter menus), or only [icon] for a
 * menu of actions. */
export function Choice(props: {
  label: string;
  /** A [detail] stands under its title in the list, in small type. */
  items: {value: string; title: string; detail?: string}[];
  value: string;
  onChange: (value: string) => void;
  icon?: IconName;
  /** An icon before the title, as the Flutter app's `OptionChip`: the
   * first item is the "any" one, and the chip is filled while another is
   * chosen. */
  lead?: IconName;
  /** Says its [label] instead of the first item's name while that one is
   * chosen. */
  any?: boolean;
  /** Fills a [lead] chip or not, where the first item is not the "any"
   * one. */
  changed?: boolean;
  /** Drawn this tall, with no finger's margin (a row of filters); the
   * press target still grows. */
  height?: number;
  /** The [lead] in the accent's colour and the words semibold
   * (`_LanguageButton`). */
  strong?: boolean;
  iconSize?: number;
  /** An [icon] with no box round it, as Flutter's `IconButton`. */
  bare?: boolean;
}) {
  const title = () => {
    const at = props.items.findIndex(item => item.value === props.value);
    return (
      (at > 0 || !props.any ? props.items[at]?.title : undefined) ?? props.label
    );
  };
  const ripple = createRipple();
  // On a TV a stop of the remote, as tall as one, whose choices come up as
  // a sheet (docs/TV.md sections 2 and 4).
  const stop = tv() ? tvStop({}) : null;
  const popup = tvPopup();
  /** An `OptionChip`, whose icons and gaps are Material's chip's. */
  const option = !!props.lead && !props.height && !stop;
  const tall = stop
    ? TV.focusMin
    : (props.height ?? (option ? control.chip : control.sm));
  const changed = () =>
    props.changed ??
    (props.lead !== undefined && props.value !== props.items[0]?.value);
  // A TV's states (docs/TV.md section 2): under the remote the fill, one
  // that is set the accent's tint and line.
  const lit = () => !!stop?.focused() && !props.icon;
  const look = () =>
    lit()
      ? 'bg-tv-focus active:bg-tv-focus-pressed'
      : stop && changed() && !props.bare
        ? 'bg-tv-chosen border-2 border-primary'
        : rest();
  const ink = (): IconTone => {
    if (lit()) return 'tv-focus-foreground';
    if (stop) return 'foreground';
    return changed() ? 'chip-selected-foreground' : 'chip-foreground';
  };
  const rest = () =>
    props.bare
      ? // Words alone still have to look like a button from the sofa.
        `rounded-(--radius) ${stop && !props.icon ? 'bg-foreground/10' : BUTTON_LAYER}`
      : changed()
        ? 'bg-chip-selected border border-chip-selected-border rounded-(--radius) hover:bg-chip-selected/92 active:bg-chip-selected/70'
        : 'bg-chip border border-chip-border rounded-(--radius) hover:bg-chip/92 active:bg-chip/70';
  return (
    <Select
      onOpenChange={e => popup(e.open)}
      accessibilityLabel={props.label}
      items={props.items}
      value={props.value}
      onChange={e => {
        if (!e.value) return;
        tick();
        props.onChange(e.value);
      }}
      offset={4}
      {...pickLook()}
      renderItem={
        props.items.some(item => item.detail)
          ? entry => (
              <Detailed
                title={entry.title}
                detail={props.items[entry.index]?.detail}
              />
            )
          : undefined
      }
      trigger={
        <View
          {...stop?.props}
          hitSlop={{top: slopFor(tall), bottom: slopFor(tall)}}
          class={ripple.classes(
            `${look()} ${stop && props.icon ? 'focus:bg-foreground/20' : ''}`,
          )}
          onPressDown={ripple.down}
          onPressUp={ripple.up}
          onLayout={ripple.measure}
          style={{
            height: tall,
            marginVertical: props.height ? 0 : fingerMargin(tall),
            flexDirection: 'row',
            alignItems: 'center',
            gap: option ? 0 : space.xs,
            paddingLeft: stop
              ? TV.chipPadding
              : option
                ? chipIcon.start
                : props.height
                  ? space.md
                  : space.sm,
            paddingRight: stop || option || props.height ? space.md : space.xs,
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
                size={props.strong || option ? 18 : 16}
                tone={props.strong && !lit() ? 'primary' : ink()}
              />
            )}
          </If>
          <If
            when={props.icon}
            else={
              <Text
                class={INK_TEXT[ink()]}
                style={{
                  fontSize: stop ? TV.buttonType : type.body,
                  fontWeight: props.strong ? '600' : stop ? '500' : undefined,
                  marginStart: option
                    ? chipIcon.gap
                    : props.strong
                      ? space.xs
                      : undefined,
                  numberOfLines: 1,
                }}
              >
                {title()}
              </Text>
            }
          >
            {icon => <Icon name={icon()} size={props.iconSize ?? 16} />}
          </If>
          <If when={!props.icon}>
            <Icon name="caretDown" size={option ? 18 : 14} tone={ink()} />
          </If>
        </View>
      }
    />
  );
}

/** An item of the list with what choosing it means under its title. */
function Detailed(props: {title: string; detail?: string}) {
  return (
    <View style={{paddingVertical: space.xs, gap: 2, maxWidth: 320}}>
      <Text style={{fontSize: type.body}}>{props.title}</Text>
      <If when={props.detail}>
        {detail => (
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {detail()}
          </Text>
        )}
      </If>
    </View>
  );
}
