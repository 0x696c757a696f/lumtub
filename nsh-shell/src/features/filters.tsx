import {signal, Text, View} from 'nsh';
import {Input, MenuItem} from 'nsh/base';
import type {VideoSummary} from 'lumtub-native';
import {
  addKeyword,
  block,
  type BlockedChannel,
  blockedChannels,
  blockedKeywords,
  blockTyped,
  isBlocked,
  MAX_KEYWORD,
  removeKeyword,
  unblock,
  unblockName,
} from '../app/filters';
import {tr} from '../app/l10n';
import {say} from '../app/say';
import {Button, Icon, MENU_ITEM, Prompt, space, type} from '../ui';

/** The video menu's "Block this channel", or "Unblock this channel" for
 * one blocked already (lib/ui/video_card.dart `showVideoMenu`). */
export function BlockItem(props: {video: VideoSummary}) {
  const blocked = () => isBlocked(props.video.channelId);
  return (
    <If when={props.video.channelId}>
      <MenuItem
        class={MENU_ITEM}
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
  icon: 'userMinus' | 'funnel';
  title: string;
  detail?: string;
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
        label={tr('Remove')}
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
        <Input
          value={typed()}
          placeholder={tr('Enter keywords (case-insensitive)')}
          accessibilityLabel={tr('Keywords')}
          maxLength={MAX_KEYWORD}
          onChange={e => typed.set(e.value)}
          onSubmit={add}
          class="bg-card border border-input rounded-(--radius) text-foreground placeholder:text-muted-foreground focus:border-ring"
          style={{
            flex: 1,
            height: 32,
            paddingHorizontal: space.sm,
            fontSize: type.body,
          }}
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
