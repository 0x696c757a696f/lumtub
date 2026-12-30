import {tr} from '../app/l10n';
import {ValueSlider} from './ValueSlider';

/** The playing position over [length] seconds; dragging it seeks when let
 * go. */
export function SeekBar(props: {
  position: number;
  length: number;
  onSeek: (seconds: number) => void;
  /** Where the drag is, while it goes on. */
  onDrag?: (seconds: number) => void;
}) {
  return (
    <ValueSlider
      label={tr('Playback progress')}
      value={props.position}
      min={0}
      max={Math.max(props.length, 1)}
      step={1}
      disabled={props.length <= 0}
      onChange={props.onDrag}
      onChangeEnd={props.onSeek}
    />
  );
}
