import { Slider } from "nsh/base";
import { tr } from "../app/l10n";

/** The playing position over [length] seconds; dragging it seeks when let
 * go. */
export function SeekBar(props: { position: number; length: number; onSeek: (seconds: number) => void }) {
  return (
    <Slider
      accessibilityLabel={tr("Position")}
      value={Math.min(props.position, props.length)}
      min={0}
      max={Math.max(props.length, 1)}
      step={1}
      disabled={props.length <= 0}
      onChangeEnd={(e) => props.onSeek(Array.isArray(e.value) ? e.value[0] : e.value)}
      style={{ flex: 1, height: 24 }}
      trackClass="h-5 justify-center px-[7px] disabled:opacity-50"
      indicatorClass="h-1.5 rounded-full bg-input/40"
      rangeClass="rounded-full bg-primary"
      thumbClass="w-3.5 h-3.5 rounded-full bg-primary border-2 border-card hover:brightness-105 focus-visible:outline-3 focus-visible:outline-ring/50"
    />
  );
}
