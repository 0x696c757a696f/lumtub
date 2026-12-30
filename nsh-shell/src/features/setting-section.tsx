// The sections of a settings page (lib/widgets/settings_section.dart): the
// column its cards stand in, the names over them, the notes between them.
import {
  computed,
  context,
  type JSX,
  List,
  signal,
  Text,
  token,
  untracked,
  View,
  windowSize,
} from 'nsh';
import {firstFrameDrawn} from '../app/first-frame';
import {grown} from '../app/form';
import {tr} from '../app/l10n';
import {scrollKeys} from '../app/page-scroll';
import {tv} from '../app/tv';
import {Icon, smoothWheel, space, tint, type} from '../ui';

/** One setting: its name, for the search, and its row. */
export interface Entry {
  title: string;
  /** Other words it is found by. */
  words?: string;
  /** The English its title is made from, where that is a pattern filled in
   * (`Disable {0}`): what `SECTIONS` names it by. */
  key?: string;
  /** Where it stands among the cards: a `heading` over the next card, a
   * `note` under the card before it, `own` on the page with no card around
   * it (it draws its own), `wide` as that but across the whole page (a grid
   * of pictures), or a `gap`, which only ends the card. A row in a card has
   * none. */
  kind?: 'heading' | 'note' | 'own' | 'wide' | 'gap';
  /** What tells it from the page's others, where its title does not. A row
   * keeps its view for as long as the page has one of that name, so [row]
   * reads what may change as it draws, and is not made again for it. */
  id?: string;
  row: () => JSX.Element;
}

/** The list of groups' width beside a group's rows. */
export const SIDE_WIDTH = 272;
/** The widest a column of rows grows, its sides included: past it a switch
 * would sit far from the name it belongs to. A TV's takes the width it has. */
const COLUMN = 760;
/** From this width a row shows the choice made at its end. */
const VALUE_BESIDE = 480;
/** Where a row's name starts from its card's edge: the row's padding, its
 * icon and the gap after it. */
const NAME_START = 56;
/** How tall a row of a long list is likely to be, before it is measured. */
const ROW_ESTIMATE = 57;

/** The gap at the sides of a column of sections. */
export const gutter = () => (windowSize().width >= 600 ? space.xl : space.lg);

/** How wide the page around draws its rows' side: each page has its own, as
 * those under it stay laid out. */
const PaneWidth = context<() => number>(() => windowSize().width);

/** The last width laid out, which the next page starts from. */
let lastPane = 0;

/** Holds the scrolling rows of a page, or of its rows' side. */
export function RowsPane(props: {children?: JSX.Element}) {
  const width = signal(lastPane);
  return (
    <View
      style={{flex: 1}}
      onLayout={e => {
        lastPane = e.bounds.size.width;
        width.set(lastPane);
      }}
    >
      <PaneWidth.Provider value={width}>{props.children}</PaneWidth.Provider>
    </View>
  );
}

/** Whether a row of the page's cards is wide enough to show its choice
 * beside its name. Called in the row's body. */
export function valueBeside(): () => boolean {
  const pane = PaneWidth();
  return () =>
    (tv() ? pane() : Math.min(COLUMN, pane())) - 2 * gutter() >=
    grown(VALUE_BESIDE, 2);
}

/** A column of sections: at the start of the page, or in its middle on a
 * page of its own (`SettingsColumn`); [wide] across the page. */
export function SettingsColumn(props: {
  centered?: boolean;
  wide?: boolean;
  /** The room under it. */
  gap?: number;
  children?: JSX.Element;
}) {
  return (
    <View
      style={{
        width: '100%',
        maxWidth: tv() || props.wide ? undefined : COLUMN,
        alignSelf: props.centered ? 'center' : 'flex-start',
        paddingHorizontal: gutter(),
        marginBottom: props.gap,
      }}
    >
      {props.children}
    </View>
  );
}

/** The name over a card (`SettingsHeading`). */
export function SectionHeading(props: {text: string}) {
  return (
    <Text
      role="header"
      class="text-muted-foreground"
      style={{
        fontSize: type.body,
        lineHeight: 20,
        fontWeight: '600',
        paddingHorizontal: space.xs,
      }}
    >
      {props.text}
    </Text>
  );
}

/** Quiet words on the page itself that explain the card over them, with
 * the mark of a tip unless they are [plain] (`SettingsNote`). */
export function SectionNote(props: {text: string; plain?: boolean}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        gap: space.sm,
        paddingHorizontal: space.xs,
      }}
    >
      <If when={!props.plain}>
        <View style={{paddingTop: 1}}>
          <Icon name="info" size={16} tone="muted-foreground" />
        </View>
      </If>
      <Text
        class="text-muted-foreground"
        style={{flex: 1, fontSize: type.caption, lineHeight: 18}}
      >
        {props.text}
      </Text>
    </View>
  );
}

export function headerEntry(title: string): Entry {
  return {title, kind: 'heading', row: () => <SectionHeading text={title} />};
}

export function tipEntry(text: () => string): Entry {
  return {
    title: '',
    id: text(),
    kind: 'note',
    row: () => <SectionNote text={text()} />,
  };
}

/** Plain words on the page: over a card, or where it would have no rows. */
export function emptyEntry(text: string): Entry {
  return {
    title: '',
    id: text,
    kind: 'note',
    row: () => <SectionNote plain text={text} />,
  };
}

/** A card of settings: a wash of the page's colour inside a hairline. The
 * skin's page shows through, so the card groups its rows without standing
 * on the page as a block of another colour; a skin made for contrast has
 * it solid. One translucent fill, no layer of its own. */
export function RowCard(props: {children?: JSX.Element}) {
  return (
    <View
      style={{
        overflow: 'hidden',
        borderWidth: 1,
        borderColor: token('group-line'),
        borderRadius: token('group-radius'),
        backgroundColor: token('group'),
      }}
    >
      {/* A row is a point taller than what it shows, for the hairline of the
        one after it; the last has none. */}
      <View style={{marginBottom: -1}}>{props.children}</View>
    </View>
  );
}

/** The hairline between two rows of a card, on the last point of the upper
 * one, from [start] on. */
function RowLine(props: {start: number; under?: boolean}) {
  return (
    <View
      style={{
        position: 'absolute',
        ...(props.under ? {bottom: 0} : {top: 0}),
        start: props.start,
        end: space.lg,
        height: 1,
        backgroundColor: tint('border', 0.6),
      }}
    />
  );
}

/** A card's row, under the hairline that parts it from the one before unless
 * it is the [first]; the line starts at the rows' names, or at [start]. A
 * row that shows nothing lays its line on the line before it, and none is
 * drawn twice. */
export function LinedRow(props: {
  start?: number;
  first?: boolean;
  children?: JSX.Element;
}) {
  return (
    <View style={props.first ? {} : {marginTop: -1, paddingTop: 1}}>
      <If when={!props.first}>
        <RowLine start={props.start ?? NAME_START} />
      </If>
      {props.children}
    </View>
  );
}

/** An entry under a name no other of its page has. */
interface Named {
  id: string;
  entry: Entry;
}

/** What a page shows from top to bottom: cards of [rows], and between them
 * what stands on the page itself. */
interface Block {
  id: string;
  own?: Entry;
  rows: Named[];
}

/** [entries] in the blocks they are shown in, read once from first to last:
 * rows that follow each other share a card, and a heading, a note, a gap or
 * a row with a card of its own ends it. */
function blocks(entries: Entry[]): Block[] {
  const found: Block[] = [];
  const times = new Map<string, number>();
  let card: Named[] | undefined;
  for (const entry of entries) {
    const name = `${entry.kind ?? ''} ${entry.id ?? entry.title}`;
    const before = times.get(name) ?? 0;
    times.set(name, before + 1);
    const id = `${name} ${before}`;
    if (entry.kind) {
      card = undefined;
      if (entry.kind !== 'gap') found.push({id, own: entry, rows: []});
    } else {
      if (!card) {
        card = [];
        found.push({id: `card ${id}`, rows: card});
      }
      card.push({id, entry});
    }
  }
  return found;
}

const kindOf = (block: Block) => block.own?.kind ?? 'card';

/** The gap between [block] and [next] (`sectioned`, `CategoryRows`): a name
 * stands close over its card and a note close under it, and cards without
 * a name closer together than sections, unless the page is [apart]. */
function gapUnder(block: Block, next?: Block, apart?: boolean): number {
  if (!next) return 0;
  if (kindOf(block) === 'heading') return space.sm;
  if (kindOf(block) === 'wide') return space.lg;
  if (kindOf(next) === 'note') return space.sm;
  if (kindOf(block) === 'note') return space.lg;
  return apart || kindOf(next) === 'heading' ? space.xl : space.md;
}

/** The first of [all] that fill the window. */
function onScreen(all: Block[]): Block[] {
  let room = untracked(windowSize).height;
  const end = all.findIndex(block => {
    if (room <= 0) return true;
    room -= Math.max(1, block.rows.length) * ROW_ESTIMATE;
    return false;
  });
  return end < 0 ? all : all.slice(0, end);
}

/** A page of settings that lies over the one it was opened from: a phone's
 * `category`, or the page behind one row (`sub`). Its column stands in the
 * window's middle. */
export type OpenedPage = 'category' | 'sub';

/** [entries] in their cards, on a page of their [own] or beside the groups.
 * A `sub` page keeps its cards further apart and parts its rows with lines
 * across the card (`sectioned`); it stands at the page's [start] where the
 * page has more than a column. */
export function Rows(props: {
  entries: Entry[];
  own?: OpenedPage;
  start?: boolean;
}) {
  const sub = () => props.own === 'sub';
  const all = computed(() => blocks(props.entries));
  const drawn = firstFrameDrawn();
  const shown = () => (drawn() ? all() : onScreen(all()));
  return (
    <>
      <If when={props.entries.length === 0}>
        <View style={{padding: space.xxl, alignItems: 'center'}}>
          <Text class="text-muted-foreground" style={{fontSize: type.body}}>
            {tr('No matching settings')}
          </Text>
        </View>
      </If>
      <Each of={shown()} key={block => block.id}>
        {(block, at) => (
          <SettingsColumn
            wide={kindOf(block()) === 'wide'}
            centered={!!props.own && !props.start}
            gap={gapUnder(block(), all()[at() + 1], sub())}
          >
            <If
              when={block().own}
              else={
                <RowCard>
                  <Each of={block().rows} key={row => row.id}>
                    {(row, i) => (
                      <LinedRow
                        first={i() === 0}
                        start={sub() ? space.lg : undefined}
                      >
                        {untracked(() => row().entry.row())}
                      </LinedRow>
                    )}
                  </Each>
                </RowCard>
              }
            >
              {untracked(() => block().own?.row())}
            </If>
          </SettingsColumn>
        )}
      </Each>
    </>
  );
}

/** One of a page's rows, or what stands between its cards, as `LongRows`
 * lists it. */
interface Line {
  id: string;
  entry: Entry;
  /** Where it stands in its card; none on the page itself. */
  card?: {first: boolean; last: boolean};
  /** The room under it. */
  gap: number;
}

function lines(entries: Entry[]): Line[] {
  const all = blocks(entries);
  return all.flatMap(({id, own, rows}, at) => {
    const gap = gapUnder(all[at]!, all[at + 1], true);
    if (own) return [{id, entry: own, gap}];
    return rows.map((row, i) => {
      const last = i === rows.length - 1;
      return {
        ...row,
        card: {first: i === 0, last},
        gap: last ? gap : 0,
      };
    });
  });
}

/** The part of a card one row fills. Its edge is a whole card's, longer
 * than the row where the card goes on and cut off there. */
function CardPart(props: {
  first: boolean;
  last: boolean;
  children?: JSX.Element;
}) {
  const radius = () => token('group-radius');
  const past = (end: boolean) => (end ? 0 : -radius() - 1);
  return (
    <View style={{overflow: 'hidden'}}>
      <View
        style={{
          position: 'absolute',
          left: 0,
          right: 0,
          top: past(props.first),
          bottom: past(props.last),
          borderWidth: 1,
          borderColor: token('group-line'),
          borderRadius: radius(),
          backgroundColor: token('group'),
        }}
      />
      <View
        style={{
          marginHorizontal: 1,
          marginTop: props.first ? 1 : 0,
        }}
      >
        {props.children}
        <If when={!props.last}>
          <RowLine under start={space.lg} />
        </If>
      </View>
    </View>
  );
}

/** [entries] as `Rows` draws them on a `sub` page, where they may be
 * hundreds: only the ones on screen are built. */
export function LongRows(props: {entries: Entry[]}) {
  return (
    <RowsPane>
      <List
        smoothWheel={smoothWheel()}
        each={lines(props.entries)}
        keyExtractor={line => line.id}
        estimatedItemSize={ROW_ESTIMATE}
        style={{flex: 1}}
        contentStyle={{paddingTop: space.md, paddingBottom: space.xxl}}
        {...scrollKeys()}
      >
        {line => {
          // Built again only when the cell takes another entry, not each time
          // the page's entries are made anew.
          const id = computed(() => line().id);
          const row = () => {
            id();
            return untracked(() => line().entry.row());
          };
          return (
            <SettingsColumn centered gap={line().gap}>
              <If when={line().card} else={row()}>
                {card => (
                  <CardPart first={card().first} last={card().last}>
                    {row()}
                  </CardPart>
                )}
              </If>
            </SettingsColumn>
          );
        }}
      </List>
    </RowsPane>
  );
}
