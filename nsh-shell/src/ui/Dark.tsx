// The dark laid over a part of the window while the lights are off: a press
// on it turns them back on (lib/ui/lights_off.dart `LightsOffLayer`).
import { View } from "nsh";
import { lightsOff } from "../app/lights";
import { lightsOffDim } from "../app/preferences";
import { tr } from "../app/l10n";

/** Fills its parent, which must be laid out relative to it. */
export function Dark() {
  return (
    <If when={lightsOff()}>
      <View
        role="button"
        accessibilityLabel={tr("Lights on (B)")}
        class="transition-opacity duration-200"
        style={{ position: "absolute", left: 0, top: 0, right: 0, bottom: 0, backgroundColor: `rgba(0, 0, 0, ${lightsOffDim() / 100})` }}
        onPress={() => lightsOff.set(false)}
      />
    </If>
  );
}
