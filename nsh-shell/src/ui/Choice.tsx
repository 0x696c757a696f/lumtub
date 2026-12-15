import { Text, View } from "nsh";
import { Select } from "nsh/base";
import { Icon } from "./Icon";
import { control, space, type } from "./tokens";

/** A small menu of a few choices, its trigger showing the one chosen (the
 * Flutter app's search and explore filter menus). */
export function Choice(props: { label: string; items: { value: string; title: string }[]; value: string; onChange: (value: string) => void }) {
  const title = () => props.items.find((item) => item.value === props.value)?.title ?? props.label;
  return (
    <Select
      accessibilityLabel={props.label}
      items={props.items}
      value={props.value}
      onChange={(e) => e.value && props.onChange(e.value)}
      offset={4}
      popupClass="bg-popover border border-border rounded-(--radius-lg) p-1"
      itemClass="text-popover-foreground rounded-(--radius) px-2 h-8 hover:bg-accent aria-selected:bg-selected aria-selected:text-selected-foreground"
      trigger={
        <View
          class="bg-card border border-input rounded-(--radius) hover:bg-accent"
          style={{ height: control.sm, flexDirection: "row", alignItems: "center", gap: space.xs, paddingLeft: space.sm, paddingRight: space.xs }}
        >
          <Text class="text-foreground" style={{ fontSize: type.body, numberOfLines: 1 }}>
            {title()}
          </Text>
          <Icon name="caretDown" size={14} />
        </View>
      }
    />
  );
}
