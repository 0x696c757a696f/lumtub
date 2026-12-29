// The block lists' pages (lib/ui/pages/settings_subpages.dart
// `_openBlockList` and `_openGroupEntries`): a list's switch and its groups,
// and a group's entries on a page of its own with Tick all and Untick all in
// the heading.
import {computed, openUrl, untracked, View} from 'nsh';
import {type BlockGroup, BlockLists} from 'lumtub-native';
import {
  allowedEntries,
  blockChoices,
  blockGroups,
  blockStateMedia,
  useEntries,
  useFilterSwitch,
  useGroup,
} from '../app/filters';
import {language, rtl, tr} from '../app/l10n';
import {navigate} from '../app/nav';
import {Button, Icon, Tick} from '../ui';
import {type Entry, headerEntry, LongRows, tipEntry} from './setting-section';
import {PlainRow, PlainSwitch, PlainTick} from './setting-tiles';

export const blockListTitle = (media: boolean) =>
  media
    ? tr('Block state propaganda media')
    : tr('Block controversial religious groups');

/** The groups of a list by id, read once for all the rows that show them. */
const groupsIn = (list: string) =>
  computed(() => {
    blockChoices();
    return new Map(
      BlockLists.groups(list, language()).map(group => [group.id, group]),
    );
  });
const religion = groupsIn('religion');
const stateMedia = groupsIn('state-media');
const listOf = (media: boolean) => (media ? stateMedia() : religion());

const groupOf = (media: boolean, id: string): BlockGroup | undefined =>
  listOf(media).get(id);

/** The entries unticked in any list. */
const allowed = computed(() => new Set(allowedEntries()));

export const blockGroupTitle = (media: boolean, id: string) =>
  tr(groupOf(media, id)?.label ?? '');

const masterOf = (media: boolean) =>
  media ? blockStateMedia() : blockGroups();

/** The list's switch, and each group ticked or not; a group opens its
 * entries. */
export function blockListEntries(media: boolean): Entry[] {
  return [
    {
      title: blockListTitle(media),
      row: () => (
        <PlainSwitch
          leading={
            <Icon
              name={media ? 'megaphone' : 'prohibit'}
              fill={!media}
              size={24}
              tone="muted-foreground"
            />
          }
          title={blockListTitle(media)}
          subtitle={
            media
              ? `${tr('Channels and videos of the government propaganda outlets below are hidden from recommendations, Explore, related videos and search')}. ${tr('Only the channel name counts, so videos from other channels that repost or report on them still show. Editorially independent public broadcasters such as the BBC, NHK and PBS are not included. Searching for the exact channel name (case-sensitive) still finds them.')}`
              : `${tr("Channels and videos of the groups below are left out of recommendations, Explore, related videos and search; other channels' reports about them, and searches for their names, are not affected")}. ${tr("Searching for a channel's exact name (letter case included; not one character more or less) still finds that channel and its videos. Followed channels still show in subscriptions.")}`
          }
          checked={masterOf(media)}
          onChange={on =>
            useFilterSwitch(media ? blockStateMedia : blockGroups, on)
          }
        />
      ),
    },
    tipEntry(() =>
      media
        ? tr(
            'The list stays on this computer. Add any channel it misses under Privacy › Blocked channels.',
          )
        : tr(
            'Tap a group to see its whole list and untick entries one by one. Only channel names, @handles and channel IDs are matched, never titles or descriptions, and the list stays on this computer. To block more, use Home & search › Title keyword filter, or Privacy › Blocked channels.',
          ),
    ),
    headerEntry(tr('Groups to block')),
    ...[...listOf(media).values()].map(group => ({
      title: tr(group.label),
      id: group.id,
      row: () => <GroupRow id={group.id} media={media} />,
    })),
    tipEntry(() =>
      tr(
        'A channel is blocked when its name is one of these or starts with one, followed by a space or sign.',
      ),
    ),
    {
      title: tr('Suggest a channel or report a mistake'),
      row: () => (
        <PlainRow
          leading={
            <Icon name="arrowSquareOut" size={24} tone="muted-foreground" />
          }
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
      ),
    },
  ];
}

/** A group: its box, what it holds, and the way to its entries. */
function GroupRow(props: {id: string; media: boolean}) {
  const group = computed(() => groupOf(props.media, props.id));
  const master = () => masterOf(props.media);
  const detail = ({entries, notByDefault}: BlockGroup) => {
    const unticked = entries.filter(e => allowed().has(e.key)).length;
    return [
      tr('{0} entries', entries.length),
      ...(unticked > 0 ? [tr('{0} unticked', unticked)] : []),
      ...(notByDefault ? [tr('Not blocked by default')] : []),
      entries
        .slice(0, 4)
        .map(e => e.forms[0] ?? '')
        .join(tr(', ')),
    ].join(' · ');
  };
  return (
    <If when={group()}>
      {group => (
        <View style={{flexDirection: 'row', alignItems: 'center'}}>
          <View style={{paddingStart: 19, paddingEnd: 3}}>
            <Tick
              checked={group().on}
              label={tr(group().label)}
              disabled={!master()}
              onChange={on => useGroup(props.id, on, props.media)}
            />
          </View>
          <View style={{flex: 1}}>
            <PlainRow
              look="dense"
              title={tr(group().label)}
              subtitle={[
                ...(group().note ? [tr(group().note ?? '')] : []),
                detail(group()),
              ].join('\n')}
              lines={group().note ? 3 : 1}
              disabled={!master()}
              onPress={() =>
                navigate({
                  name: 'settings',
                  category: 'filters',
                  sub: props.media ? 'mediaGroup' : 'group',
                  group: props.id,
                })
              }
            >
              <View style={{opacity: master() ? 1 : 0.38}}>
                <Icon
                  name={rtl() ? 'caretLeft' : 'caretRight'}
                  size={24}
                  tone="muted-foreground"
                />
              </View>
            </PlainRow>
          </View>
        </View>
      )}
    </If>
  );
}

/** Tick all and Untick all, in a group page's heading. */
export function BlockGroupActions(props: {media: boolean; id: string}) {
  const set = (checked: boolean) => {
    const group = groupOf(props.media, props.id);
    if (group)
      useEntries(
        group.entries.map(e => e.key),
        checked,
      );
  };
  return (
    <>
      <Button label={tr('Tick all')} variant="bar" onPress={() => set(true)} />
      <Button
        label={tr('Untick all')}
        variant="bar"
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

/** One group: its switch, then its entries by how they are matched. */
export function BlockGroupPage(props: {media: boolean; id: string}) {
  const {media, id} = props;
  const on = computed(() => groupOf(media, id)?.on ?? false);
  // Which entries a group has stays as it is; only the ticks change.
  const held = untracked(() => groupOf(media, id)?.entries) ?? [];
  const entries: Entry[] = [
    {
      title: tr('Block this group'),
      row: () => (
        <PlainSwitch
          title={tr('Block this group')}
          subtitle={
            media
              ? tr('Needs "Block state propaganda media" on')
              : tr('Needs "Block controversial religious groups" on')
          }
          checked={on()}
          onChange={next => useGroup(id, next, media)}
        />
      ),
    },
    ...KINDS.flatMap(([kind, name]): Entry[] => {
      const found = held.filter(entry => entry.kind === kind);
      if (found.length === 0) return [];
      return [
        headerEntry(`${tr(name)} · ${found.length}`),
        ...found.map(entry => ({
          title: '',
          id: entry.key,
          row: () => (
            <PlainTick
              look="dense"
              title={entry.forms[0] ?? ''}
              subtitle={entry.forms.slice(1).join(tr(', '))}
              checked={!allowed().has(entry.key)}
              disabled={!(on() && masterOf(media))}
              onChange={ticked => useEntries([entry.key], ticked)}
            />
          ),
        })),
      ];
    }),
    tipEntry(() =>
      tr(
        '"Words in titles and channel names" block wherever they appear in a title or channel name; "Channel names" only count the channel name, which must be the name or start with it; @handles and channel ids must match exactly.',
      ),
    ),
  ];
  return <LongRows entries={entries} />;
}
