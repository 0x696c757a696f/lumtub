import { Text, View } from "nsh";
import { Select } from "nsh/base";
import type { SkinName } from "lumtub-native";
import { Icon } from "./Icon";
import { control, space, type } from "./tokens";

/** The skin picker: every skin, by name, with a search field. */
export function SkinPicker(props: { skins: SkinName[]; value: string; onChange: (id: string) => void }) {
  const name = () => props.skins.find((skin) => skin.id === props.value)?.name ?? props.value;
  return (
    <Select
      accessibilityLabel="Skin"
      items={props.skins.map((skin) => ({ value: skin.id, title: skin.name }))}
      value={props.value}
      searchable
      searchPlaceholder="Find a skin"
      onChange={(e) => e.value && props.onChange(e.value)}
      offset={4}
      popupClass="bg-popover border border-border rounded-(--radius-lg)"
      itemClass="text-popover-foreground rounded-(--radius) hover:bg-accent aria-selected:bg-selected aria-selected:text-selected-foreground"
      trigger={
        <View
          class="bg-card border border-input rounded-(--radius) hover:bg-accent"
          style={{ height: control.sm, minWidth: 150, flexDirection: "row", alignItems: "center", gap: space.xs, paddingLeft: space.sm, paddingRight: space.xs }}
        >
          <Icon name="palette" size={16} tone="muted-foreground" />
          <Text class="text-foreground" style={{ flex: 1, fontSize: type.body, numberOfLines: 1 }}>
            {name()}
          </Text>
          <Icon name="chevron-down" size={16} tone="muted-foreground" />
        </View>
      }
    />
  );
}
