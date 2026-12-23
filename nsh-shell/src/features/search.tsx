import {signal, View} from 'nsh';
import {YouTube, type VideoSummary} from 'lumtub-native';
import {Button, Choice, Notice, space, VideoGrid, PageHeading} from '../ui';
import {ChannelRow} from './channel';
import {PagedList} from './feed';
import {isPhone} from '../app/form';
import {DURATIONS} from '../app/durations';
import {stillListed} from '../app/filters';
import {language, tr, trn} from '../app/l10n';
import {tick} from '../app/haptics';
import {back} from '../app/nav';
import {tv} from '../app/tv';

/** The search filters (lib/search_options.dart), each with "any" first. */
const KINDS = [
  {value: 'all', label: 'All'},
  {value: 'videos', label: 'Videos'},
  {value: 'shorts', label: 'Shorts'},
  {value: 'live', label: 'Live'},
  {value: 'channels', label: 'Channel'},
  {value: 'playlists', label: 'Playlist'},
];
const SORTS = [
  {value: 'relevance', label: 'Relevance'},
  {value: 'date', label: 'Upload date'},
  {value: 'views', label: 'Views'},
  {value: 'rating', label: 'Rating'},
];
const DATES = [
  {value: 'any', label: 'Any time'},
  {value: 'hour', label: 'Last hour'},
  {value: 'today', label: 'Today'},
  {value: 'week', label: 'This week'},
  {value: 'month', label: 'This month'},
  {value: 'year', label: 'This year'},
];

/** The chosen filters, kept for the session (`AppController.searchSort`). */
const kind = signal('all');
const sort = signal('relevance');
const date = signal('any');
const duration = signal('any');

/** What was found, as the page's header counts it. */
function counted(found: VideoSummary[]): string {
  const of = (kind: string) =>
    found.filter(v => (v.kind || 'video') === kind).length;
  const [videos, channels, playlists] = [
    of('video'),
    of('channel'),
    of('playlist'),
  ];
  return [
    videos ? trn(videos, '{0} video', '{0} videos') : '',
    channels ? tr('{0} channels', channels) : '',
    playlists ? tr('{0} playlists', playlists) : '',
  ]
    .filter(p => p)
    .join(tr(', '));
}

/** The results of [query] under the search filters
 * (lib/ui/pages/video_pages.dart `SearchResultsPage`): the channels found
 * first, then the playlists and videos in a grid; more load at the end. */
export function SearchResults(props: {
  query: string;
  onOpen: (video: VideoSummary) => void;
}) {
  const ask = (token: string | null) =>
    YouTube.searchFiltered(
      props.query,
      kind(),
      sort(),
      date(),
      duration(),
      token,
      language(),
    );
  const header = (found: () => VideoSummary[], loading: () => boolean) => (
    <View style={{paddingTop: space.lg, gap: space.md}}>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          // Bottoms lined up beside the heading (`HeadingLine`).
          alignItems: isPhone() ? 'center' : 'flex-end',
          gap: space.md,
        }}
      >
        <PageHeading
          title={`“${props.query}”`}
          subtitle={loading() ? tr('Searching…') : counted(found())}
        />
        <Button
          label={tr('Back (Alt+←)')}
          icon="arrowLeft"
          iconOnly
          variant="ghost"
          onPress={() => back()}
        />
      </View>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          alignItems: 'center',
          gap: space.sm,
          paddingBottom: space.lg,
        }}
      >
        <Each of={KINDS}>
          {k => (
            <Button
              label={tr(k().label)}
              size="sm"
              variant={kind() === k().value ? 'primary' : 'secondary'}
              active={kind() === k().value}
              onPress={() => {
                if (k().value !== kind()) tick();
                kind.set(k().value);
              }}
            />
          )}
        </Each>
        {/* A TV's filters are a row of their own: stops as tall as the
            remote's would break the line in its middle. */}
        <View style={{width: tv() ? '100%' : space.md}} />
        <Choice
          label={tr('Sort')}
          lead="sortDescending"
          items={SORTS.map((s, i) => ({
            value: s.value,
            title: i === 0 ? tr('Sort') : tr('By {0}', tr(s.label)),
          }))}
          value={sort()}
          onChange={v => sort.set(v)}
        />
        <Choice
          label={tr('Upload time')}
          lead="calendar"
          items={DATES.map((d, i) => ({
            value: d.value,
            title: tr(i === 0 ? 'Upload time' : d.label),
          }))}
          value={date()}
          onChange={v => date.set(v)}
        />
        <Choice
          label={tr('Duration')}
          lead="timer"
          items={DURATIONS.map((d, i) => ({
            value: d.value,
            title: tr(i === 0 ? 'Duration' : d.label),
          }))}
          value={duration()}
          onChange={v => duration.set(v)}
        />
      </View>
    </View>
  );
  return (
    <PagedList
      key={`search:${language()}:${props.query}:${kind()}:${sort()}:${date()}:${duration()}`}
      first={() => ask(null)}
      next={(_, token) => (token ? ask(token) : null)}
      items={page => page.videos}
      shown={videos => stillListed(videos, 'search', props.query)}
      list={(found, onEnd, top, footer) => (
        <VideoGrid
          videos={[
            ...found().filter(v => v.kind === 'playlist'),
            ...found().filter(
              v => v.kind !== 'channel' && v.kind !== 'playlist',
            ),
          ]}
          onOpen={props.onOpen}
          onEnd={onEnd}
          header={
            <View>
              {top}
              <Each
                of={found().filter(v => v.kind === 'channel')}
                key={(c: VideoSummary) => c.id}
              >
                {c => <ChannelRow result={c()} />}
              </Each>
            </View>
          }
          footer={footer}
        />
      )}
      header={header}
      failed={tr('Search failed')}
      empty={
        <Notice
          icon="magnifyingGlassMinus"
          title={
            kind() === 'all'
              ? tr('Nothing found')
              : tr(
                  'No {0} found',
                  tr(KINDS.find(k => k.value === kind())?.label ?? ''),
                )
          }
          detail={tr('Try other keywords.')}
        />
      }
    />
  );
}
