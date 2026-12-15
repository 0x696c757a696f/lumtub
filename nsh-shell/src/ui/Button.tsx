import { type JSX, Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Icon, type IconTone } from "./Icon";
import { Spinner } from "./Spinner";
import type { IconName } from "./icons";
import { control, slopFor, space, type } from "./tokens";

/** How a button looks: `primary` for the one main action of a view,
 * `secondary` for the others, `ghost` inside toolbars and rows, `video`
 * over a playing video (white, named by a tooltip). */
export type ButtonVariant = "primary" | "secondary" | "ghost" | "video";

/** How large a button is. */
export type ButtonSize = "sm" | "md";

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
}

const surface: Record<ButtonVariant, string> = {
  primary: "bg-primary hover:bg-primary/90 active:bg-primary/80",
  secondary: "bg-secondary border border-border hover:bg-accent active:bg-accent/80",
  ghost: "bg-transparent hover:bg-accent active:bg-accent/80",
  video: "bg-transparent hover:bg-white/15 active:bg-white/25",
};

const ink: Record<ButtonVariant, { text: string; icon: IconTone }> = {
  primary: { text: "text-primary-foreground", icon: "primary-foreground" },
  secondary: { text: "text-secondary-foreground", icon: "foreground" },
  ghost: { text: "text-foreground", icon: "foreground" },
  video: { text: "text-white", icon: "on-video" },
};

/** The app's button: the platform's button (focus, keys, screen readers)
 * drawn in the skin's colours. */
export function Button(props: ButtonProps) {
  const variant = () => props.variant ?? "secondary";
  const height = () => control[props.size ?? "md"];
  const iconSize = () => props.iconSize ?? (props.size === "sm" ? 16 : 18);
  return (
    <BaseButton
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      tooltip={props.iconOnly ? props.label : undefined}
      accessibilityState={props.active === undefined ? undefined : { selected: props.active }}
      disabled={props.disabled}
      busy={props.busy}
      hitSlop={slopFor(height())}
      onPress={props.onPress}
      class={`${surface[variant()]} rounded-(--radius) transition-colors motion-reduce:transition-none disabled:opacity-50 focus-visible:ring-2 focus-visible:ring-ring`}
      style={{
        height: height(),
        minWidth: props.width ?? height(),
        paddingHorizontal: props.iconOnly ? 0 : space.md,
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        gap: space.sm,
      }}
    >
      <If when={props.busy}>
        <Spinner size={iconSize()} onPrimary={variant() === "primary"} />
      </If>
      <If when={!props.busy && props.icon}>
        {(name) => <Icon name={name() as IconName} size={iconSize()} fill={props.fill} tone={props.active && variant() === "video" ? "primary" : ink[variant()].icon} />}
      </If>
      <If when={!props.iconOnly}>
        <Text class={ink[variant()].text} style={{ fontSize: type.body, fontWeight: "600", numberOfLines: 1 }}>
          {props.label}
        </Text>
      </If>
    </BaseButton>
  );
}

/** A row of buttons. */
export function ButtonRow(props: { children?: JSX.Element }) {
  return <View style={{ flexDirection: "row", alignItems: "center", gap: space.sm }}>{props.children}</View>;
}
