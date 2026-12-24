import {Text, View} from 'nsh';
import {tv, TV, tvStop} from '../app/tv';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {ButtonMenu, LineMenuItem, MenuSeparator, TickMenuItem} from './Menu';
import {createRipple} from './Ripple';
import {slopFor, space, STATE_LAYER, type} from './tokens';

/** One line of a [TextMenu]. */
interface TextMenuItem {
  value: string;
  title: string;
  /** Ticked, for one that is not the choice itself. */
  on?: boolean;
  /** Stands before one that is done, not chosen. */
  icon?: IconName;
  /** A line parts it from those over it. */
  apart?: boolean;
}

/** The words in the colour of their icon. */
const INK = {
  'tv-focus-foreground': 'text-tv-focus-foreground',
  primary: 'text-primary',
  foreground: 'text-foreground',
};

/** A choice shown as words after their icon, with no frame, which opens a
 * menu of the others (the Flutter app's `LengthMenu`, `SortMenu`). The
 * first item is the "any" one unless [plain]: another is tinted. [shown]
 * stands for the chosen one's own words. On a TV it is a stop of the
 * remote. */
export function TextMenu(props: {
  label: string;
  icon: IconName;
  items: TextMenuItem[];
  value: string;
  plain?: boolean;
  shown?: string;
  onChange: (value: string) => void;
}) {
  const title = () =>
    props.shown ??
    props.items.find(item => item.value === props.value)?.title ??
    props.label;
  const on = () => !props.plain && props.value !== props.items[0]?.value;
  const ripple = createRipple();
  const stop = tv() ? tvStop({}) : null;
  const tall = stop ? TV.focusMin : 32;
  const lit = () => !!stop?.focused();
  // Words alone still have to look like a button from the sofa.
  const look = () =>
    lit()
      ? 'rounded-full bg-tv-focus'
      : `rounded-full ${stop ? (on() ? 'bg-tv-chosen' : 'bg-foreground/10') : ''} ${STATE_LAYER}`;
  const tone = () =>
    lit() ? 'tv-focus-foreground' : on() ? 'primary' : 'foreground';
  return (
    <ButtonMenu
      label={props.label}
      height={tall}
      align="start"
      trigger={
        <View
          {...stop?.props}
          role="button"
          accessibilityLabel={`${props.label}, ${title()}`}
          class={ripple.classes(look())}
          onPressDown={ripple.down}
          onPressUp={ripple.up}
          onLayout={ripple.measure}
          hitSlop={slopFor(tall)}
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: 6,
            paddingHorizontal: stop ? space.md : space.sm,
            height: tall,
          }}
        >
          {ripple.layer(look)}
          <Icon name={props.icon} size={18} tone={tone()} />
          <Text
            class={INK[tone()]}
            style={{fontSize: type.body, fontWeight: '600', numberOfLines: 1}}
          >
            {title()}
          </Text>
        </View>
      }
    >
      <Each of={props.items}>
        {item => (
          <>
            <If when={item().apart}>
              <MenuSeparator />
            </If>
            <If
              when={item().icon}
              else={
                <TickMenuItem
                  label={item().title}
                  on={item().on ?? item().value === props.value}
                  onSelect={() => props.onChange(item().value)}
                />
              }
            >
              {icon => (
                <LineMenuItem
                  tall
                  icon={icon()}
                  label={item().title}
                  onSelect={() => props.onChange(item().value)}
                />
              )}
            </If>
          </>
        )}
      </Each>
    </ButtonMenu>
  );
}
