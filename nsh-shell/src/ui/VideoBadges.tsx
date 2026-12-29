import {Text, View} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {tr} from '../app/l10n';
import {startOf} from '../app/schedule';
import {tint} from './colors';
import {rests, tip} from './Tip';
import {type} from './tokens';

/** What a card's badge says in place of the length: "Live now" for a live
 * stream, "Upcoming live" for one scheduled; empty for a video. */
export function statusOf(video: VideoSummary): string {
  if (video.live) return tr('Live now');
  return video.starts != null ? tr('Upcoming live') : '';
}

/** [video] as a screen reader says it beyond its title and channel
 * (`spokenVideo`): its status, when it starts, who can watch and how long
 * it is. */
export function spokenFacts(video: VideoSummary): string[] {
  const status = statusOf(video);
  return [
    status,
    video.starts != null ? tr('Starts {0}', startOf(video.starts)) : '',
    video.members ? tr('Members only') : '',
    !status && video.length ? tr('Length {0}', video.length) : '',
  ];
}

/** The mark on a members-only video, in the green YouTube gives it
 * (`MembersOnlyBadge`), at the picture's lower left, or its [top] left. */
export function MembersBadge(props: {top?: boolean}) {
  return (
    <View
      accessible={false}
      tooltip={tip(tr("Only the channel's members can watch this"))}
      onMouseEnter={rests}
      style={{
        position: 'absolute',
        left: props.top ? 8 : 4,
        ...(props.top ? {top: 8} : {bottom: 4}),
        borderRadius: 4,
        paddingHorizontal: 4,
        paddingVertical: 1,
        backgroundColor: tint('members'),
      }}
    >
      <Text
        style={{
          color: tint('on-video'),
          fontSize: type.caption,
          fontWeight: '600',
          numberOfLines: 1,
        }}
      >
        {tr('Members only')}
      </Text>
    </View>
  );
}
