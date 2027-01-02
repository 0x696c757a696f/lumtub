import {
  type ScrollRef,
  computed,
  effect,
  Scroll,
  signal,
  untracked,
  Text,
  View,
  windowSize,
} from 'nsh';
import {textGrowth} from '../app/form';
import {Explore, YouTube, type VideoSummary} from 'lumtub-native';
import {
  addZone,
  type Arranged,
  arrangedAt,
  arrangeZones,
  defaultsAt,
  type ExploreSectionId,
  type ExploreSub,
  type ExploreZone,
  isHidden,
  type Place,
  isLive,
  MAX_ZONE_NAME,
  mixQueries,
  RAIL_MAX,
  RAIL_MIN,
  railWidth,
  removeZone,
  sectionLabel,
  tabsOf,
  useRailWidth,
  zonesFor,
} from '../app/explore-zones';
import {DURATIONS} from '../app/durations';
import {
  exploreBeforeAi,
  exploreFormat,
  exploreLanguage,
  exploreQuality,
  exploreRegion,
  exploreView,
  formatsOf,
  LANGUAGES,
  pickLanguage,
  pickRegion,
  QUALITIES,
  REGIONS,
  viewsOf,
} from '../app/explore-filters';
import {forYou, forYouAsk} from '../app/for-you';
import {history} from '../app/history';
import {language, tr} from '../app/l10n';
import {knock} from '../app/haptics';
import {navigate} from '../app/nav';
import {notInterested} from '../app/not-interested';
import {tv} from '../app/tv';
import {
  ARRANGED,
  Button,
  Chips,
  ChipStrip,
  Choice,
  confirm,
  dismiss,
  FittingSegments,
  HeadingLine,
  Icon,
  Modal,
  moving,
  Notice,
  OnOff,
  PageHeading,
  Pressable,
  ReorderList,
  SideRail,
  space,
  TextField,
  type,
  fingers,
  smoothWheel,
} from '../ui';
import {Feed} from './feed';
import {WanderView} from './wander';
import {measuredWidth} from '../ui/measured-width';
import {sideScrolled} from '../app/wheel-back';

/** The modes each half offers, the Flutter app's `ExploreMode`s; Selected
 * is only for the tabs of Religion & faith and Academia. */
const MODES = {
  videos: [
    {value: 'curated', label: 'Selected'},
    {value: 'forYou', label: 'For you'},
    {value: 'popular', label: 'Popular'},
    {value: 'latest', label: 'Latest'},
    {value: 'gems', label: 'Hidden gems'},
    {value: 'fresh', label: 'New creators'},
    {value: 'long', label: 'Long videos'},
  ],
  live: [
    {value: 'liveViewers', label: 'Most watched'},
    {value: 'liveLatest', label: 'Just started'},
    {value: 'liveUpcoming', label: 'Upcoming'},
    {value: 'liveReplay', label: 'Replays'},
  ],
};
/** What the subtitle says of each mode (`ExplorePage.build`); `{0}` is
 * the zone, `{1}` the period. */
const MODE_SUBTITLES: Record<string, string> = {
  curated:
    '{0} · Relevant full-length videos, less clickbait, up to 3 per channel',
  forYou: '{0} · Based on your watch history',
  popular: '{0} · most watched {1}',
  latest: '{0} · Latest uploads',
  gems: '{0} · Great videos with under 50K views',
  fresh:
    '{0} · New this week, under 5,000 views, from channels you have not watched',
  long: '{0} · most watched {1}',
  liveViewers: '{0} live · By viewers',
  liveLatest: '{0} live · Just started',
  liveUpcoming: '{0} · Upcoming streams',
  liveReplay: '{0} · Recent stream replays',
};
/** What an empty list says, by mode, where it is not the general one. */
const MODE_EMPTY: Record<string, string> = {
  liveUpcoming: 'No upcoming streams in this category',
  liveReplay: 'No stream replays in this category',
};
/** The periods the most watched are counted over (`explorePeriods`). */
const PERIODS = [
  {value: 'today', label: 'Today'},
  {value: 'week', label: 'This week'},
  {value: 'month', label: 'This month'},
  {value: 'year', label: 'This year'},
  {value: 'any', label: 'Any time'},
];
/** The time list's choice for videos from before generative AI, which
 * bounds every period but all time, so the two are one list. */
const BEFORE_AI = 'beforeAi';
/** The menu value of "All regions", which a menu cannot take empty. */
const ANY = 'any';
/** How many result pages a zone reads at most. */
const MAX_PAGES = 100;
/** The page width from which the zones are a column down the left
 * (`ExplorePage.wideLayout`). */
export const WIDE_LAYOUT = 960;
/** Narrower than this, the filters wait in a dialog. */
const PHONE_LAYOUT = 600;
/** A zone tile's width in the strip across the top, in points. */
const TILE_WIDTH = 84;
const tileWidth = () => TILE_WIDTH * textGrowth();
/** The room of a strip's arrow (`_Arrow`), its press target wider. */
const ARROW_SLOT = {width: 32, alignItems: 'center'} as const;

/** A zone's name: the user's own as typed, the others translated. */
function nameOf(zone: Pick<ExploreZone, 'label' | 'custom'>): string {
  return zone.custom ? zone.label : tr(zone.label);
}

/** What a zone's row or tile draws. */
type Shown = Pick<ExploreZone, 'label' | 'icon'> &
  Partial<Pick<ExploreZone, 'fill' | 'custom'>>;

/** Asks to delete a zone of the user's own, a firm knock with it. */
const removal = (onRemove?: () => void) =>
  onRemove &&
  (() => {
    knock();
    onRemove();
  });

/** One zone in the left column: a bar marks the one shown (`_RailTile`). */
function RailItem(props: {
  zone: Shown;
  label: string;
  selected: boolean;
  quiet?: boolean;
  onPress: () => void;
  onRemove?: () => void;
}) {
  return (
    <Pressable
      look="row"
      testID="zone-tile"
      accessibilityLabel={props.label}
      selected={props.selected}
      tip={
        props.zone.custom
          ? tr('{0} (right-click or long-press to delete)', props.zone.label)
          : props.label
      }
      onPress={props.onPress}
      onContextMenu={removal(props.onRemove)}
      onLongPress={fingers() ? removal(props.onRemove) : undefined}
      style={{
        height: 42,
        flexDirection: 'row',
        alignItems: 'center',
        // The bar's place is the chosen one's.
        paddingStart: 11,
        gap: space.sm,
      }}
    >
      <View
        class={`bg-primary ${moving('transition-transform duration-200')}`}
        style={{
          position: 'absolute',
          start: 0,
          top: 11,
          width: 3,
          height: 20,
          borderRadius: 2,
          transform: [{scaleY: props.selected ? 1 : 0}],
        }}
      />
      <Icon
        name={props.zone.icon}
        size={18}
        fill={props.zone.fill}
        tone={
          props.selected
            ? 'selected-foreground'
            : props.quiet
              ? 'muted-foreground'
              : 'foreground'
        }
      />
      <Text
        class={
          props.selected
            ? 'text-selected-foreground'
            : props.quiet
              ? 'text-muted-foreground'
              : 'text-foreground'
        }
        style={{
          flex: 1,
          fontSize: type.body,
          fontWeight: props.selected ? '600' : '400',
          numberOfLines: 1,
        }}
      >
        {props.label}
      </Text>
    </Pressable>
  );
}

/** One zone in the strip across the top or the grid of all (`_TopicTile`). */
function TileItem(props: {
  zone: Shown;
  label: string;
  selected: boolean;
  opens?: boolean;
  onPress: () => void;
  onRemove?: () => void;
}) {
  return (
    <Pressable
      look="tile"
      testID="zone-tile"
      accessibilityLabel={props.label}
      accessibilityState={{selected: props.selected}}
      tip={
        props.zone.custom
          ? tr('{0} (right-click or long-press to delete)', props.zone.label)
          : props.label
      }
      onPress={props.onPress}
      onContextMenu={removal(props.onRemove)}
      onLongPress={fingers() ? removal(props.onRemove) : undefined}
      style={{
        width: tileWidth(),
        height: 84 + 20 * (textGrowth() - 1),
        alignItems: 'center',
        justifyContent: 'center',
        gap: space.xs,
      }}
    >
      <View
        class={`${props.selected ? 'bg-primary' : 'bg-raised'} rounded-(--radius)`}
        style={{
          width: 44,
          height: 44,
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <Icon
          name={props.zone.icon}
          size={22}
          fill={props.zone.fill}
          tone={props.selected ? 'primary-foreground' : 'muted-foreground'}
        />
      </View>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          maxWidth: tileWidth() - space.sm,
        }}
      >
        <Text
          class="text-foreground"
          style={{
            flexShrink: 1,
            fontSize: type.caption,
            fontWeight: props.selected ? '600' : '400',
            numberOfLines: 1,
          }}
        >
          {props.label}
        </Text>
        <If when={props.opens}>
          <Icon name="caretDown" size={12} tone="muted-foreground" />
        </If>
      </View>
    </Pressable>
  );
}

/** Add and Manage, after the zones of the column, the strip and the grid. */
const EXTRAS: {id: 'add' | 'manage'; zone: Shown}[] = [
  {id: 'add', zone: {label: 'Add', icon: 'plus'}},
  {id: 'manage', zone: {label: 'Manage', icon: 'slidersHorizontal'}},
];

interface ZoneListProps {
  zones: ExploreZone[];
  selected: number;
  onPick: (index: number) => void;
  onExtra: (id: 'add' | 'manage') => void;
  onRemove: (zone: ExploreZone) => void;
}

/** The zones down the left of a wide page, Add and Manage below them. */
function ZoneRail(props: ZoneListProps) {
  return (
    <View style={{flex: 1}}>
      <Scroll
        smoothWheel={smoothWheel()}
        style={{
          flex: 1,
          paddingStart: space.sm,
          paddingEnd: space.xs,
          paddingTop: space.md,
          paddingBottom: space.sm,
        }}
      >
        <Each of={props.zones}>
          {(zone, i) => (
            <RailItem
              zone={zone()}
              label={nameOf(zone())}
              selected={i() === props.selected}
              onPress={() => props.onPick(i())}
              onRemove={
                zone().custom ? () => props.onRemove(zone()) : undefined
              }
            />
          )}
        </Each>
      </Scroll>
      <View class="bg-border" style={{height: 1, marginHorizontal: space.md}} />
      <View
        style={{
          paddingStart: space.sm,
          paddingEnd: space.xs,
          paddingTop: space.xs,
          paddingBottom: space.sm,
        }}
      >
        <Each of={EXTRAS}>
          {extra => (
            <RailItem
              zone={extra().zone}
              label={tr(extra().zone.label)}
              selected={false}
              quiet
              onPress={() => props.onExtra(extra().id)}
            />
          )}
        </Each>
      </View>
    </View>
  );
}

/** The zones across the top of a narrow page, scrolled with the arrows at
 * its ends; "All" lays every zone out at once (`TopicStrip`). */
function ZoneStrip(
  props: ZoneListProps & {onShowAll: (index: number) => void},
) {
  let scroll: ScrollRef | undefined;
  let offset = 0;
  const atStart = signal(true);
  const at = signal(0);
  const room = signal(0);
  const atEnd = () =>
    at() >= (props.zones.length + EXTRAS.length) * tileWidth() - room() - 1;
  const by = (tiles: number) => {
    offset = Math.max(
      0,
      Math.min(
        (props.zones.length + EXTRAS.length) * tileWidth(),
        offset + tiles * tileWidth(),
      ),
    );
    scroll?.scrollTo({x: offset, animated: true});
  };
  return (
    // The arrows stand 12 points from the window's edges, the zones between
    // them (`TopicStrip`).
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        marginHorizontal: -space.md,
      }}
    >
      <View style={{...ARROW_SLOT, opacity: atStart() ? 0 : 1}}>
        <Button
          label={tr('Scroll left')}
          icon="caretLeft"
          iconOnly
          variant="ghost"
          disabled={atStart()}
          onPress={() => by(-4)}
        />
      </View>
      <Scroll
        ref={(r: ScrollRef) => (scroll = r)}
        horizontal
        scrollbar={false}
        onScroll={e => {
          sideScrolled();
          offset = e.offset.x;
          atStart.set(offset <= 0);
          at.set(offset);
        }}
        onLayout={e => room.set(e.bounds.size.width)}
        style={{flex: 1}}
      >
        <View style={{flexDirection: 'row'}}>
          <Each of={props.zones}>
            {(zone, i) => (
              <TileItem
                zone={zone()}
                label={nameOf(zone())}
                selected={i() === props.selected}
                opens={zone().mix}
                onPress={() =>
                  zone().mix ? props.onShowAll(i()) : props.onPick(i())
                }
                onRemove={
                  zone().custom ? () => props.onRemove(zone()) : undefined
                }
              />
            )}
          </Each>
          <Each of={EXTRAS}>
            {extra => (
              <TileItem
                zone={extra().zone}
                label={tr(extra().zone.label)}
                selected={false}
                onPress={() => props.onExtra(extra().id)}
              />
            )}
          </Each>
        </View>
      </Scroll>
      <View style={{...ARROW_SLOT, opacity: atEnd() ? 0 : 1}}>
        <Button
          label={tr('Scroll right')}
          icon="caretRight"
          iconOnly
          variant="ghost"
          disabled={atEnd()}
          onPress={() => by(4)}
        />
      </View>
    </View>
  );
}

/** Asks for the name of a zone, or of a sub-category of one, and the words
 * to search for (`_AddTopicDialog`); [onClose] hears the one added. */
function AddZone(props: {
  place: Place;
  onClose: (added?: {place: Place; key: string}) => void;
}) {
  const name = signal('');
  const words = signal('');
  const {section, zone} = untracked(() => props.place);
  const tabs = tabsOf(section) ?? (['popular', 'live'] as ExploreSectionId[]);
  const into = signal(section);
  const add = () => {
    const label = name().trim();
    if (!label) return;
    const place = {section: into(), zone};
    addZone(place, label, words().trim() || label);
    props.onClose({place, key: `custom:${label}`});
  };
  return (
    <Modal
      open
      width={428}
      title={tr('Add category')}
      onClose={() => props.onClose()}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(() => props.onClose())}
          />
          <Button
            label={tr('Add')}
            variant="primary"
            disabled={!name().trim()}
            onPress={add}
          />
        </>
      }
    >
      <View style={{gap: space.xs}}>
        <TextField
          label={tr('Name')}
          placeholder={tr('e.g. {0}', tr('Jazz'))}
          value={name()}
          limit={MAX_ZONE_NAME}
          autoFocus
          onChange={name.set}
          onSubmit={add}
        />
        <TextField
          label={tr('Search terms (optional)')}
          placeholder={tr('Leave empty to search by name')}
          value={words()}
          onChange={words.set}
          onSubmit={add}
        />
      </View>
      <If when={zone === undefined}>
        <View style={{paddingTop: space.lg}}>
          <Chips
            segmented={tabs.length < 4}
            items={tabs}
            label={s => tr(sectionLabel(s))}
            selected={s => s === into()}
            onPick={s => into.set(s)}
          />
        </View>
      </If>
    </Modal>
  );
}

/** In a window narrower than this the arranging list leaves the zones'
 * icons out, so their names have room. */
const NARROW = 400;

/** Puts the zones or the sub-categories at [place], called [name], in
 * order, pins them to the top or hides them (`_ManageTopicsDialog`). */
function ManageZones(props: {place: Place; name: string; onClose: () => void}) {
  const place = untracked(() => props.place);
  const order = signal(untracked(() => arrangedAt(place)));
  const hidden = signal(
    new Set(
      order()
        .map(z => z.key)
        .filter(key => isHidden(place, key)),
    ),
  );
  /** Sub-categories may all be hidden: "All" stays before them. */
  const fewest = place.zone === undefined ? 1 : 0;
  const move = (from: number, to: number) => {
    const next = [...order()];
    next.splice(to, 0, ...next.splice(from, 1));
    order.set(next);
  };
  const toggle = (zone: Arranged) => {
    const next = new Set(hidden());
    if (!next.delete(zone.key)) next.add(zone.key);
    if (order().length - next.size >= fewest) hidden.set(next);
  };
  const save = () => {
    arrangeZones(
      place,
      order().map(z => z.key),
      [...hidden()],
    );
    props.onClose();
  };
  return (
    <Modal
      open
      width={468}
      filled
      title={tr('Manage {0} categories', props.name)}
      onClose={props.onClose}
      actions={
        <>
          <Button
            label={tr('Restore default')}
            variant="ghost"
            onPress={() => {
              order.set(defaultsAt(place));
              hidden.set(new Set());
            }}
          />
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(props.onClose)}
          />
          <Button label={tr('Save')} variant="primary" onPress={save} />
        </>
      }
    >
      <Text
        class="text-muted-foreground"
        style={{
          fontSize: type.caption,
          lineHeight: 16,
          marginBottom: space.sm,
        }}
      >
        {tr(
          'Drag to reorder, pin to move to the top, turn off the switch to hide.',
        )}
      </Text>
      <ReorderList
        items={order()}
        keyOf={z => z.key}
        labelOf={z => nameOf(z)}
        rowHeight={48}
        height={ARRANGED}
        onMove={move}
        row={(item, index) => {
          const on = () => !hidden().has(item().key);
          return (
            <>
              <If when={windowSize().width >= NARROW ? item().icon : undefined}>
                {icon => (
                  <Icon
                    name={icon()}
                    size={20}
                    fill={item().fill}
                    tone="muted-foreground"
                  />
                )}
              </If>
              <Text
                class={on() ? 'text-foreground' : 'text-muted-foreground'}
                style={{
                  flex: 1,
                  marginHorizontal:
                    windowSize().width >= NARROW ? space.sm : space.xs,
                  fontSize: 13,
                  lineHeight: 17,
                  numberOfLines: 2,
                }}
              >
                {nameOf(item())}
              </Text>
              <Button
                label={tr('Pinned')}
                accessibilityLabel={`${tr('Pinned')}: ${nameOf(item())}`}
                icon="alignTop"
                iconOnly
                variant="ghost"
                disabled={index() === 0}
                onPress={() => move(index(), 0)}
              />
              <OnOff
                label={nameOf(item())}
                checked={on()}
                // One zone always shows.
                disabled={on() && order().length - hidden().size <= fewest}
                onChange={() => toggle(item())}
              />
            </>
          );
        }}
      />
    </Modal>
  );
}

// Where Explore was left, kept for the session (`ExploreController`).
/** The section shown: a half, or a tab of Religion & faith or Academia. */
const section = signal<ExploreSectionId>('popular');
/** Wander, the third half (`_wanderSegment`): collections, not a feed. */
const wandering = signal(false);
/** The zone shown in each section, by key. */
const picked = signal<Partial<Record<ExploreSectionId, string>>>({});
/** The sub-category chosen, and the one in it, by key. */
const subKey = signal<string | null>(null);
const innerKey = signal<string | null>(null);
const mode = signal('popular');
/** The upload period picked; 'auto' until then, which keeps news recent
 * (`Explore.newsPeriod`) and is any time for the rest. */
const period = signal('auto');
const duration = signal('any');

/** Explore (lib/ui/pages/explore_page.dart): videos and live streams by
 * zone and sub-category, most watched over a period, newest, or long; on a
 * wide page the zones are a column down the left. */
export function ExplorePage(props: {onOpen: (video: VideoSummary) => void}) {
  const {width, measure} = measuredWidth('explore');
  const dialog = signal<
    {add: Place} | {manage: Place; name: string} | 'all' | 'filters' | null
  >(null);
  /** How many times "All" was opened: each time mixes other zones. */
  const mixRound = signal(0);

  const half = (): ExploreSectionId => (isLive(section()) ? 'live' : 'popular');
  const zones = computed(() => zonesFor(section()));
  const zone = computed(() => {
    const all = zones();
    // Every section starts with its "All" zone, so the list is never empty.
    return (
      all.find(z => z.key === picked()[section()]) ?? (all[0] as ExploreZone)
    );
  });
  const sub = () => zone().subs.find(s => s.key === subKey());
  const inner = () => sub()?.subs.find(s => s.key === innerKey());
  /** The zone shown, as the place of its sub-categories. */
  const within = (): Place => ({section: section(), zone: zone().key});
  const halfZones = computed(() => zonesFor(half()));
  /** The zone marked in the half's column or strip: the one that leads to
   * the tabs shown, else the zone shown. */
  const halfIndex = computed(() => {
    const tabs = tabsOf(section());
    const marked = tabs
      ? halfZones().findIndex(z => z.opens && tabsOf(z.opens) === tabs)
      : halfZones().indexOf(zone());
    return Math.max(0, marked);
  });
  const regionItems = computed(() =>
    REGIONS.map(r => ({value: r.gl || ANY, title: tr(r.label)})),
  );
  const languageItems = computed(() =>
    LANGUAGES.map((l, i) => ({value: String(i), title: tr(l)})),
  );
  const modes = () =>
    isLive(section())
      ? MODES.live
      : MODES.videos.filter(m => m.value !== 'curated' || tabsOf(section()));
  /** The mode a new section starts in (`ExploreMode.defaultOf`). */
  const defaultMode = (of: ExploreSectionId) =>
    isLive(of) ? 'liveViewers' : tabsOf(of) ? 'curated' : 'popular';
  const counted = () => mode() === 'popular' || mode() === 'long';
  /** The searches of the mixed "All", kept until it is opened or shuffled
   * again: they are part of the list's key. */
  const mix = computed(() => {
    mixRound();
    return mixQueries(section());
  });
  /** What a sub-category searches for. */
  const words = (of: ExploreSub) =>
    of.custom
      ? of.query
      : Explore.subQuery(
          of.query,
          of.local,
          exploreRegion(),
          exploreLanguage(),
          language(),
        );
  /** What is searched for is the user's own. */
  const own = () => sub()?.custom ?? zone().custom;
  /** What is searched once the zone runs out. */
  const wider = () => {
    const around = sub();
    if (zone().mix || own()) return [];
    return Explore.wider(
      queries()[0] ?? '',
      zone().query,
      inner() && around ? words(around) : '',
      around
        ? []
        : zone()
            .subs.filter(s => !s.opensLearning)
            .map(words),
      faith(),
      exploreFormat(),
      exploreView(),
      exploreLanguage(),
    );
  };
  const queries = () => {
    const leaf = inner() ?? sub();
    const searched = zone().mix ? mix() : [leaf ? words(leaf) : zone().query];
    return Explore.queries(searched, faith(), exploreFormat(), exploreView());
  };
  const faith = () => section().startsWith('faith');
  /** Whether "before generative AI" applies: not to streams, nor to New
   * creators (`ExploreMode.hasBeforeAi`). */
  const hasBeforeAi = () => !isLive(section()) && mode() !== 'fresh';
  const beforeAi = () => exploreBeforeAi() && hasBeforeAi();
  const whens = () => [
    ...(counted() ? PERIODS : PERIODS.slice(-1)),
    ...(hasBeforeAi()
      ? [{value: BEFORE_AI, label: 'Before generative AI'}]
      : []),
  ];
  /** The period in effect. The mixed "All" says any time: only the news in
   * it is kept recent. */
  const shownPeriod = computed(() => {
    if (period() !== 'auto') return period();
    return zone().mix ? 'any' : Explore.newsPeriod(queries()[0] ?? '');
  });
  const pickWhen = (value: string) => {
    exploreBeforeAi.set(value === BEFORE_AI);
    period.set(value === BEFORE_AI ? 'any' : value);
  };
  /** The filters that are set, the narrowest first, each with what takes
   * it off (`_loosen`). */
  const loosen = (): {
    label: string;
    take: () => void;
    /** Not one of the filters the filter button counts. */
    uncounted?: boolean;
  }[] => [
    ...(exploreQuality() !== 'any'
      ? [
          {
            label: tr(
              QUALITIES.find(q => q.value === exploreQuality())?.label ?? '',
            ),
            take: () => exploreQuality.set('any'),
          },
        ]
      : []),
    ...(beforeAi()
      ? [
          {
            label: tr('Before generative AI'),
            take: () => exploreBeforeAi.set(false),
          },
        ]
      : []),
    ...(Explore.viewWords(faith(), exploreView())
      ? [{label: tr(exploreView()), take: () => exploreView.set('Any')}]
      : []),
    ...(Explore.formatWords(faith(), exploreFormat())
      ? [{label: tr(exploreFormat()), take: () => exploreFormat.set('Any')}]
      : []),
    ...(!isLive(section()) && mode() !== 'long' && duration() !== 'any'
      ? [
          {
            label: tr(DURATIONS.find(d => d.value === duration())?.label ?? ''),
            take: () => duration.set('any'),
          },
        ]
      : []),
    ...(counted() && shownPeriod() !== 'any'
      ? [
          {
            label: tr(
              PERIODS.find(p => p.value === shownPeriod())?.label ?? '',
            ),
            take: () => period.set('any'),
            uncounted: true,
          },
        ]
      : []),
    ...[inner(), sub()].flatMap((z, i) =>
      z && !zone().mix
        ? [
            {
              label: nameOf(z),
              take: () => {
                innerKey.set(null);
                if (i === 1) subKey.set(null);
              },
              uncounted: true,
            },
          ]
        : [],
    ),
    ...(exploreRegion()
      ? [
          {
            label: tr(REGIONS.find(r => r.gl === exploreRegion())?.label ?? ''),
            take: () => pickRegion(''),
          },
        ]
      : []),
    ...(exploreLanguage() > 0
      ? [
          {
            label: tr(LANGUAGES[exploreLanguage()] ?? ''),
            take: () => pickLanguage(0),
          },
        ]
      : []),
  ];
  /** The faith tradition the zone shown keeps to: the narrowest
   * sub-category's that names one (`exploreTraditionNow`); none for the
   * mixed All. */
  const tradition = () =>
    zone().mix
      ? ''
      : inner()?.tradition || sub()?.tradition || zone().tradition;
  const filtersSet = () => loosen().filter(l => !l.uncounted).length;
  const what = () =>
    [zone(), sub(), inner()].flatMap(z => (z ? [nameOf(z)] : [])).join(' · ');

  /** Shows [next], on its usual order unless the one shown is of the same
   * kind and has it too. */
  const showSection = (next: ExploreSectionId) => {
    const now = section();
    const alike = tabsOf(next) === tabsOf(now) && isLive(next) === isLive(now);
    wandering.set(false);
    section.set(next);
    // The sub-category is kept while the section and the zone stay.
    if (next !== now) {
      subKey.set(null);
      innerKey.set(null);
    }
    if (!alike || !modes().some(m => m.value === mode()))
      mode.set(defaultMode(next));
  };
  const pickZone = (from: ExploreSectionId, index: number) => {
    const next = zonesFor(from)[index];
    if (!next) return;
    if (next.opens) return showSection(next.opens);
    const other =
      next.key !==
      (zonesFor(from).find(z => z.key === picked()[from]) ?? zonesFor(from)[0])
        ?.key;
    // The mixed All is searched anew only when another zone was shown.
    if (next.mix && (other || from !== section())) mixRound.set(mixRound() + 1);
    if (other) {
      subKey.set(null);
      innerKey.set(null);
    }
    picked.set({...picked(), [from]: next.key});
    showSection(from);
  };
  /** Shows what was added at [place]. */
  const open = (place: Place, key: string) => {
    if (place.zone !== undefined) {
      subKey.set(key);
      innerKey.set(null);
      return;
    }
    picked.set({...picked(), [place.section]: key});
    if (place.section !== section()) showSection(place.section);
  };
  const adding = () => {
    const now = dialog();
    return typeof now === 'object' && now && 'add' in now ? now.add : undefined;
  };
  const managing = () => {
    const now = dialog();
    return typeof now === 'object' && now && 'manage' in now ? now : undefined;
  };
  const remove = async (place: Place, zone: Arranged) => {
    const sure = await confirm(
      tr('Delete category'),
      tr('Delete custom category "{0}"?', zone.label),
      tr('Delete'),
      false,
    );
    if (sure) removeZone(place, zone.label);
  };
  /** Opens Add or Manage for [place], called [name]. */
  const extra = (id: 'add' | 'manage', place: Place, name: string) =>
    dialog.set(id === 'add' ? {add: place} : {manage: place, name});
  /** The two buttons after a row of zones or sub-categories. */
  const Extras = (at: {place: Place; name: string}) => (
    <Each of={EXTRAS}>
      {item => (
        <Button
          label={tr(item().zone.label)}
          icon={item().zone.icon}
          iconOnly
          variant="ghost"
          size="sm"
          onPress={() => extra(item().id, at.place, at.name)}
        />
      )}
    </Each>
  );

  const Halves = () => (
    <Chips<'popular' | 'live' | 'wander'>
      segmented
      items={['popular', 'live', 'wander']}
      label={s =>
        tr(s === 'live' ? 'Live' : s === 'wander' ? 'Wander' : 'Videos')
      }
      icon={s =>
        s === 'live' ? 'broadcast' : s === 'wander' ? 'compass' : 'filmReel'
      }
      fill={s => s === 'popular'}
      selected={s =>
        s === 'wander' ? wandering() : !wandering() && s === half()
      }
      onPick={s => (s === 'wander' ? wandering.set(true) : showSection(s))}
    />
  );
  const title = (subtitle: string) => (
    <HeadingLine alone>
      <PageHeading title={tr('Explore')} subtitle={subtitle} minWidth={200} />
      <View>
        <Halves />
      </View>
    </HeadingLine>
  );
  const subtitle = () => {
    const when = tr(PERIODS.find(p => p.value === shownPeriod())?.label ?? '');
    if (zone().mix && mode() === 'popular')
      return tr(
        'All · most watched {0} across the zones, at most 2 per channel',
        when,
      );
    // The country's upcoming streams, whatever the zone
    // (`YouTube.explore`), but in Religion & faith.
    if (mode() === 'liveUpcoming' && !faith()) return tr('Upcoming live');
    const text = tr(MODE_SUBTITLES[mode()]!, what(), when);
    return mode() === 'long' ? `${text} · ${tr('Over 20 minutes')}` : text;
  };
  const wide = () => width() >= WIDE_LAYOUT;
  /** A phone's page: one line of orders, the filters in a dialog. */
  const narrow = () => !tv() && width() > 0 && width() < PHONE_LAYOUT;
  const zoneList = (
    from: ExploreSectionId,
    list: ExploreZone[],
    selected: number,
  ): ZoneListProps => ({
    zones: list,
    selected,
    onPick: i => pickZone(from, i),
    onExtra: id => extra(id, {section: from}, tr(sectionLabel(from))),
    onRemove: z => remove({section: from}, z),
  });
  const halfList = computed(() => zoneList(half(), halfZones(), halfIndex()));
  /** What a row of the orders shows and does. */
  const orders = {
    label: (m: {label: string}) => tr(m.label),
    selected: (m: {value: string}) => m.value === mode(),
    onPick: (m: {value: string}) => mode.set(m.value),
  };
  /** The period and the other filters, each a menu (`_filters`). */
  const Filters = () => (
    <>
      <If when={counted() || hasBeforeAi()}>
        <Choice
          label={tr('Upload date')}
          lead="calendar"
          changed={!counted() && beforeAi()}
          items={whens().map(p => ({value: p.value, title: tr(p.label)}))}
          value={beforeAi() ? BEFORE_AI : shownPeriod()}
          onChange={pickWhen}
        />
      </If>
      <Choice
        label={tr('Type')}
        lead="shapes"
        any
        items={formatsOf(faith()).map(f => ({
          value: f.label,
          title: tr(f.label),
        }))}
        value={
          Explore.formatWords(faith(), exploreFormat())
            ? exploreFormat()
            : 'Any'
        }
        onChange={v => exploreFormat.set(v)}
      />
      <Choice
        label={tr('Viewpoint')}
        lead="eye"
        any
        items={viewsOf(faith()).map(f => ({
          value: f.label,
          title: tr(f.label),
        }))}
        value={
          Explore.viewWords(faith(), exploreView()) ? exploreView() : 'Any'
        }
        onChange={v => exploreView.set(v)}
      />
      <If when={!isLive(section()) && mode() !== 'long'}>
        <Choice
          label={tr('Duration')}
          lead="timer"
          any
          items={DURATIONS.map(d => ({value: d.value, title: tr(d.label)}))}
          value={duration()}
          onChange={v => duration.set(v)}
        />
      </If>
      <Choice
        label={tr('Region')}
        lead="globe"
        any
        items={regionItems()}
        value={exploreRegion() || ANY}
        onChange={v => pickRegion(v === ANY ? '' : v)}
      />
      <Choice
        label={tr('Language')}
        lead="translate"
        any
        items={languageItems()}
        value={String(exploreLanguage())}
        onChange={v => pickLanguage(Number(v))}
      />
      <Choice
        label={tr('Quality')}
        lead="highDefinition"
        any
        items={QUALITIES.map(q => ({value: q.value, title: tr(q.label)}))}
        value={exploreQuality()}
        onChange={v => exploreQuality.set(v)}
      />
      <If when={zone().mix}>
        <Button
          label={tr('Shuffle')}
          glyph={size => (
            <Icon name="arrowsClockwise" size={size} tone="primary" />
          )}
          variant="chip"
          disabled={busy()}
          onPress={() => mixRound.set(mixRound() + 1)}
        />
      </If>
    </>
  );
  /** Whether the list shown is still loading. */
  let busy: () => boolean = () => false;
  const header = () => (
    <View style={{paddingBottom: space.lg}}>
      {title(subtitle())}
      <If when={tabsOf(section())}>
        {tabs => (
          <View style={{gap: 10, paddingBottom: space.xs}}>
            <If when={tabs().length > 1}>
              <FittingSegments
                label={tr('Explore')}
                items={tabs()}
                name={s => tr(sectionLabel(s))}
                value={section()}
                onPick={showSection}
              />
            </If>
            <ChipStrip
              items={zones()}
              label={nameOf}
              icon={z => z.icon}
              selected={z => z === zone()}
              onPick={z => pickZone(section(), zones().indexOf(z))}
              onHold={z =>
                z.custom
                  ? () => (knock(), void remove({section: section()}, z))
                  : undefined
              }
              trailing={
                <Extras
                  place={{section: section()}}
                  name={tr(sectionLabel(section()))}
                />
              }
            />
          </View>
        )}
      </If>
      <If when={!wide()}>
        <ZoneStrip
          {...halfList()}
          onShowAll={i => {
            pickZone(half(), i);
            dialog.set('all');
          }}
        />
      </If>
      <If when={!zone().mix}>
        <View style={{paddingTop: space.xs}}>
          <ChipStrip<ExploreSub | null>
            items={[null, ...zone().subs]}
            label={s => (s ? nameOf(s) : tr('All'))}
            icon={s => (s?.opensLearning ? 'graduationCap' : undefined)}
            selected={s => (s?.key ?? null) === (sub()?.key ?? null)}
            onPick={s => {
              // Videos by language and level, which no search by its words
              // would find.
              if (s?.opensLearning) return navigate({name: 'levelVideos'});
              subKey.set(s?.key ?? null);
              innerKey.set(null);
            }}
            onHold={s =>
              s?.custom ? () => (knock(), void remove(within(), s)) : undefined
            }
            trailing={<Extras place={within()} name={nameOf(zone())} />}
          />
        </View>
      </If>
      <If when={(sub()?.subs ?? []).length > 0}>
        <View style={{paddingTop: space.sm}}>
          <ChipStrip<ExploreSub | null>
            items={[null, ...(sub()?.subs ?? [])]}
            label={s => (s ? nameOf(s) : tr('All {0}', tr(sub()?.label ?? '')))}
            compact
            selected={s => (s?.key ?? null) === (inner()?.key ?? null)}
            onPick={s => innerKey.set(s?.key ?? null)}
          />
        </View>
      </If>
      <View style={{height: space.md}} />
      <If
        when={!narrow() && !tv()}
        else={
          // One line, its filters in a sheet: a phone's, and a TV's, which
          // the remote walks along (docs/TV.md, explore).
          <ChipStrip
            {...orders}
            items={modes()}
            compact
            trailing={
              <View>
                <Button
                  label={
                    filtersSet() > 0
                      ? `${tr('Filters')} (${filtersSet()})`
                      : tr('Filters')
                  }
                  icon="funnel"
                  iconOnly
                  variant={filtersSet() > 0 ? 'primary' : 'ghost'}
                  onPress={() => dialog.set('filters')}
                />
                <If when={filtersSet() > 0}>
                  <View
                    class="bg-destructive"
                    style={{
                      pointerEvents: 'none',
                      position: 'absolute',
                      top: 0,
                      right: 0,
                      minWidth: 16,
                      height: 16,
                      borderRadius: 8,
                      alignItems: 'center',
                    }}
                  >
                    <Text
                      class="text-on-video"
                      style={{fontSize: 11, lineHeight: 16, fontWeight: '600'}}
                    >
                      {String(filtersSet())}
                    </Text>
                  </View>
                </If>
              </View>
            }
          />
        }
      >
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            gap: space.sm,
            alignItems: 'center',
          }}
        >
          <Chips {...orders} items={modes()} segmented />
          <Filters />
        </View>
      </If>
    </View>
  );
  /** The load ran out of time with more to read: scrolling reads no
   * further, Keep looking does (`VideoListLoader.stopped`). */
  const stopped = signal(false);
  /** How many videos the load has looked at, shown or not. */
  const read = signal(0);
  /** YouTube refuses to be asked what videos are spoken in for now. */
  const refused = signal(false);
  const REFUSED =
    'YouTube stopped answering for now. Try again in a few minutes.';
  /** How much further a language is looked for than at first, and for
   * which list. */
  const further = signal({of: '', depth: 0});
  const depth = () => (further().of === baseKey() ? further().depth : 0);
  const listKey = () => `${baseKey()}:${depth()}`;
  /** What the list shown depends on. */
  const baseKey = () =>
    `explore:${queries().join('|')}:${mode()}:${counted() ? period() : ''}:${duration()}:${exploreRegion()}:${exploreLanguage()}:${exploreQuality()}:${beforeAi()}:${language()}:${tradition()}`;
  /** The list last asked for: asked for again, it is searched anew. */
  let asked = '';
  // Coming back from Wander shows the list kept, not a new search.
  effect(() => {
    if (wandering()) asked = '';
  });
  /** Videos left out: "Not interested", and for finding more in the mixed
   * "All", what was watched or shows on the home page. A stream goes on
   * after it was watched. */
  const leftOut = () => [
    ...notInterested().videos,
    ...(zone().mix && !isLive(section())
      ? [...history().map(e => e.video.id), ...forYou().videos.map(v => v.id)]
      : []),
  ];
  /** A page of the zone shown under the filters. */
  const explore = async (continuation: string | null) => {
    const key = listKey();
    const anew = !continuation && asked === key;
    if (!continuation) asked = key;
    const page = await YouTube.explore(
      queries(),
      mode(),
      // The chosen time counts for Popular and Long videos only; Frontier's
      // Selected keeps to the past year.
      counted()
        ? period()
        : section() === 'frontier' && mode() === 'curated' && !beforeAi()
          ? 'year'
          : 'auto',
      continuation,
      language(),
      tradition(),
      {
        duration: isLive(section()) || mode() === 'long' ? 'any' : duration(),
        region: (inner() ?? sub())?.local
          ? Explore.country(exploreRegion(), exploreLanguage(), language())
          : exploreRegion(),
        spoken: exploreLanguage(),
        quality: exploreQuality(),
        beforeAi: beforeAi(),
        ask: mode() === 'forYou' || mode() === 'fresh' ? forYouAsk() : null,
        faith: faith(),
        wider: wider(),
        own: own(),
        leftOut: leftOut(),
        anew,
        depth: depth(),
      },
    );
    // Another list was opened meanwhile.
    if (listKey() !== key) return page;
    stopped.set(page.stopped);
    read.set((continuation ? read() : 0) + page.read);
    refused.set(page.refused);
    return page;
  };
  /** The language only its videos are shown of; empty for any. */
  const spoken = () =>
    exploreLanguage() > 0 ? tr(LANGUAGES[exploreLanguage()] ?? '') : '';
  /** What a load that stopped looked over, and what can be done. */
  const lookedFor = () =>
    refused()
      ? tr(REFUSED)
      : spoken() && read() > 0
        ? tr('Checked {0} videos. Keep looking, or loosen a filter.', read())
        : tr('Keep looking, or loosen a filter.');
  /** Why no video is shown. */
  const nothing = () => {
    if (spoken() && read() > 0)
      return {
        icon: 'translate' as const,
        title: tr('Checked {0} videos, none in {1}', read(), spoken()),
        detail: refused()
          ? tr(REFUSED)
          : tr(
              'Keep looking further, or try another category or a wider duration and region',
            ),
      };
    if (stopped())
      return {
        icon: 'compass' as const,
        title: tr('Nothing found with these filters yet'),
        detail: lookedFor(),
      };
    const none = isLive(section())
      ? 'No live streams in this category right now'
      : 'No videos in this category right now';
    return {
      icon: 'compass' as const,
      title: tr(MODE_EMPTY[mode()] ?? none),
      // Found but all hidden reads differently from nothing found.
      detail:
        read() > 0
          ? tr(
              '{0} were found, and your filters and settings left all of them out',
              read(),
            )
          : undefined,
    };
  };
  /** Keep looking, and a chip for each filter set that takes it off. */
  const loosenOrGoOn = (goOn?: () => void) => (
    <Chips
      items={loosen()}
      label={l => tr('Without {0}', l.label)}
      icon={() => 'x'}
      iconTone="primary"
      selected={() => false}
      onPick={l => l.take()}
      trailing={
        goOn ? (
          <Button
            label={tr('Keep looking')}
            icon="magnifyingGlass"
            onPress={goOn}
          />
        ) : undefined
      }
    />
  );
  const keepLooking = () => stopped.set(false);
  /** The list's own paging, once it is made. */
  let paging: {hasMore: () => boolean; more: () => void} | undefined;
  /** What Keep looking does where no video is shown: goes on with a load
   * that stopped, looks for the language further down, or reads the next
   * page. */
  const goOnFromNothing = () => {
    if (stopped()) return keepLooking;
    if (spoken() && read() > 0)
      return () =>
        further.set({
          of: baseKey(),
          // The check gives up after 240 videos at first, then twice, ...
          depth: Math.max(depth() + 1, Math.floor(read() / 240)),
        });
    return paging?.hasMore() ? paging.more : undefined;
  };
  const feed = () => (
    <If
      when={!wandering()}
      else={
        <WanderView
          header={title(
            tr('Wander · one video at a time from collections people made'),
          )}
          onOpen={props.onOpen}
        />
      }
    >
      <Feed
        rules={zone().mix ? 'mixed' : faith() ? 'faith' : 'feed'}
        key={listKey()}
        first={() => explore(null)}
        next={(page, continuation) =>
          continuation && page < MAX_PAGES ? explore(continuation) : null
        }
        onOpen={props.onOpen}
        header={(_, loading) => {
          busy = loading;
          return header();
        }}
        halt={stopped}
        paging={p => (paging = p)}
        rest={shown => (
          <If when={stopped() && shown > 0}>
            <View style={{padding: space.lg, gap: space.sm}}>
              <Text
                class="text-foreground"
                style={{fontSize: type.body, fontWeight: '600'}}
              >
                {tr('Only {0} found with these filters so far', shown)}
              </Text>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption}}
              >
                {lookedFor()}
              </Text>
              {loosenOrGoOn(keepLooking)}
            </View>
          </If>
        )}
        empty={
          <Notice {...nothing()} extra={loosenOrGoOn(goOnFromNothing())} />
        }
      />
    </If>
  );
  // Made once: with the column shown or folded away it is the same list,
  // which made anew would be asked for again.
  const page = untracked(feed);
  return (
    <View style={{flex: 1}} onLayout={e => measure(e.bounds.size.width)}>
      {/* Wander has no categories: it takes the whole page. */}
      <If when={wide() && !wandering()} else={page}>
        <SideRail
          width={railWidth()}
          min={RAIL_MIN}
          max={RAIL_MAX}
          label={tr('All categories')}
          onResize={useRailWidth}
          rail={<ZoneRail {...halfList()} />}
        >
          {page}
        </SideRail>
      </If>
      <If when={adding()}>
        {place => (
          <AddZone
            place={place()}
            onClose={added => {
              dialog.set(null);
              if (added) open(added.place, added.key);
            }}
          />
        )}
      </If>
      <If when={dialog() === 'filters'}>
        <Modal
          open
          title={tr('Filters')}
          onClose={() => dialog.set(null)}
          actions={
            <Button
              label={tr('Close')}
              variant="ghost"
              onPress={() => dismiss(() => dialog.set(null))}
            />
          }
        >
          <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
            <Filters />
          </View>
        </Modal>
      </If>
      <If when={managing()}>
        {it => (
          <ManageZones
            place={it().manage}
            name={it().name}
            onClose={() => dialog.set(null)}
          />
        )}
      </If>
      <If when={dialog() === 'all'}>
        <Modal
          open
          width={560}
          title={tr('All categories')}
          onClose={() => dialog.set(null)}
        >
          <Scroll smoothWheel={smoothWheel()} style={{maxHeight: 440}}>
            <View style={{flexDirection: 'row', flexWrap: 'wrap'}}>
              <Each of={halfZones()}>
                {(z, i) => (
                  <TileItem
                    zone={z()}
                    label={nameOf(z())}
                    selected={i() === halfIndex()}
                    onPress={() => {
                      dialog.set(null);
                      pickZone(half(), i());
                    }}
                  />
                )}
              </Each>
              <Each of={EXTRAS}>
                {e => (
                  <TileItem
                    zone={e().zone}
                    label={tr(e().zone.label)}
                    selected={false}
                    onPress={() =>
                      extra(e().id, {section: half()}, tr(sectionLabel(half())))
                    }
                  />
                )}
              </Each>
            </View>
          </Scroll>
        </Modal>
      </If>
    </View>
  );
}
