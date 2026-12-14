import { type JSX, Text, View } from "nsh";
import { TitleBar as WindowTitleBar } from "nsh/base";
import { titleBar } from "nsh/desktop";
import { space, type } from "./tokens";

/** The window's own bar: the app's name, then [children] (page actions),
 * clear of the system's window buttons. */
export function TitleBar(props: { title: string; children?: JSX.Element }) {
  return (
    <WindowTitleBar class="bg-background border-b border-border">
      <View
        style={{
          flex: 1,
          height: titleBar().height || 44,
          flexDirection: "row",
          alignItems: "center",
          gap: space.sm,
          paddingLeft: titleBar().left + space.md,
          paddingRight: titleBar().right + space.md,
        }}
      >
        <Text class="text-foreground" style={{ fontSize: type.body, fontWeight: "700", numberOfLines: 1 }}>
          {props.title}
        </Text>
        <View style={{ flex: 1 }} />
        {props.children}
      </View>
    </WindowTitleBar>
  );
}
