import {Image, Text, View} from 'nsh';

/** A channel's round picture, its initial while there is none
 * (`ChannelAvatar`). */
export function Avatar(props: {
  channel: {name: string; avatar: string};
  size: number;
}) {
  return (
    <View
      class="bg-selected rounded-full"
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
            class="text-selected-foreground"
            style={{fontSize: props.size / 2.4, fontWeight: '600'}}
          >
            {(props.channel.name || '?').slice(0, 1)}
          </Text>
        }
      >
        <Image
          src={props.channel.avatar}
          accessible={false}
          style={{width: '100%', height: '100%', objectFit: 'cover'}}
        />
      </If>
    </View>
  );
}
