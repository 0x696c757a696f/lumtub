import { Select } from "nsh/base";
import type { SkinName } from "lumtub-native";
import { control } from "./tokens";

/** The skin picker: every skin, by name. */
export function SkinPicker(props: { skins: SkinName[]; value: string; onChange: (id: string) => void }) {
  return (
    <Select
      accessibilityLabel="Skin"
      items={props.skins.map((skin) => ({ value: skin.id, title: skin.name }))}
      value={props.value}
      searchable
      searchPlaceholder="Find a skin"
      onChange={(e) => e.value && props.onChange(e.value)}
      class="bg-card border border-input rounded-(--radius) text-foreground"
      popupClass="bg-popover border border-border rounded-(--radius-lg)"
      style={{ height: control.sm, minWidth: 160 }}
    />
  );
}
