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
  return {
    width: board.width,
    height: board.height,
    at: seconds => {
      const tile = () => Storyboards.tile(playable.source, seconds());
      return (
        <If when={tile()}>
          {at => (
            <View
              accessible={false}
              style={{width: board.width, height: board.height}}
            >
              <Image
                src={board.sheets[at().sheet]?.url ?? ''}
                accessible={false}
                style={{
                  position: 'absolute',
                  left: -at().x,
                  top: -at().y,
                  width: board.columns * board.width,
                  height: board.rows * board.height,
                  objectFit: 'none',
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
