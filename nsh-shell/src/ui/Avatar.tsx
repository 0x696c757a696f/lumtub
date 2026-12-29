import {Image, linkedSignal, Text, View} from 'nsh';
import {PictureWarmth} from './PictureWarmth';
import {duration} from './tokens';

/** A channel's round picture, its initial while there is none
 * (`ChannelAvatar`). */
export function Avatar(props: {
  channel: {name: string; avatar: string};
  size: number;
  /** The size of the initial in points, over the picture's share. */
  letter?: number;
}) {
  /** The picture to show; none once it could not be loaded. */
  const picture = linkedSignal(() => props.channel.avatar);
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
        when={picture()}
        else={
          <Text
            class="text-foreground"
            allowFontScaling={false}
            style={{
              fontSize: props.letter ?? props.size * 0.425,
              fontWeight: '600',
            }}
          >
            {([...props.channel.name.trim()][0] ?? '?').toUpperCase()}
          </Text>
        }
      >
        <Image
          src={picture()}
          accessible={false}
          fadeDuration={duration('normal')}
          onError={() => picture.set('')}
          style={{width: '100%', height: '100%', objectFit: 'cover'}}
        />
        <PictureWarmth />
      </If>
    </View>
  );
}
