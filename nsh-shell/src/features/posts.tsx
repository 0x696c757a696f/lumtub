import {cleanup, Image, keymap, List, openUrl, Scroll, Text, View} from 'nsh';
import {
  Church,
  type ChannelSummary,
  type PostSummary,
  type VideoSummary,
} from 'lumtub-native';
import {scrollKeys} from '../app/page-scroll';
import {tr} from '../app/l10n';
import {back} from '../app/nav';
import {Avatar, Button, Icon, Pressable, space, type, VideoRow} from '../ui';
import {pull} from '../ui/pull';
import {Comments} from './comments';
import type {ListOf} from './feed';
import {ImmersiveSwitch, Translatable} from './translatable';

/** About how tall a post is before it is measured, in points: a list
 * takes an unmeasured row for 50 and builds too many of them. */
const ROW_ESTIMATE = 280;

/** The widest a post is shown, in points. */
const POST_WIDTH = 760;
/** The height of a post's pictures, in points (`PostCard`). */
const PICTURE = 240;
/** The size of the channel's picture on a post. */
const AVATAR = 32;

const postUrl = (post: PostSummary) =>
  `https://www.youtube.com/post/${encodeURIComponent(post.id)}`;

/** A channel's community post (lib/ui/pages/channel_page.dart
 * `PostCard`): who and when, its text, pictures, poll and video, its
 * likes, its comments to open ([selected] while they are open beside it),
 * and View in browser. */
function PostCard(props: {
  post: PostSummary;
  channel: ChannelSummary;
  selected: boolean;
  onOpen: (video: VideoSummary) => void;
  /** Offers the post's comments; none where they are already under it. */
  onComments?: (post: PostSummary) => void;
}) {
  return (
    <View
      class={`bg-card border rounded-(--radius-lg) ${props.selected ? 'border-primary' : 'border-border'}`}
      style={{
        maxWidth: POST_WIDTH,
        padding: space.lg,
        gap: space.sm,
        marginBottom: space.md,
        borderWidth: props.selected ? 1.5 : 1,
      }}
    >
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        <Avatar channel={props.channel} size={AVATAR} />
        <Text
          class="text-foreground"
          style={{
            fontSize: type.body,
            fontWeight: '600',
            flex: 1,
            numberOfLines: 1,
          }}
        >
          {props.channel.name}
        </Text>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {props.post.published}
        </Text>
      </View>
      <If when={props.post.text}>
        <Translatable
          text={props.post.text}
          rite={() =>
            Church.channel(props.channel.id, props.channel.name, [], [])
          }
          render={(text, look) => (
            <Text
              class={`${look || 'text-foreground'} select-text`}
              style={{fontSize: type.body, lineHeight: 21}}
            >
              {text}
            </Text>
          )}
        />
      </If>
      <If when={props.post.images.length > 0}>
        <Scroll horizontal style={{height: PICTURE}}>
          <View style={{flexDirection: 'row', gap: space.sm}}>
            <Each of={props.post.images}>
              {src => (
                <Image
                  src={src()}
                  accessible={false}
                  class="bg-muted rounded-(--radius-thumbnail)"
                  style={{height: PICTURE, width: PICTURE, objectFit: 'cover'}}
                />
              )}
            </Each>
          </View>
        </Scroll>
      </If>
      <Each of={props.post.poll}>
        {choice => (
          <Text
            class="text-foreground border border-border rounded-(--radius)"
            style={{
              paddingHorizontal: space.md,
              paddingVertical: space.sm,
              fontSize: type.body,
            }}
          >
            {choice()}
          </Text>
        )}
      </Each>
      <If when={props.post.video}>
        {video => <VideoRow video={video()} onOpen={props.onOpen} />}
      </If>
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.lg}}>
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}
        >
          <Icon name="thumbsUp" size={16} tone="muted-foreground" />
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {props.post.likes}
          </Text>
        </View>
        <If when={props.onComments}>
          {comments => (
            <Button
              label={props.post.comments || tr('Comments')}
              icon="chatCircle"
              variant="ghost"
              size="sm"
              onPress={() => comments()(props.post)}
            />
          )}
        </If>
        <View style={{flex: 1}} />
        <Button
          label={tr('View in browser')}
          icon="arrowSquareOut"
          variant="ghost"
          size="sm"
          onPress={() => void openUrl(postUrl(props.post))}
        />
      </View>
    </View>
  );
}

/** The posts of [channel] as a list for a paged feed; [open] is the post
 * whose comments are open. */
export function postList(
  channel: () => ChannelSummary,
  onOpen: (video: VideoSummary) => void,
  open: () => PostSummary | null,
  onComments: (post: PostSummary) => void,
  onScroll?: (y: number) => void,
): ListOf<PostSummary> {
  const keys = scrollKeys();
  return (posts, onEnd, header, footer, refresh) => {
    const pulling = pull(
      () => refresh.onRefresh,
      () => refresh.refreshing,
    );
    return (
      <List
        onRefresh={pulling.onRefresh}
        refreshing={pulling.refreshing}
        ref={keys.ref}
        onScroll={e => {
          keys.onScroll(e);
          onScroll?.(e.offset.y);
        }}
        each={posts()}
        keyExtractor={p => p.id}
        estimatedItemSize={ROW_ESTIMATE}
        onLoadMore={onEnd}
        header={
          <View>
            {header}
            <View style={{flexDirection: 'row', paddingBottom: space.md}}>
              <ImmersiveSwitch />
            </View>
          </View>
        }
        footer={footer}
        style={{flex: 1}}
        contentClass="px-6 pb-6"
      >
        {post => (
          <PostCard
            post={post()}
            channel={channel()}
            selected={open()?.id === post().id}
            onOpen={onOpen}
            onComments={onComments}
          />
        )}
      </List>
    );
  };
}

/** A post opened from a pasted link, on a page of its own with its
 * comments under it and a way to its channel (`showLinkedPost`). */
export function LinkedPost(props: {
  post: PostSummary;
  channel: ChannelSummary;
  onOpen: (video: VideoSummary) => void;
  onChannel: () => void;
}) {
  return (
    <View style={{flex: 1, alignItems: 'center'}}>
      <View style={{flex: 1, width: '100%', maxWidth: POST_WIDTH}}>
        <Comments
          id={props.post.id}
          post
          creator={props.channel}
          header={
            <View style={{gap: space.sm, paddingTop: space.sm}}>
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.sm,
                }}
              >
                <Button
                  label={tr('Back')}
                  icon="arrowLeft"
                  iconOnly
                  variant="ghost"
                  onPress={() => back()}
                />
                <Text
                  role="header"
                  class="text-foreground"
                  style={{flex: 1, fontSize: type.title, fontWeight: '600'}}
                >
                  {tr('Post comments')}
                </Text>
                <Button
                  label={props.channel.name || tr('Open channel')}
                  variant="ghost"
                  onPress={props.onChannel}
                />
              </View>
              <PostCard
                post={props.post}
                channel={props.channel}
                selected={false}
                onOpen={props.onOpen}
              />
            </View>
          }
        />
      </View>
    </View>
  );
}

/** A post's comments beside the posts, or in their place on a narrow
 * window (`PostCommentsPanel`): the title, Close, the post's text, then its
 * comments, scrolling on their own. */
export function PostComments(props: {post: PostSummary; onClose: () => void}) {
  cleanup(keymap.bind({escape: props.onClose}));
  return (
    <View style={{flex: 1}}>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          paddingLeft: space.lg,
          paddingRight: space.sm,
          paddingTop: space.md,
          paddingBottom: space.xs,
        }}
      >
        <Pressable
          look="plain"
          accessibilityLabel={tr('Post comments')}
          style={{flex: 1}}
          onPress={() => undefined}
        >
          <Text
            role="header"
            class="text-foreground"
            style={{fontSize: type.title, fontWeight: '600'}}
          >
            {tr('Post comments')}
          </Text>
        </Pressable>
        <Button
          label={tr('Close (Esc)')}
          icon="x"
          iconOnly
          variant="ghost"
          onPress={props.onClose}
        />
      </View>
      <If when={props.post.text}>
        <Text
          class="text-muted-foreground select-text"
          style={{
            fontSize: type.body,
            lineHeight: 20,
            numberOfLines: 3,
            paddingHorizontal: space.lg,
            paddingBottom: space.sm,
          }}
        >
          {props.post.text}
        </Text>
      </If>
      <View class="bg-border" style={{height: 1}} />
      <Comments id={props.post.id} post />
    </View>
  );
}
