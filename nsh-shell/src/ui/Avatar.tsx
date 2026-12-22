import {Image, Text, View} from 'nsh';
import {duration} from './tokens';

/** A channel's round picture, its initial while there is none
 * (`ChannelAvatar`). */
export function Avatar(props: {
  channel: {name: string; avatar: string};
  size: number;
}) {
  return (
    <View
      class="bg-primary-wash rounded-full"
      style={{
        width: props.size,
        height: props.size,
        overflow: 'hidden',
        alignItems: 'center',
        justifyContent: 'center',
      }}
    >
      <If
        when={props.channel.avatar}
        else={
          <Text
            class="text-foreground"
            style={{fontSize: props.size * 0.425, fontWeight: '600'}}
          >
            {(props.channel.name || '?').slice(0, 1)}
          </Text>
        }
      >
        <Image
          src={props.channel.avatar}
          accessible={false}
          fadeDuration={duration('normal')}
          style={{width: '100%', height: '100%', objectFit: 'cover'}}
        />
      </If>
    </View>
  );
}
