import {tick} from '../app/haptics';
import {computed, Text, View} from 'nsh';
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
import {pickLook} from './menu-look';
import {tv, tvPopup, tvStop, TV} from '../app/tv';
import {createRipple} from './Ripple';

/** The words of a pick in the colour of its icons. */
const INK_TEXT: Partial<Record<IconTone, string>> = {
  'tv-focus-foreground': 'text-tv-focus-foreground',
  foreground: 'text-foreground',
  'muted-foreground': 'text-muted-foreground',
  'chip-selected-foreground': 'text-chip-selected-foreground',
  'chip-foreground': 'text-chip-foreground',
  'topbar-foreground': 'text-topbar-foreground',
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
  leadTone?: IconTone;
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
  /** It stands in a page's bar and takes its ink. */
  onBar?: boolean;
  /** Its choices come up as a sheet on a phone too (`pickFromSheet`). */
  sheet?: boolean;
  /** What it says in place of its choice's title, on a quiet ground: small,
   * unless it is as tall as the buttons beside it. */
  says?: string;
}) {
  // Kept, since a list and a spread are made anew each time they are read.
  const items = computed(() => props.items);
  const pick = computed(() =>
    pickLook({
      items: items(),
      label: props.label,
      sheet: props.sheet,
      kind: props.lead ? 'option' : 'menu',
    }),
  );
  const title = () => {
    if (props.says) return props.says;
    const at = items().findIndex(item => item.value === props.value);
    return (
      (at > 0 || !props.any ? items()[at]?.title : undefined) ?? props.label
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
    (props.lead !== undefined && props.value !== items()[0]?.value);
  // A TV's states (docs/TV.md section 2): under the remote the fill, one
  // that is set the accent's tint and line.
  const lit = () => !!stop?.focused() && !props.icon;
  const look = () =>
    lit()
      ? 'bg-tv-focus active:bg-tv-focus-pressed'
      : stop && changed() && !props.bare
        ? 'bg-tv-chosen border-2 border-primary'
        : rest();
  const small = () => !!props.says && !props.height && !stop;
  const ink = (): IconTone => {
    if (lit()) return 'tv-focus-foreground';
    if (props.says) return small() ? 'muted-foreground' : 'foreground';
    if (stop) return 'foreground';
    if (props.onBar) return 'topbar-foreground';
    return changed() ? 'chip-selected-foreground' : 'chip-foreground';
  };
  const rest = () =>
    props.says
      ? `bg-muted border border-border rounded-(--radius) ${BUTTON_LAYER}`
      : props.bare
        ? // Words alone still have to look like a button from the sofa.
          `rounded-(--radius) ${stop && !props.icon ? 'bg-foreground/10' : BUTTON_LAYER}`
        : changed()
          ? 'bg-chip-selected border border-chip-selected-border rounded-(--radius) hover:bg-chip-selected/92 active:bg-chip-selected/70'
          : 'bg-chip border border-chip-border rounded-(--radius) hover:bg-chip/92 active:bg-chip/70';
  return (
    <Select
      onOpenChange={e => popup(e.open)}
      accessibilityLabel={props.label}
      value={props.value}
      onChange={e => {
        if (!e.value) return;
        tick();
        props.onChange(e.value);
      }}
      // A chip's list opens under it, a button's over it.
      offset={props.lead ? 4 : -(props.icon && fingers() ? pressTarget : tall)}
      {...pick()}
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
            paddingRight:
              stop || option || props.height
                ? space.md
                : small()
                  ? space.sm
                  : space.xs,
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
                tone={
                  lit()
                    ? ink()
                    : (props.leadTone ?? (props.strong ? 'primary' : ink()))
                }
              />
            )}
          </If>
          <If
            when={props.icon}
            else={
              <Text
                class={INK_TEXT[ink()]}
                style={{
                  fontSize: stop
                    ? TV.buttonType
                    : small()
                      ? type.caption
                      : type.body,
                  fontWeight:
                    props.strong || props.says
                      ? '600'
                      : stop
                        ? '500'
                        : undefined,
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
            <Icon
              name="caretDown"
              size={props.says ? 12 : option ? 18 : 14}
              tone={props.says && !lit() ? 'muted-foreground' : ink()}
            />
          </If>
        </View>
      }
    />
  );
}
