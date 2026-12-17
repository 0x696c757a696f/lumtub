import {signal, Text, View} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {
  addKeyword,
  block,
  type BlockedChannel,
  blockedChannels,
  blockedKeywords,
  blockTyped,
  isBlocked,
  isUnrecommended,
  MAX_KEYWORD,
  removeKeyword,
  setRecommend,
  unrecommendedChannels,
  unblock,
  unblockName,
} from '../app/filters';
import {tr} from '../app/l10n';
import {say} from '../app/say';
import {Button, Icon, MenuItem, Prompt, space, TextInput, type} from '../ui';

/** "Don't recommend this channel", or "Recommend this channel again"
 * (`showVideoMenu`); also in the channel menus. */
export function RecommendItem(props: {id: string; name: string}) {
  const unrecommended = () => isUnrecommended(props.id);
  return (
    <MenuItem
      onSelect={() => setRecommend(props.id, props.name, unrecommended())}
    >
      <Icon name={unrecommended() ? 'thumbsUp' : 'thumbsDown'} size={16} />
      <Text style={{fontSize: type.body}}>
        {unrecommended()
          ? tr('Recommend this channel again')
          : tr("Don't recommend this channel")}
      </Text>
    </MenuItem>
  );
}

/** The video menu's "Block this channel", or "Unblock this channel" for
 * one blocked already (lib/ui/video_card.dart `showVideoMenu`). */
export function BlockItem(props: {video: VideoSummary}) {
  const blocked = () => isBlocked(props.video.channelId);
  return (
    <If when={props.video.channelId}>
      <RecommendItem id={props.video.channelId} name={props.video.channel} />
      <MenuItem
        onSelect={() =>
          blocked()
            ? unblock(props.video.channelId)
            : block(props.video.channelId, props.video.channel)
        }
      >
        <Icon name="prohibit" size={16} />
        <Text style={{fontSize: type.body}}>
          {blocked() ? tr('Unblock this channel') : tr('Block this channel')}
        </Text>
      </MenuItem>
    </If>
  );
}

/** One kept entry with a Remove button, under its setting. */
function Kept(props: {
  icon: 'userMinus' | 'funnel' | 'thumbsDown';
  title: string;
  detail?: string;
  removeLabel?: string;
  onRemove: () => void;
}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.md,
        paddingLeft: 64,
        paddingRight: space.lg,
        minHeight: 40,
      }}
    >
      <Icon name={props.icon} size={16} tone="muted-foreground" />
      <View style={{flex: 1}}>
        <Text
          class="text-foreground"
          style={{fontSize: type.body, numberOfLines: 1}}
        >
          {props.title}
        </Text>
        <If when={props.detail}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption, numberOfLines: 1}}
          >
            {props.detail}
          </Text>
        </If>
      </View>
      <Button
        label={props.removeLabel ?? tr('Remove')}
        variant="ghost"
        size="sm"
        onPress={props.onRemove}
      />
    </View>
  );
}

/** The Add button of the blocked channels: it asks for a channel's link or
 * name (`openBlockedChannels`). */
export function AddBlocked() {
  const asking = signal(false);
  return (
    <>
      <Button
        label={tr('Add')}
        icon="plus"
        variant="ghost"
        onPress={() => asking.set(true)}
      />
      <If when={asking()}>
        <Prompt
          title={tr('Blocked channels')}
          label={tr('Channel link or full name')}
          confirm={tr('Block')}
          help={() =>
            tr(
              'A link with a channel ID starting with UC blocks by ID; anything else blocks the channel with exactly that name',
            )
          }
          onDone={text => {
            asking.set(false);
            const blocked = text === undefined ? undefined : blockTyped(text);
            if (blocked) say(tr('Blocked “{0}”', blocked));
          }}
        />
      </If>
    </>
  );
}

/** The blocked channels, each with Remove (lib/ui/pages/settings_subpages.dart
 * `openBlockedChannels`). */
export function BlockedChannelList() {
  return (
    <Each of={blockedChannels()} key={(c: BlockedChannel) => c.id}>
      {channel => (
        <Kept
          icon="userMinus"
          title={channel().name || channel().id}
          detail={channel().id || tr('Blocked by name')}
          onRemove={() =>
            channel().id ? unblock(channel().id) : unblockName(channel().name)
          }
        />
      )}
    </Each>
  );
}

/** The channels not recommended, each with Recommend again
 * (`openBlockedChannels`). */
export function UnrecommendedList() {
  return (
    <>
      <Text
        class="text-muted-foreground"
        style={{
          fontSize: type.caption,
          paddingLeft: 64,
          paddingRight: space.lg,
        }}
      >
        {unrecommendedChannels().length === 0
          ? tr(
              "None yet. Choose “Don't recommend this channel” on a video card, channel page or the watch page.",
            )
          : tr(
              'Channels not recommended stay out of the home feed, Explore and related videos, but still show in searches and follows.',
            )}
      </Text>
      <Each of={unrecommendedChannels()} key={(c: BlockedChannel) => c.id}>
        {channel => (
          <Kept
            icon="thumbsDown"
            title={channel().name || channel().id}
            detail={channel().id}
            removeLabel={tr('Recommend again')}
            onRemove={() => setRecommend(channel().id, channel().name, true)}
          />
        )}
      </Each>
    </>
  );
}

/** The title keywords: one typed in and added, the kept ones each with
 * Remove (`ListEditorDialog`). */
export function KeywordEditor() {
  const typed = signal('');
  const add = () => {
    if (addKeyword(typed())) typed.set('');
  };
  return (
    <View>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.sm,
          paddingLeft: 64,
          paddingRight: space.lg,
          paddingBottom: space.sm,
        }}
      >
        <TextInput
          value={typed()}
          placeholder={tr('Enter keywords (case-insensitive)')}
          accessibilityLabel={tr('Keywords')}
          maxLength={MAX_KEYWORD}
          onChange={e => typed.set(e.value)}
          onSubmit={add}
          style={{flex: 1}}
        />
        <Button label={tr('Add')} onPress={add} />
      </View>
      <Each of={blockedKeywords()} key={(k: string) => k}>
        {word => (
          <Kept
            icon="funnel"
            title={word()}
            onRemove={() => removeKeyword(word())}
          />
        )}
      </Each>
    </View>
  );
}
