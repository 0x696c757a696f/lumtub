// Subscription groups (lib/ui/pages/library_pages.dart `_GroupChips`, `_ManageGroups`,
// `_GroupChannels`, lib/ui/pages/channel_page.dart `showChannelGroups`):
// the chips over the subscriptions, the dialog that adds, renames, orders
// and removes groups and picks each one's channels, and a channel's own
// ticks.
import {Scroll, signal, Text, View} from 'nsh';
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
  Arrange,
  Button,
  Chips,
  LIST,
  Modal,
  Prompt,
  SearchField,
  SortMenu,
  space,
  TextMenu,
  Tick,
  type,
} from '../ui';

/** The groups in the order chosen for them (`orderedGroups`); by newest
 * video, a channel is placed by its first video in the feed. */
export function orderedGroups(): Group[] {
  return orderGroups(
    groups(),
    groupOrder(),
    groupOrder() === 'recent' ? feedRank() : new Map(),
  );
}

/** The dialog that asks a group's name. */
function GroupName(props: {initial?: string; onDone: (name?: string) => void}) {
  return (
    <Prompt
      title={props.initial ? tr('Rename group') : tr('New group')}
      label={tr('Group name')}
      confirm={tr('Confirm')}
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
        size="sm"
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
      width={420}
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
      <Scroll style={LIST}>
        <Each of={shown()} key={(c: ChannelSummary) => c.id}>
          {channel => (
            <Tick
              label={channel().name || channel().id}
              checked={group()?.channels.includes(channel().id) ?? false}
              onChange={on => setInGroup(props.id, channel().id, on)}
            >
              <Text
                class="text-foreground"
                style={{fontSize: type.body, numberOfLines: 1, flexShrink: 1}}
              >
                {channel().name || channel().id}
              </Text>
            </Tick>
          )}
        </Each>
      </Scroll>
    </Modal>
  );
}

/** Adds, renames, orders and removes the groups and picks each one's
 * channels. */
export function ManageGroups(props: {first?: number; onClose: () => void}) {
  /** What is asked: a new group, or the one renamed. */
  const naming = signal<{id?: number; name: string} | undefined>(undefined);
  const picking = signal<number | undefined>(props.first);
  const arranging = signal(false);
  const all = () => orderedGroups();
  return (
    <Modal
      as="sheet"
      open
      title={tr('Subscription groups')}
      width={420}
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
          <Text class="text-muted-foreground" style={{fontSize: type.body}}>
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
              onArrange={() => arranging.set(true)}
            />
          </View>
        </If>
        <View>
          <Each of={all()} key={(g: Group) => g.id}>
            {group => (
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.xs,
                }}
              >
                <Button
                  label={`${group().name}, ${tr('{0} channels', group().channels.length)}`}
                  icon="folder"
                  variant="ghost"
                  onPress={() => picking.set(group().id)}
                />
                <View style={{flex: 1}} />
                <Button
                  label={tr('Rename')}
                  icon="pencilLine"
                  iconOnly
                  variant="ghost"
                  size="sm"
                  onPress={() =>
                    naming.set({id: group().id, name: group().name})
                  }
                />
                <Button
                  label={tr('Delete group')}
                  icon="trash"
                  iconOnly
                  variant="ghost"
                  size="sm"
                  onPress={() => removeGroup(group().id)}
                />
              </View>
            )}
          </Each>
        </View>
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
      <If when={arranging()}>
        <Arrange
          title={tr('Subscription groups')}
          items={all()}
          keyOf={g => String(g.id)}
          labelOf={g => g.name}
          detailOf={g => tr('{0} channels', g.channels.length)}
          onDone={order => {
            arranging.set(false);
            if (!order) return;
            arrangeGroups(order.map(g => g.id));
            useChoice(groupOrder, GROUP_ORDERS, 'manual');
          }}
        />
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
      width={360}
      onClose={props.onClose}
      actions={
        <Button
          label={tr('Done')}
          variant="ghost"
          onPress={() => dismiss(props.onClose)}
        />
      }
    >
      <Scroll style={{flexShrink: 1, maxHeight: 360}}>
        <Each of={orderedGroups()} key={(g: Group) => g.id}>
          {group => (
            <Tick
              label={group().name}
              checked={group().channels.includes(props.channel.id)}
              onChange={on => setInGroup(group().id, props.channel.id, on)}
            >
              <Text
                class="text-foreground"
                style={{fontSize: type.body, numberOfLines: 1, flexShrink: 1}}
              >
                {group().name}
              </Text>
            </Tick>
          )}
        </Each>
      </Scroll>
      <Button
        label={tr('New group')}
        icon="plus"
        variant="ghost"
        onPress={() => naming.set(true)}
      />
      <If when={naming()}>
        <GroupName
          onDone={name => {
            naming.set(false);
            if (name?.trim()) addGroup(name, [props.channel.id]);
          }}
        />
      </If>
    </Modal>
  );
}
