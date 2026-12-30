import {PictureWarmth} from '../ui/PictureWarmth';
import {
  cleanup,
  Image,
  keymap,
  List,
  type ListRef,
  openUrl,
  Scroll,
  signal,
  Text,
  token,
  View,
  windowSize,
} from 'nsh';
import {
  Church,
  type ChannelSummary,
  type PostSummary,
  type VideoSummary,
} from 'lumtub-native';
import {scrollKeys} from '../app/page-scroll';
import {tr} from '../app/l10n';
import {back} from '../app/nav';
import {vote, votedNow} from '../app/ratings';
import {
  Avatar,
  Button,
  Icon,
  Pressable,
  smoothWheel,
  space,
  type,
  VideoRow,
} from '../ui';
import {motionReduced} from '../ui/tokens';
import {pull} from '../ui/pull';
import {Comments} from './comments';
import {RatingButtons} from './rating-buttons';
import type {ListOf} from './feed';
import {ImmersiveSwitch, Translatable} from './translatable';
import {sideScrolled} from '../app/wheel-back';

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

/** A post's picture at the posts' height, as wide as its own shape makes
 * it; square until it is loaded. */
function PostPicture(props: {src: string}) {
  const width = signal(PICTURE);
  return (
    <View>
      <Image
        src={props.src}
        accessible={false}
        onLoad={e => {
          const {width: w, height: h} = e.size;
          if (w > 0 && h > 0) width.set(Math.round((PICTURE * w) / h));
        }}
        class="bg-raised rounded-(--radius-thumbnail)"
        style={{height: PICTURE, width: width(), objectFit: 'cover'}}
      />
      <PictureWarmth />
    </View>
  );
}

/** A poll that can be voted in (`_Poll`): a choice is voted for by pressing
 * it, and pressed again to take the vote back. The shares show once YouTube
 * gave them, which it does after a vote. */
function Poll(props: {post: PostSummary}) {
  const choices = () => votedNow(props.post.id, props.post.choices);
  const voted = () => choices().some(c => c.selected);
  return (
    <View style={{gap: space.xs}}>
      <Each of={choices()} key="index">
        {(choice, index) => (
          <Pressable
            look="plain"
            accessibilityLabel={choice().text}
            accessibilityState={{selected: choice().selected}}
            onPress={() => vote(props.post.id, choices(), index())}
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.sm,
              paddingHorizontal: space.md,
              paddingVertical: space.sm,
              overflow: 'hidden',
              borderRadius: Number(token('radius')),
              borderWidth: choice().selected ? 1.5 : 1,
              borderColor: token(choice().selected ? 'primary' : 'border'),
            }}
          >
            <If when={voted() && choice().ratio != null}>
              <View
                accessible={false}
                class="bg-primary/12"
                style={{
                  position: 'absolute',
                  start: 0,
                  top: 0,
                  bottom: 0,
                  width: `${100 * (choice().ratio ?? 0)}%`,
                }}
              />
            </If>
            <Icon
              name={choice().selected ? 'checkCircle' : 'circle'}
              fill={choice().selected}
              size={18}
              tone={choice().selected ? 'primary' : 'muted-foreground'}
            />
            <Text
              class="text-foreground"
              style={{flex: 1, fontSize: type.body}}
            >
              {choice().text}
            </Text>
            <If when={voted() && choice().percent}>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption}}
              >
                {choice().percent}
              </Text>
            </If>
          </Pressable>
        )}
      </Each>
      <If when={props.post.votes}>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {props.post.votes}
        </Text>
      </If>
    </View>
  );
}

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
      class={`bg-panel border rounded-(--radius-lg) ${props.selected ? 'border-primary' : 'border-border'}`}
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
        <Scroll
          horizontal
          scrollbar={false}
          onScroll={sideScrolled}
          style={{height: PICTURE}}
        >
          <View style={{flexDirection: 'row', gap: space.sm}}>
            <Each of={props.post.images}>
              {src => <PostPicture src={src()} />}
            </Each>
          </View>
        </Scroll>
      </If>
      <If when={props.post.choices.length > 0}>
        <Poll post={props.post} />
      </If>
      <Each of={props.post.choices.length > 0 ? [] : props.post.poll}>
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
        <RatingButtons
          id={props.post.id}
          likes={props.post.likes}
          rating={props.post.rating ?? undefined}
        />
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
          // The words do not fit beside likes and comments on a phone.
          iconOnly={windowSize().width < 480}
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
        smoothWheel={smoothWheel()}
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
        loadMoreThreshold={2}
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
  let list: ListRef | undefined;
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
          onPress={() => list?.scrollTo({y: 0, animated: !motionReduced()})}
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
      <Comments id={props.post.id} post listRef={l => (list = l)} />
    </View>
  );
}
