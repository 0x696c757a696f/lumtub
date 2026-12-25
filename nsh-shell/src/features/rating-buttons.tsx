import {Text, View} from 'nsh';
import type {CommentRating} from 'lumtub-native';
import {tr} from '../app/l10n';
import {rate, ratedNow} from '../app/ratings';
import {Button, FillIcon, Icon, rests, space, tip, type} from '../ui';

/** The thumbs' size, in points: alone beside the count, and as buttons. */
const THUMB = 14;
const PRESSED_THUMB = 16;

/** Like and dislike under a comment or a post (lib/ui/rating_buttons.dart).
 * The buttons press when its page came with them, signed in; otherwise only
 * the likes show. */
export function RatingButtons(props: {
  id: string;
  likes: string;
  rating?: CommentRating;
}) {
  const now = () =>
    ratedNow(props.id, {likes: props.likes, rating: props.rating});
  const count = (
    <Text
      class="text-muted-foreground"
      accessibilityLabel={`${tr('Like')} ${now().likes || '0'}`}
      style={{fontSize: type.caption}}
    >
      {now().likes || '0'}
    </Text>
  );
  const button = (want: 'like' | 'dislike', put: string, back: string) => {
    const on = () => now().rating?.state === want;
    return (
      <Button
        label={on() ? back : put}
        iconOnly
        size="sm"
        variant="ghost"
        iconSize={PRESSED_THUMB}
        glyph={size => (
          <FillIcon
            name={want === 'like' ? 'thumbsUp' : 'thumbsDown'}
            size={size}
            selected={on()}
            tone={on() ? 'primary' : 'muted-foreground'}
          />
        )}
        onPress={() => rate(props.id, now(), want)}
      />
    );
  };
  return (
    <If
      when={now().rating}
      else={
        <View
          tooltip={tip(
            tr(
              'Likes. Sign in with a browser under Settings › YouTube account to like and dislike',
            ),
          )}
          onMouseEnter={rests}
          style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}
        >
          <Icon name="thumbsUp" size={THUMB} tone="muted-foreground" />
          {count}
        </View>
      }
    >
      <View style={{flexDirection: 'row', alignItems: 'center'}}>
        {button('like', tr('Like'), tr('Remove like'))}
        {count}
        {button('dislike', tr('Dislike'), tr('Remove dislike'))}
      </View>
    </If>
  );
}
