import {type JSX, signal, Text, View} from 'nsh';
import {Button as BaseButton} from 'nsh/base';
import {Icon, type IconTone} from './Icon';
import {Spinner} from './Spinner';
import {skinSurface} from './Surface';
import type {IconName} from './icons';
import {control, moving, slopFor, space, type} from './tokens';
import {tv, tvStop, TV} from '../app/tv';

/** How a button looks: `primary` for the one main action of a view,
 * `secondary` for the others, `ghost` inside toolbars and rows, `video`
 * over a playing video (white, named by a tooltip). On the learning pack's
 * dark glass: `learn` the one main action (green), `soft` the others
 * (a faint wash) and `stop` what ends a recording (red). */
export type ButtonVariant =
  | 'primary'
  | 'secondary'
  | 'ghost'
  | 'video'
  | 'learn'
  | 'soft'
  | 'stop';

/** How large a button is. */
export type ButtonSize = 'sm' | 'md';

export interface ButtonProps {
  /** The words on it; for an icon-only button, its accessibility label. */
  label: string;
  /** What a screen reader says, when the words alone do not tell which
   * one it is ("Reset: Mute"); it starts with [label]. */
  accessibilityLabel?: string;
  icon?: IconName;
  /** Shows the icon alone (`label` is still read out). */
  iconOnly?: boolean;
  variant?: ButtonVariant;
  size?: ButtonSize;
  disabled?: boolean;
  busy?: boolean;
  /** Draws the icon filled (a selected state, a player control). */
  fill?: boolean;
  /** Marks it on, as a toggle (theater mode). */
  active?: boolean;
  /** Its size in points, over the size's own (player controls). */
  width?: number;
  iconSize?: number;
  onPress?: () => void;
  /** The skin surface it is drawn as, over its kind's (`chip`). */
  part?: string;
}

const surface: Record<ButtonVariant, string> = {
  primary: 'bg-primary hover:bg-primary/90 active:bg-primary/80',
  secondary:
    'bg-secondary border border-border hover:bg-accent active:bg-accent/80',
  ghost: 'bg-transparent hover:bg-accent active:bg-accent/80',
  video: 'bg-transparent hover:bg-on-video/15 active:bg-on-video/25',
  learn: 'bg-learn hover:bg-learn-hover active:bg-learn-active',
  soft: 'bg-on-video/10 hover:bg-on-video/20 active:bg-on-video/25',
  stop: 'bg-stop hover:bg-stop-hover active:bg-stop-active',
};

const ink: Record<ButtonVariant, {text: string; icon: IconTone}> = {
  primary: {text: 'text-primary-foreground', icon: 'primary-foreground'},
  secondary: {text: 'text-secondary-foreground', icon: 'foreground'},
  ghost: {text: 'text-foreground', icon: 'foreground'},
  video: {text: 'text-on-video', icon: 'on-video'},
  learn: {text: 'text-learn-foreground', icon: 'learn-foreground'},
  soft: {text: 'text-on-video', icon: 'on-video'},
  stop: {text: 'text-on-video', icon: 'on-video'},
};

/** The words' colour on each skin surface a button is drawn as. */
const SKIN_INK: Record<string, {text: string; icon: IconTone}> = {
  button: {text: 'text-button-foreground', icon: 'button-foreground'},
  primaryButton: {
    text: 'text-primary-button-foreground',
    icon: 'primary-button-foreground',
  },
  chip: {text: 'text-chip-foreground', icon: 'chip-foreground'},
  chipSelected: {
    text: 'text-chip-selected-foreground',
    icon: 'chip-selected-foreground',
  },
};

/** The app's button: the platform's button (focus, keys, screen readers)
 * drawn in the skin's colours. */
export function Button(props: ButtonProps) {
  const variant = () => props.variant ?? 'secondary';
  const hovered = signal(false);
  /** The skin's button surface (`controls.button`, `primaryButton`) over
   * the theme's colours, for the raised kinds. */
  const part = () =>
    props.part ??
    (variant() === 'primary'
      ? 'primaryButton'
      : variant() === 'secondary'
        ? 'button'
        : '');
  const look = skinSurface(() =>
    part() && hovered() ? `${part()}:hover` : part(),
  );
  const words = () => SKIN_INK[part()] ?? ink[variant()];
  // On a TV a stop of the remote, as tall as one (docs/TV.md section 2).
  const stop = tv() ? tvStop({}) : null;
  const height = () => (stop ? TV.focusMin : control[props.size ?? 'md']);
  const iconSize = () => props.iconSize ?? (props.size === 'sm' ? 16 : 18);
  return (
    <BaseButton
      {...stop?.props}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      tooltip={props.iconOnly ? props.label : undefined}
      accessibilityState={
        props.active === undefined ? undefined : {selected: props.active}
      }
      disabled={props.disabled}
      busy={props.busy}
      hitSlop={slopFor(height())}
      onPress={props.onPress}
      onLayout={e => look.measure(e.bounds.size.width, e.bounds.size.height)}
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => hovered.set(false)}
      class={`${surface[variant()]} rounded-(--radius) ${moving('transition-colors')} disabled:opacity-50 focus-visible:ring-2 focus-visible:ring-ring ${stop ? 'focus:bg-foreground/20' : ''}`}
      style={{
        height: height(),
        minWidth: props.width ?? height(),
        paddingHorizontal: props.iconOnly ? 0 : space.md,
        flexDirection: 'row',
        alignItems: 'center',
        justifyContent: 'center',
        gap: space.sm,
        ...look.style(),
      }}
    >
      {look.layer()}
      <If when={props.busy}>
        <Spinner size={iconSize()} onPrimary={variant() === 'primary'} />
      </If>
      <If when={!props.busy && props.icon}>
        {name => (
          <Icon
            name={name() as IconName}
            size={iconSize()}
            fill={props.fill}
            tone={
              props.active && variant() === 'video' ? 'primary' : words().icon
            }
          />
        )}
      </If>
      <If when={!props.iconOnly}>
        <Text
          class={words().text}
          style={{fontSize: type.body, fontWeight: '600', numberOfLines: 1}}
        >
          {props.label}
        </Text>
      </If>
    </BaseButton>
  );
}

/** A row of buttons. */
export function ButtonRow(props: {children?: JSX.Element}) {
  return (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
      {props.children}
    </View>
  );
}
