import { Image, token } from "nsh";
import { iconSource, type IconName } from "./icons";

/** The theme roles an icon is drawn in. */
export type IconTone = "foreground" | "muted-foreground" | "primary" | "primary-foreground" | "destructive";

export interface IconProps {
  name: IconName;
  /** Its size in points (20 by default). */
  size?: number;
  /** The role it is drawn in (`foreground` by default). */
  tone?: IconTone;
}

/** A Lucide icon in a theme colour. Decorative: the control around it
 * carries the label. */
export function Icon(props: IconProps) {
  const size = () => props.size ?? 20;
  return (
    <Image
      src={iconSource(props.name)}
      accessible={false}
      style={{ width: size(), height: size(), pointerEvents: "none", tintColor: token(props.tone ?? "foreground") }}
    />
  );
}
