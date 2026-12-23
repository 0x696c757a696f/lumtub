import {
  computed,
  Image,
  List,
  openUrl,
  resource,
  signal,
  Text,
  View,
} from 'nsh';
import {scrollKeys} from '../app/page-scroll';
import {Account, type VideoSummary} from 'lumtub-native';
import {account} from '../app/account';
import {isPhone} from '../app/form';
import {formatAgo} from '../app/ago';
import {thumbnailFor, titleFor} from '../app/dearrow';
import {forget, forgetAll, history, HISTORY_LIMIT} from '../app/history';
import {tr, trMessage} from '../app/l10n';
import {navigate} from '../app/nav';
import {say} from '../app/say';
import {
  AlertDialog,
  Button,
  Choice,
  Notice,
  SearchField,
  space,
  Tick,
  type,
  VideoGrid,
  PageHeading,
  SkeletonGrid,
} from '../ui';

/** About how tall a watched video is before it is measured, in points: a list
 * takes an unmeasured row for 50 and builds too many of them. */
const ROW_ESTIMATE = 106;

/** The width of a picture in selection mode, in points (16:9). */
const PICTURE = 152;

/** The search typed, there again after a video (`PageMemory`). */
const query = signal('');
/** Showing the account's history on YouTube instead of this computer's. */
const youtube = signal(false);

/** The two places the history is read from, when the browser sign-in can read YouTube's. */
function Sources() {
  return (
    <View style={{flexDirection: 'row'}}>
      <Choice
        label={tr('Watch history')}
        items={[
          {value: 'local', title: tr('This computer')},
          {value: 'youtube', title: tr('YouTube account')},
        ]}
        value={youtube() ? 'youtube' : 'local'}
        onChange={v => youtube.set(v === 'youtube')}
      />
    </View>
  );
}

/** The account's history as YouTube keeps it, read with the browser
 * sign-in. Read only: deleting goes through YouTube itself. */
function YoutubeHistory(props: {onOpen: (video: VideoSummary) => void}) {
  const videos = resource(
    () => 'history',
    () => Account.feed('history'),
  );
  const header = (
    <View
      style={{paddingTop: space.lg, paddingBottom: space.lg, gap: space.md}}
    >
      <View
        style={{
          flexDirection: 'row',
          // Bottoms lined up beside the heading (`HeadingLine`).
          alignItems: isPhone() ? 'center' : 'flex-end',
          gap: space.md,
          flexWrap: 'wrap',
        }}
      >
        <PageHeading
          title={tr('Watch history')}
          subtitle={tr('Watch history in your YouTube account')}
          minWidth={200}
        />
        <Button
          label={tr('Manage on YouTube')}
          icon="arrowSquareOut"
          variant="ghost"
          onPress={() => void openUrl('https://www.youtube.com/feed/history')}
        />
        <Button
          label={tr('Refresh')}
          icon="arrowsClockwise"
          variant="ghost"
          onPress={() => videos.refetch()}
        />
      </View>
      <Sources />
    </View>
  );
  const footer = (
    <View style={{padding: space.lg, alignItems: 'center', gap: space.sm}}>
      <If when={videos.loading()}>
        <SkeletonGrid rows={(videos() ?? []).length > 0 ? 1 : 3} flush />
      </If>
      <If when={!videos.loading() && videos.error()}>
        <Text
          role="alert"
          class="text-destructive"
          style={{fontSize: type.body}}
        >
          {tr(
            'Could not load the YouTube watch history: {0}',
            trMessage(videos.error()),
          )}
        </Text>
        <Button
          label={tr('Retry')}
          icon="arrowClockwise"
          variant="secondary"
          size="sm"
          onPress={() => videos.refetch()}
        />
      </If>
      <If
        when={
          !videos.loading() && !videos.error() && (videos() ?? []).length === 0
        }
      >
        <Notice
          icon="clockCounterClockwise"
          title={tr('No watch history on YouTube yet')}
        />
      </If>
    </View>
  );
  return (
    <VideoGrid
      videos={videos() ?? []}
      onOpen={props.onOpen}
      header={header}
      footer={footer}
    />
  );
}

/** Watch history (lib/ui/pages/history_page.dart): the videos played on
 * this device, newest first, with a search by title or channel, each one's
 * delete button, a selection mode to delete several at once, the watch
 * statistics, and Clear all after a question. */
export function HistoryPage(props: {onOpen: (video: VideoSummary) => void}) {
  return (
    <If
      when={account().webSignedIn && youtube()}
      else={<LocalHistory onOpen={props.onOpen} />}
    >
      <YoutubeHistory onOpen={props.onOpen} />
    </If>
  );
}

function LocalHistory(props: {onOpen: (video: VideoSummary) => void}) {
  const selecting = signal(false);
  const selected = signal<ReadonlySet<string>>(new Set());
  const shown = computed(() => {
    const q = query().trim().toLowerCase();
    const all = history().map(e => e.video);
    if (!q) return all;
    return all.filter(
      v =>
        v.title.toLowerCase().includes(q) ||
        v.channel.toLowerCase().includes(q),
    );
  });
  const watched = computed(
    () => new Map(history().map(e => [e.video.id, formatAgo(e.at)])),
  );
  const allSelected = () =>
    shown().length > 0 && shown().every(v => selected().has(v.id));
  const toggle = (id: string) => {
    const next = new Set(selected());
    if (!next.delete(id)) next.add(id);
    selected.set(next);
  };
  const stopSelecting = () => {
    selecting.set(false);
    selected.set(new Set());
  };
  const deleteSelected = () => {
    const ids = selected();
    stopSelecting();
    for (const id of ids) forget(id);
  };
  const clear = async () => {
    const answer = await AlertDialog.show({
      title: tr('Clear watch history?'),
      description: tr(
        "All watch history saved on this device will be deleted. This can't be undone.",
      ),
      actions: [
        {id: 'cancel', label: tr('Cancel'), role: 'cancel'},
        {id: 'clear', label: tr('Clear all'), role: 'destructive'},
      ],
      closeOnEscape: true,
    });
    if (answer.action !== 'clear') return;
    forgetAll();
    say(tr('Watch history cleared.'));
  };
  const header = (
    <View
      style={{paddingTop: space.lg, paddingBottom: space.lg, gap: space.md}}
    >
      <View
        style={{
          flexDirection: 'row',
          // Bottoms lined up beside the heading (`HeadingLine`).
          alignItems: isPhone() ? 'center' : 'flex-end',
          gap: space.md,
          flexWrap: 'wrap',
        }}
      >
        <PageHeading
          title={tr('Watch history')}
          subtitle={
            selecting()
              ? tr('{0} selected', selected().size)
              : tr('{0} videos · Saved on this device only', history().length)
          }
          minWidth={200}
        />
        <If
          when={selecting()}
          else={
            <View style={{flexDirection: 'row', gap: space.xs}}>
              <Button
                label={tr('Watch statistics')}
                icon="chartLineUp"
                variant="ghost"
                onPress={() => navigate({name: 'watchStats'})}
              />
              <Button
                label={tr('Select')}
                icon="listChecks"
                variant="ghost"
                onPress={() => selecting.set(true)}
              />
              <Button
                label={tr('Clear all')}
                icon="trashSimple"
                variant="ghost"
                disabled={history().length === 0}
                onPress={() => void clear()}
              />
            </View>
          }
        >
          <View style={{flexDirection: 'row', gap: space.xs}}>
            <Button
              label={allSelected() ? tr('Untick all') : tr('Tick all')}
              variant="ghost"
              disabled={shown().length === 0}
              onPress={() =>
                selected.set(
                  allSelected() ? new Set() : new Set(shown().map(v => v.id)),
                )
              }
            />
            <Button
              label={tr('Delete selected')}
              icon="trash"
              variant="primary"
              disabled={selected().size === 0}
              onPress={deleteSelected}
            />
            <Button
              label={tr('Done')}
              variant="ghost"
              onPress={stopSelecting}
            />
          </View>
        </If>
      </View>
      <If when={account().webSignedIn}>
        <Sources />
      </If>
      <View style={{maxWidth: 420}}>
        <SearchField
          value={query()}
          placeholder={tr('Search history by title or channel')}
          onChange={v => query.set(v)}
        />
      </View>
    </View>
  );
  const nothingFound = (
    <If when={shown().length === 0}>
      <Notice
        icon="magnifyingGlassMinus"
        title={tr('No matching history')}
        detail={tr('Try other keywords.')}
      />
    </If>
  );
  return (
    <View style={{flex: 1}}>
      <If when={history().length === 0}>
        <If when={account().webSignedIn}>
          <View style={{padding: space.lg}}>
            <Sources />
          </View>
        </If>
        <Notice
          icon="clockCounterClockwise"
          title={tr('No watch history yet')}
          detail={tr(
            'Played videos are saved on this device, up to {0} entries.',
            HISTORY_LIMIT,
          )}
        />
      </If>
      <If when={history().length > 0 && !selecting()}>
        <VideoGrid
          videos={shown()}
          onOpen={props.onOpen}
          onRemove={video => forget(video.id)}
          removeLabel={tr('Delete from history')}
          watched={watched()}
          header={header}
          footer={nothingFound}
        />
      </If>
      <If when={history().length > 0 && selecting()}>
        <List
          each={shown()}
          keyExtractor={v => v.id}
          estimatedItemSize={ROW_ESTIMATE}
          header={header}
          footer={nothingFound}
          style={{flex: 1}}
          contentClass="px-6 pb-6"
          {...scrollKeys()}
        >
          {video => (
            <SelectRow
              video={video()}
              selected={selected().has(video().id)}
              onToggle={() => toggle(video().id)}
            />
          )}
        </List>
      </If>
    </View>
  );
}

/** One history entry in selection mode: a checkbox, the picture and the title
 * (`_SelectRow`); pressing anywhere on it ticks it. */
function SelectRow(props: {
  video: VideoSummary;
  selected: boolean;
  onToggle: () => void;
}) {
  return (
    <Tick
      checked={props.selected}
      label={titleFor(props.video)}
      onChange={props.onToggle}
    >
      <View
        class="bg-muted"
        style={{
          width: PICTURE,
          height: (PICTURE * 9) / 16,
          borderRadius: 8,
          overflow: 'hidden',
        }}
      >
        <Image
          src={thumbnailFor(props.video)}
          accessible={false}
          style={{width: '100%', height: '100%', objectFit: 'cover'}}
        />
      </View>
      <View style={{flex: 1, gap: space.xs}}>
        <Text
          class="text-foreground"
          style={{fontSize: type.body, fontWeight: '500', numberOfLines: 2}}
        >
          {titleFor(props.video)}
        </Text>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, numberOfLines: 1}}
        >
          {props.video.channel || tr('YouTube')}
        </Text>
      </View>
    </Tick>
  );
}
