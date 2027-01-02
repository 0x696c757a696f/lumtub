import {computed, List, openUrl, signal, Text, View} from 'nsh';
import {scrollKeys} from '../app/page-scroll';
import {Account, type VideoSummary} from 'lumtub-native';
import {account} from '../app/account';
import {DAY, formatAgo} from '../app/ago';
import {titleFor} from '../app/dearrow';
import {translatedTitle} from '../app/titles';
import {spokenTitle, TitleText} from '../ui/TitleText';
import {
  forget,
  forgetAll,
  history,
  HISTORY_LIMIT,
  nameLinked,
  wasStream,
} from '../app/history';
import {language, tr} from '../app/l10n';
import {navigate} from '../app/nav';
import {say} from '../app/say';
import {tv} from '../app/tv';
import {
  AlertDialog,
  Button,
  Chips,
  Notice,
  SearchField,
  space,
  Tick,
  type,
  VideoGrid,
  HeadingLine,
  PageHeading,
  Thumbnail,
  smoothWheel,
} from '../ui';
import {Feed} from './feed';

/** About how tall a watched video is before it is measured, in points: a list
 * takes an unmeasured row for 50 and builds too many of them. */
const ROW_ESTIMATE = 106;

/** The width of a picture in selection mode, in points (16:9). */
const PICTURE = 152;

/** The search typed, there again after a video (`PageMemory`). */
const query = signal('');
/** Showing the account's history on YouTube instead of this computer's. */
const youtube = signal(false);
/** Which of this computer's history shows: all of it, the videos or what
 * was watched as a livestream. */
const KINDS = ['all', 'video', 'live'] as const;
const kind = signal<(typeof KINDS)[number]>('all');

/** The two places the history is read from, when the browser sign-in can read YouTube's. */
function Sources() {
  return (
    <View style={{marginBottom: space.md - space.lg}}>
      <Chips
        items={[false, true]}
        label={theirs => tr(theirs ? 'YouTube account' : 'This computer')}
        selected={theirs => theirs === youtube()}
        onPick={theirs => youtube.set(theirs)}
      />
    </View>
  );
}

/** The account's history as YouTube keeps it, read with the browser
 * sign-in. Read only: deleting goes through YouTube itself. */
function YoutubeHistory(props: {onOpen: (video: VideoSummary) => void}) {
  const round = signal(0);
  /** How many days ago each video shown was watched, by id. */
  const days = signal<ReadonlyMap<string, number>>(new Map());
  const read = async (more: string | null) => {
    const page = await Account.watchHistory(more, language());
    const known = new Map(more === null ? [] : days());
    page.videos.forEach((video, i) => {
      const ago = page.days[i];
      if (ago != null && !known.has(video.id)) known.set(video.id, ago);
    });
    days.set(known);
    return page;
  };
  const watched = computed(
    () =>
      new Map(
        [...days()].map(([id, ago]) => [
          id,
          ago === 0 ? tr('Today') : formatAgo(Date.now() - ago * DAY),
        ]),
      ),
  );
  return (
    <Feed
      key={`youtube-history:${round()}`}
      rules="feed"
      first={() => read(null)}
      next={(_, more) => (more ? read(more) : null)}
      failure={why => tr('Could not load the YouTube watch history: {0}', why)}
      watched={watched()}
      onOpen={props.onOpen}
      header={() => (
        <View
          style={{
            paddingTop: tv() ? 0 : space.sm,
            paddingBottom: space.lg,
            gap: tv() ? space.sm : space.lg,
          }}
        >
          <HeadingLine>
            <PageHeading
              title={tr('Watch history')}
              subtitle={tr('Watch history in your YouTube account')}
              minWidth={200}
            />
            <Button
              label={tr('Manage on YouTube')}
              icon="arrowSquareOut"
              variant="ghost"
              onPress={() =>
                void openUrl('https://www.youtube.com/feed/history')
              }
            />
            <Button
              label={tr('Refresh')}
              icon="arrowsClockwise"
              variant="ghost"
              onPress={() => round.set(round() + 1)}
            />
          </HeadingLine>
          <Sources />
        </View>
      )}
      empty={
        <Notice
          icon="clockCounterClockwise"
          title={tr('No watch history on YouTube yet')}
        />
      }
    />
  );
}

/** Watch history (lib/ui/pages/history_page.dart): the videos played on
 * this device, newest first, with a search by title or channel, each one's
 * delete button, a selection mode to delete several at once, the watch
 * statistics, and Clear all after a question. */
export function HistoryPage(props: {onOpen: (video: VideoSummary) => void}) {
  void nameLinked();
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
    const all = history()
      .filter(e => kind() === 'all' || wasStream(e) === (kind() === 'live'))
      .map(e => e.video);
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
      style={{
        paddingTop: tv() ? 0 : space.sm,
        paddingBottom: space.lg,
        gap: tv() ? space.sm : space.lg,
      }}
    >
      <HeadingLine>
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
      </HeadingLine>
      <If when={account().webSignedIn}>
        <Sources />
      </If>
      <View style={{maxWidth: 420}}>
        <SearchField
          value={query()}
          placeholder={tr('Search history by title or channel')}
          iconSize={18}
          onChange={v => query.set(v)}
        />
      </View>
      <Chips
        items={[...KINDS]}
        label={k =>
          ({all: tr('All'), video: tr('Videos'), live: tr('Live')})[k]
        }
        selected={k => k === kind()}
        onPick={k => kind.set(k)}
      />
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
          <View style={{padding: space.lg, gap: space.md}}>
            <HeadingLine>
              <PageHeading title={tr('Watch history')} minWidth={200} />
              <Button
                label={tr('Watch statistics')}
                icon="chartLineUp"
                variant="ghost"
                onPress={() => navigate({name: 'watchStats'})}
              />
            </HeadingLine>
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
          smoothWheel={smoothWheel()}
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
  const translation = translatedTitle(
    () => titleFor(props.video),
    () => props.video,
  );
  return (
    <Tick
      checked={props.selected}
      label={spokenTitle(titleFor(props.video), translation())}
      onChange={props.onToggle}
    >
      <View
        class="bg-raised"
        style={{
          width: PICTURE,
          height: (PICTURE * 9) / 16,
          borderRadius: 8,
          overflow: 'hidden',
        }}
      >
        <Thumbnail video={props.video} small />
      </View>
      <View style={{flex: 1, gap: space.xs}}>
        <TitleText
          text={titleFor(props.video)}
          translation={translation()}
          lines={2}
          look={{fontSize: type.body, fontWeight: '500'}}
        />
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
