// Subscription groups (lib/ui/pages/library_pages.dart `_GroupChips`, `_ManageGroups`,
// `_GroupChannels`, lib/ui/pages/channel_page.dart `showChannelGroups`):
// the chips over the subscriptions, the dialog that adds, renames, orders
// and removes groups and picks each one's channels, and a channel's own
// ticks.
import {List, Scroll, signal, Text, View} from 'nsh';
import type {ChannelSummary} from 'lumtub-native';
import {DURATIONS} from '../app/durations';
import {feedRank} from '../app/feed';
import {follows} from '../app/follows';
import {
  addGroup,
  arrangeGroups,
  type Group,
  groups,
  removeGroup,
  renameGroup,
  setInGroup,
} from '../app/groups';
import {orderGroups} from '../app/list-order';
import {tr} from '../app/l10n';
import {
  CHANNEL_ORDERS,
  channelOrder,
  feedLength,
  GROUP_ORDERS,
  groupOrder,
  useChoice,
  useFeedLength,
} from '../app/preferences';
import {
  dismiss,
  Button,
  Chips,
  Icon,
  LIST,
  Modal,
  Prompt,
  ReorderList,
  SearchField,
  smoothWheel,
  SortMenu,
  space,
  TextMenu,
  type,
} from '../ui';
import {PlainRow, PlainTick} from './setting-tiles';

/** The groups in the order chosen for them (`orderedGroups`); by newest
 * video, a channel is placed by its first video in the feed. */
export function orderedGroups(): Group[] {
  return orderGroups(
    groups(),
    groupOrder(),
    groupOrder() === 'recent' ? feedRank() : new Map(),
  );
}

/** No room round a row but its own height's. */
const BARE = {start: 0, end: 0, y: 0};
/** How tall a group's row is: its name over how many channels it has. */
const GROUP_ROW = 72;

/** The dialog that asks a group's name. */
function GroupName(props: {initial?: string; onDone: (name?: string) => void}) {
  return (
    <Prompt
      title={props.initial ? tr('Rename group') : tr('New group')}
      label={tr('Group name')}
      labelled
      confirm={tr('Confirm')}
      plain
      initial={props.initial}
      onDone={props.onDone}
    />
  );
}

/** All and each group as chips, with the button that manages them. */
export function GroupChips(props: {
  selected: number | undefined;
  onSelect: (id: number | undefined) => void;
  onManage: () => void;
}) {
  const all = () => orderedGroups();
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        alignItems: 'center',
        gap: space.sm,
      }}
    >
      <If when={all().length > 0}>
        <Chips
          items={[undefined, ...all()]}
          label={g => (g ? `${g.name} · ${g.channels.length}` : tr('All'))}
          selected={g => g?.id === props.selected}
          onPick={g =>
            props.onSelect(g?.id === props.selected ? undefined : g?.id)
          }
        />
      </If>
      <Button
        label={all().length === 0 ? tr('New group') : tr('Manage groups')}
        icon={all().length === 0 ? 'folderPlus' : 'pencilSimple'}
        variant="ghost"
        onPress={props.onManage}
      />
      <TextMenu
        label={tr('Channel order')}
        icon="sortAscending"
        plain
        items={CHANNEL_ORDERS.map(o => ({value: o.id, title: tr(o.name)}))}
        value={channelOrder()}
        onChange={order => useChoice(channelOrder, CHANNEL_ORDERS, order)}
      />
      <TextMenu
        label={tr('Duration')}
        icon="timer"
        items={DURATIONS.map(d => ({value: d.value, title: tr(d.label)}))}
        value={feedLength()}
        onChange={useFeedLength}
      />
    </View>
  );
}

/** The followed channels with a tick for those in group [props.id]. */
function GroupChannels(props: {id: number; onClose: () => void}) {
  const filter = signal('');
  const group = () => groups().find(g => g.id === props.id);
  const shown = () =>
    follows().filter(c =>
      c.name.toLowerCase().includes(filter().trim().toLowerCase()),
    );
  return (
    <Modal
      as="sheet"
      open
      title={tr('Channels in “{0}”', group()?.name ?? '')}
      width={468}
      filled
      onClose={props.onClose}
      actions={
        <Button
          label={tr('Done')}
          variant="ghost"
          onPress={() => dismiss(props.onClose)}
        />
      }
    >
      <SearchField
        value={filter()}
        placeholder={tr('Filter channels')}
        onChange={filter.set}
      />
      {/* Only the rows on screen are built: imports bring thousands. */}
      <List
        smoothWheel={smoothWheel()}
        each={shown()}
        keyExtractor={(c: ChannelSummary) => c.id}
        estimatedItemSize={48}
        style={{...LIST, marginTop: space.sm}}
      >
        {channel => (
          <PlainTick
            look="dense"
            pad={BARE}
            title={channel().name || channel().id}
            checked={group()?.channels.includes(channel().id) ?? false}
            onChange={on => setInGroup(props.id, channel().id, on)}
          />
        )}
      </List>
    </Modal>
  );
}

/** Adds, renames, orders and removes the groups and picks each one's
 * channels. */
export function ManageGroups(props: {first?: number; onClose: () => void}) {
  /** What is asked: a new group, or the one renamed. */
  const naming = signal<{id?: number; name: string} | undefined>(undefined);
  const picking = signal<number | undefined>(props.first);
  const all = () => orderedGroups();
  const move = (from: number, to: number) => {
    const ids = all().map(g => g.id);
    ids.splice(to, 0, ...ids.splice(from, 1));
    arrangeGroups(ids);
    useChoice(groupOrder, GROUP_ORDERS, 'manual');
  };
  return (
    <Modal
      as="sheet"
      open
      title={tr('Subscription groups')}
      width={468}
      filled
      onClose={props.onClose}
      actions={
        <>
          <Button
            label={tr('New group')}
            icon="plus"
            variant="ghost"
            onPress={() => naming.set({name: ''})}
          />
          <Button
            label={tr('Done')}
            variant="ghost"
            onPress={() => dismiss(props.onClose)}
          />
        </>
      }
    >
      <If
        when={all().length > 0}
        else={
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, lineHeight: 21}}
          >
            {tr(
              "Sort the channels you follow into groups, such as “Learning” or “Music”, and see one group's new videos at a time on the Subscriptions page.",
            )}
          </Text>
        }
      >
        <If when={all().length > 1}>
          <View style={{flexDirection: 'row'}}>
            <SortMenu
              label={tr('Group order')}
              orders={GROUP_ORDERS}
              value={groupOrder()}
              onChange={order => useChoice(groupOrder, GROUP_ORDERS, order)}
            />
          </View>
        </If>
        <ReorderList
          items={all()}
          keyOf={g => String(g.id)}
          labelOf={g => g.name}
          rowHeight={GROUP_ROW}
          alone="folder"
          onMove={move}
          row={group => (
            <>
              <View style={{flex: 1}}>
                <PlainRow
                  look="loose"
                  pad={BARE}
                  title={group().name}
                  subtitle={tr('{0} channels', group().channels.length)}
                  onPress={() => picking.set(group().id)}
                />
              </View>
              <Button
                label={tr('Rename')}
                icon="pencilLine"
                iconOnly
                variant="ghost"
                onPress={() => naming.set({id: group().id, name: group().name})}
              />
              <Button
                label={tr('Delete group')}
                icon="trash"
                iconOnly
                variant="ghost"
                onPress={() => removeGroup(group().id)}
              />
            </>
          )}
        />
      </If>
      <If when={naming()}>
        {ask => (
          <GroupName
            initial={ask().name || undefined}
            onDone={name => {
              const id = ask().id;
              naming.set(undefined);
              if (name === undefined || !name.trim()) return;
              if (id === undefined) picking.set(addGroup(name)?.id);
              else renameGroup(id, name);
            }}
          />
        )}
      </If>
      <If when={picking() !== undefined}>
        <GroupChannels id={picking()!} onClose={() => picking.set(undefined)} />
      </If>
    </Modal>
  );
}

/** Ticks for the groups [props.channel] is in, and a new group. */
export function ChannelGroups(props: {
  channel: ChannelSummary;
  onClose: () => void;
}) {
  const naming = signal(false);
  return (
    <Modal
      open
      title={tr('Subscription groups')}
      width={408}
      filled
      onClose={props.onClose}
      actions={
        <Button
          label={tr('Done')}
          variant="ghost"
          onPress={() => dismiss(props.onClose)}
        />
      }
    >
      <Scroll smoothWheel={smoothWheel()} style={{flexShrink: 1}}>
        <Each of={orderedGroups()} key={(g: Group) => g.id}>
          {group => (
            <PlainTick
              look="dense"
              pad={BARE}
              title={group().name}
              checked={group().channels.includes(props.channel.id)}
              onChange={on => setInGroup(group().id, props.channel.id, on)}
            />
          )}
        </Each>
      </Scroll>
      <PlainRow
        look="dense"
        pad={BARE}
        leading={<Icon name="plus" size={24} tone="muted-foreground" />}
        title={tr('New group')}
        onPress={() => naming.set(true)}
      />
      <If when={naming()}>
        <Prompt
          title={tr('New group')}
          label={tr('Group name')}
          confirm={tr('Confirm')}
          onDone={name => {
            naming.set(false);
            if (name?.trim()) addGroup(name, [props.channel.id]);
          }}
        />
      </If>
    </Modal>
  );
}
