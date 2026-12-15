import { Text, View } from "nsh";
import { space, Surface } from "../ui";

/** The line along the window's bottom, as the Flutter app's: what the app
 * last did, in a word. */
export function StatusBar(props: { text: string }) {
  return (
    <Surface part="statusBar" class="border-t border-border" style={{ height: 26, flexDirection: "row", alignItems: "center", paddingHorizontal: space.lg }}>
      <Text class="text-muted-foreground" style={{ fontSize: 12, numberOfLines: 1 }}>
        {props.text}
      </Text>
    </Surface>
  );
}
