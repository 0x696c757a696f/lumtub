import {View} from 'nsh';
import {watched} from '../app/progress';
import {tint} from './colors';

/** How much of video [id] was watched, as a bar along its picture's bottom
 * (lib/ui/video_card.dart `WatchProgressBar`); nothing under 2 %. */
export function WatchedBar(props: {id: string}) {
  const share = () => watched(props.id) ?? 0;
  return (
    <If when={share() >= 0.02}>
      <View
        accessible={false}
        style={{
          position: 'absolute',
          left: 0,
          right: 0,
          bottom: 0,
          height: 3,
          backgroundColor: tint('video', 0.45),
        }}
      >
        <View
          class="bg-primary"
          style={{width: `${Math.round(share() * 100)}%`, height: 3}}
        />
      </View>
    </If>
  );
}
