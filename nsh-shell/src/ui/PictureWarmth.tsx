import {View} from 'nsh';
import {WarmLight} from 'lumtub-native';
import {warmNow} from '../app/appearance';

/** The warm light over a picture of the page (`pictureWarmth`): laid over
 * its frame, it multiplies what is under it by the lamp's colour. */
export function PictureWarmth() {
  return (
    <If when={warmNow() > 0}>
      <View
        accessible={false}
        style={{
          position: 'absolute',
          left: 0,
          top: 0,
          right: 0,
          bottom: 0,
          pointerEvents: 'none',
          mixBlendMode: 'multiply',
          backgroundColor: WarmLight.tint(warmNow()),
        }}
      />
    </If>
  );
}
