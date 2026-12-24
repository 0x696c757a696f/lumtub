import {signal, Text, untracked, View} from 'nsh';
import {Filters, type VideoSummary} from 'lumtub-native';
import {
  block,
  type BlockedChannel,
  blockedKeywords,
  blockTyped,
  isBlocked,
  isUnrecommended,
  MAX_KEYWORD,
  useKeywords,
  setRecommend,
  unblock,
  unblockName,
} from '../app/filters';
import {tr} from '../app/l10n';
import {say} from '../app/say';
import {
  Button,
  dismiss,
  Icon,
  MenuItem,
  Modal,
  Prompt,
  space,
  TextInput,
  type,
} from '../ui';
import {PlainRow, SettingRow} from './setting-tiles';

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

/** A blocked channel, with Remove (lib/ui/pages/settings_subpages.dart
 * `openBlockedChannels`). */
export function BlockedRow(props: {channel: BlockedChannel}) {
  const {id, name} = props.channel;
  return (
    <PlainRow
      faint
      leading={<Icon name="userMinus" size={24} tone="muted-foreground" />}
      title={name || id}
      subtitle={id || tr('Blocked by name')}
    >
      <Button
        label={tr('Remove')}
        variant="ghost"
        onPress={() => (id ? unblock(id) : unblockName(name))}
      />
    </PlainRow>
  );
}

/** A channel not recommended, with Recommend again
 * (`openBlockedChannels`). */
export function UnrecommendedRow(props: {channel: BlockedChannel}) {
  const {id, name} = props.channel;
  return (
    <PlainRow
      faint
      leading={<Icon name="thumbsDown" size={24} tone="muted-foreground" />}
      title={name || id}
      subtitle={id}
    >
      <Button
        label={tr('Recommend again')}
        variant="ghost"
        onPress={() => setRecommend(id, name, true)}
      />
    </PlainRow>
  );
}

/** A keyword in the dialog: as it is kept, and as it is being typed. */
interface Word {
  id: number;
  kept: string;
  typed: string;
}

/** The title keywords, in a dialog: one typed in and added, and each kept
 * one edited in its place or deleted; nothing counts before Save
 * (`ListEditorDialog`). */
export function KeywordRow() {
  const open = signal(false);
  return (
    <>
      <SettingRow
        icon="funnelSimple"
        title={tr('Title keyword filter')}
        subtitle={
          blockedKeywords().length === 0
            ? tr('Tap to add')
            : tr('{0} keywords', blockedKeywords().length)
        }
        onPress={() => open.set(true)}
      />
      <If when={open()}>
        <KeywordDialog onDone={() => open.set(false)} />
      </If>
    </>
  );
}

function KeywordDialog(props: {onDone: () => void}) {
  let last = 0;
  const word = (kept: string): Word => ({id: last++, kept, typed: kept});
  const words = signal<Word[]>(untracked(blockedKeywords).map(word));
  const typed = signal('');
  /** [text] as it is kept beside the [others]; none, and said, when they
   * have it already. */
  const fitting = (others: Word[], text: string): string | undefined => {
    const list = Filters.addKeyword(
      others.map(w => w.kept),
      text,
    );
    if (!list) say(tr('This {0} already exists', tr('Keywords')));
    return list?.[list.length - 1];
  };
  const change = (id: number, to: Partial<Word>) =>
    words.set(words().map(w => (w.id === id ? {...w, ...to} : w)));
  const add = (): boolean => {
    if (!typed().trim()) return true;
    const kept = fitting(words(), typed());
    if (kept === undefined) return false;
    words.set([...words(), word(kept)]);
    typed.set('');
    return true;
  };
  /** Takes what was typed over the word [id]; an empty one stays as it
   * was. */
  const commit = (id: number): boolean => {
    const one = words().find(w => w.id === id);
    if (!one || one.typed.trim() === one.kept) return true;
    if (!one.typed.trim()) {
      change(id, {typed: one.kept});
      return true;
    }
    const others = words().filter(w => w.id !== id);
    const kept = fitting(others, one.typed);
    if (kept === undefined) return false;
    change(id, {kept, typed: kept});
    return true;
  };
  const save = () => {
    if (!words().every(w => commit(w.id)) || !add()) return;
    const kept = words().map(w => w.kept);
    dismiss(() => (props.onDone(), useKeywords(kept)));
  };
  return (
    <Modal
      open
      title={tr('Title keyword filter')}
      width={468}
      onClose={props.onDone}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(props.onDone)}
          />
          <Button label={tr('Save')} variant="primary" onPress={save} />
        </>
      }
    >
      <View style={{flexDirection: 'row', alignItems: 'center'}}>
        <TextInput
          value={typed()}
          placeholder={tr('Enter keywords (case-insensitive)')}
          accessibilityLabel={tr('Keywords')}
          maxLength={MAX_KEYWORD}
          autoFocus
          onChange={e => typed.set(e.value)}
          onSubmit={() => void add()}
          style={{flex: 1}}
        />
        <Button
          label={tr('Add')}
          icon="plusCircle"
          iconOnly
          variant="ghost"
          onPress={() => void add()}
        />
      </View>
      <If when={words().length === 0}>
        <Text
          class="text-muted-foreground"
          style={{
            fontSize: type.body,
            paddingVertical: space.lg,
            textAlign: 'center',
          }}
        >
          {tr('No {0} yet', tr('Keywords'))}
        </Text>
      </If>
      <Each of={words()} key={w => w.id}>
        {w => (
          <View
            class="bg-panel border border-border rounded-(--radius)"
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              paddingStart: space.md,
              paddingEnd: space.xs,
            }}
          >
            <TextInput
              look="bare"
              value={w().typed}
              accessibilityLabel={w().kept}
              maxLength={MAX_KEYWORD}
              onChange={e => change(w().id, {typed: e.value})}
              onSubmit={() => void commit(w().id)}
              onBlur={() => void commit(w().id)}
              style={{flex: 1}}
            />
            <Button
              label={tr('Delete')}
              accessibilityLabel={`${tr('Delete')}: ${w().kept}`}
              icon="trash"
              iconOnly
              variant="ghost"
              onPress={() => words.set(words().filter(o => o.id !== w().id))}
            />
          </View>
        )}
      </Each>
    </Modal>
  );
}
