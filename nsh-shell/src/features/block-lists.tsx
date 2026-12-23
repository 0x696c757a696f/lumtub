// The block lists' pages (lib/ui/pages/settings_subpages.dart
// `_openBlockList` and `_openGroupEntries`): a list's switch and its groups,
// and a group's entries on a page of its own with Tick all and Untick all in
// the heading.
import {computed, List, openUrl, Text, View} from 'nsh';
import {type BlockEntry, type BlockGroup, BlockLists} from 'lumtub-native';
import {
  allowedEntries,
  blockChoices,
  blockGroups,
  blockStateMedia,
  useEntries,
  useFilterSwitch,
  useGroup,
} from '../app/filters';
import {language, tr} from '../app/l10n';
import {navigate} from '../app/nav';
import {Button, Icon, OnOff, Pressable, space, Tick, type} from '../ui';
import {PageHeading, PageTip, SettingRow, SwitchRow} from './settings';

export const blockListTitle = (media: boolean) =>
  media
    ? tr('Block state propaganda media')
    : tr('Block controversial religious groups');

const listOf = (media: boolean): BlockGroup[] => (
  blockChoices(),
  BlockLists.groups(media ? 'state-media' : 'religion', language())
);

export const blockGroupTitle = (media: boolean, id: string) =>
  listOf(media).find(g => g.id === id)?.label ?? '';

const masterOf = (media: boolean) =>
  media ? blockStateMedia() : blockGroups();

/** The list's switch, and each group ticked or not; a group opens its
 * entries. */
export function BlockListPage(props: {media: boolean}) {
  const groups = computed(() => listOf(props.media));
  const allowed = computed(() => new Set(allowedEntries()));
  const master = () => masterOf(props.media);
  return (
    <View style={{paddingBottom: space.md}}>
      <SwitchRow
        icon={props.media ? 'megaphone' : 'prohibit'}
        title={blockListTitle(props.media)}
        subtitle={
          props.media
            ? `${tr('Channels and videos of the government propaganda outlets below are hidden from recommendations, Explore, related videos and search')}. ${tr('Only the channel name counts, so videos from other channels that repost or report on them still show. Editorially independent public broadcasters such as the BBC, NHK and PBS are not included. Searching for the exact channel name (case-sensitive) still finds them.')}`
            : `${tr("Channels and videos of the groups below are left out of recommendations, Explore, related videos and search; other channels' reports about them, and searches for their names, are not affected")}. ${tr("Searching for a channel's exact name (letter case included; not one character more or less) still finds that channel and its videos. Followed channels still show in subscriptions.")}`
        }
        checked={master()}
        onChange={on =>
          useFilterSwitch(props.media ? blockStateMedia : blockGroups, on)
        }
      />
      <PageTip
        text={
          props.media
            ? tr(
                'The list stays on this computer. Add any channel it misses under Privacy › Blocked channels.',
              )
            : tr(
                'Tap a group to see its whole list and untick entries one by one. Only channel names, @handles and channel IDs are matched, never titles or descriptions, and the list stays on this computer. To block more, use Home & search › Title keyword filter, or Privacy › Blocked channels.',
              )
        }
      />
      <PageHeading text={tr('Groups to block')} />
      <Each of={groups()} key={(g: BlockGroup) => g.id}>
        {group => <GroupRow group={group()} media={props.media} />}
      </Each>
      <PageTip
        text={tr(
          'A channel is blocked when its name is one of these or starts with one, followed by a space or sign.',
        )}
      />
      <SettingRow
        icon="arrowSquareOut"
        title={tr('Suggest a channel or report a mistake')}
        subtitle={tr(
          'The lists are public on GitHub, and anyone can add to them. Every entry needs a public source',
        )}
        onPress={() =>
          void openUrl(
            'https://github.com/0x696c757a696f/lumtub/issues/new?template=block_list.yml',
          )
        }
      />
    </View>
  );

  /** A group: its box, what it holds, and the way to its entries. */
  function GroupRow(row: {group: BlockGroup; media: boolean}) {
    const detail = () => {
      const entries = row.group.entries;
      const unticked = entries.filter(e => allowed().has(e.key)).length;
      const parts = [
        tr('{0} entries', entries.length),
        ...(unticked > 0 ? [tr('{0} unticked', unticked)] : []),
        ...(row.group.notByDefault ? [tr('Not blocked by default')] : []),
        entries
          .slice(0, 4)
          .map(e => e.forms[0] ?? '')
          .join(tr(', ')),
      ].join(' · ');
      return row.group.note ? `${tr(row.group.note)}\n${parts}` : parts;
    };
    return (
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          paddingLeft: space.sm,
          opacity: master() ? 1 : 0.38,
        }}
      >
        <Tick
          checked={row.group.on}
          label={row.group.label}
          disabled={!master()}
          onChange={on => useGroup(row.group.id, on, row.media)}
        />
        <View style={{flex: 1}}>
          <Pressable
            look="band"
            accessibilityLabel={row.group.label}
            disabled={!master()}
            onPress={() =>
              navigate({
                name: 'settings',
                category: 'filters',
                sub: row.media ? 'mediaGroup' : 'group',
                group: row.group.id,
              })
            }
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.lg,
              paddingLeft: space.sm,
              paddingRight: space.lg,
              paddingVertical: space.sm,
            }}
          >
            <View style={{flex: 1, gap: 2}}>
              <Text class="text-foreground" style={{fontSize: type.body}}>
                {row.group.label}
              </Text>
              <Text
                class="text-muted-foreground"
                style={{
                  fontSize: type.caption,
                  numberOfLines: row.group.note ? 3 : 1,
                }}
              >
                {detail()}
              </Text>
            </View>
            <Icon name="caretRight" size={20} tone="muted-foreground" />
          </Pressable>
        </View>
      </View>
    );
  }
}

/** Tick all and Untick all, in a group page's heading. */
export function BlockGroupActions(props: {media: boolean; id: string}) {
  const set = (checked: boolean) => {
    const group = listOf(props.media).find(g => g.id === props.id);
    if (group)
      useEntries(
        group.entries.map(e => e.key),
        checked,
      );
  };
  return (
    <>
      <Button
        label={tr('Tick all')}
        variant="ghost"
        onPress={() => set(true)}
      />
      <Button
        label={tr('Untick all')}
        variant="ghost"
        onPress={() => set(false)}
      />
    </>
  );
}

const KINDS = [
  ['channel', 'Channel names'],
  ['exact', 'Whole channel name'],
  ['handle', '@handles'],
  ['id', 'Channel ids'],
] as const;

/** A row of a group's page. */
type GroupItem =
  | {key: string; kind: 'switch'}
  | {key: string; kind: 'heading'; name: string; count: number}
  | {key: string; kind: 'entry'; entry: BlockEntry}
  | {key: string; kind: 'tip'};

/** One group: its switch, then its entries by how they are matched. Only
 * the rows on screen are built. */
export function BlockGroupPage(props: {media: boolean; id: string}) {
  const group = computed(() =>
    listOf(props.media).find(g => g.id === props.id),
  );
  const allowed = computed(() => new Set(allowedEntries()));
  const items = computed((): GroupItem[] => [
    {key: 'switch', kind: 'switch'},
    ...KINDS.flatMap(([kind, name]): GroupItem[] => {
      const entries = group()?.entries.filter(e => e.kind === kind) ?? [];
      if (entries.length === 0) return [];
      return [
        {key: `kind ${kind}`, kind: 'heading', name, count: entries.length},
        ...entries.map(
          (entry): GroupItem => ({key: entry.key, kind: 'entry', entry}),
        ),
      ];
    }),
    {key: 'tip', kind: 'tip'},
  ]);
  const on = () => group()?.on ?? false;

  const switchRow = () => (
    <SettingRow
      icon="prohibit"
      leading={<View />}
      title={tr('Block this group')}
      subtitle={
        props.media
          ? tr('Needs "Block state propaganda media" on')
          : tr('Needs "Block controversial religious groups" on')
      }
    >
      <OnOff
        label={tr('Block this group')}
        checked={on()}
        onChange={next => useGroup(props.id, next, props.media)}
      />
    </SettingRow>
  );
  const entryRow = (entry: BlockEntry) => (
    <View style={{paddingHorizontal: space.sm}}>
      <Tick
        trailing
        checked={!allowed().has(entry.key)}
        label={entry.forms[0] ?? ''}
        disabled={!(on() && masterOf(props.media))}
        onChange={next => useEntries([entry.key], next)}
      >
        <View style={{flex: 1}}>
          <Text class="text-foreground" style={{fontSize: type.body}}>
            {entry.forms[0] ?? ''}
          </Text>
          <If when={entry.forms.length > 1}>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption}}
            >
              {entry.forms.slice(1).join(tr(', '))}
            </Text>
          </If>
        </View>
      </Tick>
    </View>
  );
  const row = (item: GroupItem) => {
    switch (item.kind) {
      case 'switch':
        return switchRow();
      case 'heading':
        return <PageHeading text={`${tr(item.name)} · ${item.count}`} />;
      case 'entry':
        return entryRow(item.entry);
      case 'tip':
        return (
          <PageTip
            text={tr(
              '"Words in titles and channel names" block wherever they appear in a title or channel name; "Channel names" only count the channel name, which must be the name or start with it; @handles and channel ids must match exactly.',
            )}
          />
        );
    }
  };
  return (
    <List
      each={items()}
      keyExtractor={i => i.key}
      style={{flex: 1}}
      contentClass="pb-4"
    >
      {item => row(item())}
    </List>
  );
}
