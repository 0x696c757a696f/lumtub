// The player's bars while its video is fetched, alone in a window: the app
// reaches that state only while yt-dlp runs (review/watch.test.tsx).

import {mount, View} from 'nsh';
import {WaitingBars} from '../src/features/waiting-bars';

function Waiting() {
  return (
    <View testID="picture" style={{width: 900, height: 500}}>
      <WaitingBars
        id="aaaaaaaaaaa"
        channelKey=""
        boxWidth={900}
        title="Fetched"
        channel="Channel"
        live={false}
        failed={false}
        hasNext
        onNext={() => undefined}
      />
    </View>
  );
}

mount(Waiting);
