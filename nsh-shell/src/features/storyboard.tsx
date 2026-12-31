import {Image, View} from 'nsh';
import {type Playable, Storyboards} from 'lumtub-native';
import type {SeekPreview} from '../ui';

/** The seek bar's preview of [playable] (lib/ui/storyboard_preview.dart
 * `storyboardPreview`): one frame cut out of a storyboard sprite sheet,
 * which the core picked and `Storyboards.tile` finds the frame in; none
 * for a video without a storyboard. */
export function storyboardPreview(playable: Playable): SeekPreview | undefined {
  const board = playable.storyboard;
  if (!board) return undefined;
  // Every storyboard is shown 160 wide, whatever its own frames measure.
  const scale = 160 / board.width;
  const width = board.width * scale;
  const height = board.height * scale;
  return {
    width,
    height,
    at: seconds => {
      const tile = () => Storyboards.tile(playable.source, seconds());
      return (
        <If when={tile()}>
          {at => (
            <View accessible={false} style={{width, height}}>
              <Image
                src={board.sheets[at().sheet]?.url ?? ''}
                accessible={false}
                style={{
                  position: 'absolute',
                  left: -at().x * scale,
                  top: -at().y * scale,
                  width: board.columns * width,
                  height: board.rows * height,
                  // The last sheet has only the rows it fills: scaled by
                  // its width, not stretched to a full sheet's height.
                  objectFit: 'contain',
                  objectPosition: 'left top',
                }}
              />
            </View>
          )}
        </If>
      );
    },
  };
}
