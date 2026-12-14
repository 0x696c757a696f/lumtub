import { Slider } from "nsh/base";

/** The playing position over [length] seconds; dragging it seeks when let
 * go. */
export function SeekBar(props: { position: number; length: number; onSeek: (seconds: number) => void }) {
  return (
    <Slider
      accessibilityLabel="Position"
      value={Math.min(props.position, props.length)}
      min={0}
      max={Math.max(props.length, 1)}
      step={1}
      disabled={props.length <= 0}
      onChangeEnd={(e) => props.onSeek(Array.isArray(e.value) ? e.value[0] : e.value)}
      style={{ flex: 1, height: 24 }}
      trackClass="bg-muted rounded-full h-1"
      rangeClass="bg-primary rounded-full"
      thumbClass="bg-primary rounded-full w-3 h-3 focus-visible:ring-2 focus-visible:ring-ring"
    />
  );
}
