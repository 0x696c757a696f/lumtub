// How the app's menus and lists of choices look, as the Flutter app's
// `showMenu`, `PopupMenuButton`, `MenuAnchor` and `pickFromSheet`: a popup
// at what opened it, or a sheet of large rows from the bottom.
import {context, Text, View} from 'nsh';
import type {SelectEntry, SelectGroup} from 'nsh/base';
import {isPhone, touchFirst} from '../app/form';
import {tr} from '../app/l10n';
import {tv, TV} from '../app/tv';
import {labelWidth} from './FittingTabs';
import {Icon} from './Icon';
import {liquidGlass, liquidStyle} from './liquid';
import {m3Look} from './m3';
import {fingers, moving, space, STATE_LAYER, type} from './tokens';

/** The height of a popup's rows, and of those with a tick before them. */
const ROW = 48;
const TICK_ROW = 56;
/** The small rows of a list over the video, under a mouse. */
const VIDEO_ROW = 36;
/** A sheet's rows on a phone; a TV's are as tall as its other stops. */
const SHEET_ROW = 52;

/** The least width of a popup (`_kMenuMinWidth`). */
const LEAST_WIDTH = 112;

/** The icon before a row's words, and what is between them. */
const LEAD = 24;
const LEAD_GAP = 16;

/** A sheet's grabber, and the room round it: a finger's 48 points high. */
const GRABBER = {width: 32, height: 4, around: 22};

/** Whether menus come up as sheets: on a phone, and on a TV, whose remote
 * walks large rows more easily than a small menu. */
export const asSheet = () => tv() || isPhone();

/** The words of a list that opens something, as a page's own. */
const WORDS = {fontSize: type.body, lineHeight: 20, fontWeight: '600'} as const;

/** A menu's popup surface: nsh-m3's (its surface container, a 16-point
 * corner) in the Legacy look, else the app's; [size] its padding, limits
 * and the corner it grows from. */
export function popupSurface(size: string): string {
  const move = moving('transition-[opacity,transform] duration-300 ease-out');
  return m3Look()
    ? `bg-m3-surface-container border border-border rounded-2xl shadow-lg ${move} ${size}`
    : `bg-popover border border-border rounded-(--radius-lg) shadow-lg ${move} ${size}`;
}

/** Over that surface's own look: Liquid Glass in a glass skin where the
 * system draws it. */
export const popupGlass = () => (liquidGlass() ? liquidStyle(true) : {});

/** A popup coming out of its anchor and going (`PopupMenuButton`: it
 * grows from the corner over its button as it fades in, and only fades
 * out, in two thirds of the time). Sheets slide by themselves and take
 * neither. */
export const POPUP_MOTION = {
  popupStartingClass: 'opacity-0 scale-75',
  popupEndingClass: 'opacity-0 duration-200',
};

/** The bar at the top of a sheet by which a finger pulls it down. */
export const GRABBER_LOOK = {
  style: {
    alignSelf: 'center' as const,
    paddingVertical: GRABBER.around,
    paddingHorizontal: GRABBER.around,
  },
  bar: () => (
    <View
      class="bg-muted-foreground rounded-full"
      style={{width: GRABBER.width, height: GRABBER.height}}
    />
  ),
};

/** The dimming behind a sheet from the bottom (`showModalBottomSheet`). */
export const SHEET_SCRIM = 0.32;

/** A sheet of rows (`pickFromSheet`): to a TV's safe area, else to the
 * screen's edges, at most 70 % of its height. */
const sheetLook = () => ({
  presentation: 'sheet' as const,
  popupClass: 'bg-dialog border border-border rounded-t-(--radius-dialog)',
  popupStyle: {
    maxHeight: '70%' as const,
    paddingBottom: tv() ? space.sm : ('env(safe-area-inset-bottom)' as const),
    ...(tv() ? {left: TV.safeX, right: TV.safeX, bottom: TV.safeY} : {}),
  },
  backdropClass: 'bg-scrim/54',
});

/** How a `Menu` or a `ContextMenu` looks, as a [sheet] or as a popup
 * growing from its [origin]; its children go in a `MenuBody`. */
export const menuLook = (sheet: boolean, origin = 'origin-top-right') =>
  sheet
    ? {
        ...sheetLook(),
        grabber: true,
        grabberStyle: GRABBER_LOOK.style,
        grabberContent: <GRABBER_LOOK.bar />,
        grabberAccessibilityLabel: tr('Close'),
      }
    : {
        presentation: 'popover' as const,
        popupClass: popupSurface(`${m3Look() ? 'p-1' : 'py-2'} ${origin}`),
        popupStyle: {minWidth: LEAST_WIDTH, maxWidth: 320, ...popupGlass()},
        ...POPUP_MOTION,
      };

/** Whether the items made under it are a sheet's rows. */
export const InSheet = context(false);

/** What a sheet is about, over its rows. */
export function SheetTitle(props: {title: string}) {
  return (
    <Text
      class="text-foreground"
      style={{
        fontSize: type.title,
        lineHeight: 24,
        fontWeight: '600',
        paddingHorizontal: space.xl,
        paddingBottom: space.sm,
      }}
    >
      {props.title}
    </Text>
  );
}

/** The class and the style of a menu's row, in a [sheet] or a popup. */
export const rowClass = (sheet: boolean) =>
  `group flex-row items-center ${STATE_LAYER} disabled:opacity-38 ${
    sheet
      ? tv()
        ? 'focus:bg-foreground/20'
        : 'focus:bg-foreground/8'
      : `focus:bg-foreground/8 ${m3Look() ? 'rounded-xl' : ''}`
  }`;
export const rowStyle = (sheet: boolean, tick = false) => ({
  minHeight: sheet ? (tv() ? TV.focusMin : SHEET_ROW) : tick ? TICK_ROW : ROW,
  gap: LEAD_GAP,
  paddingStart: sheet ? space.lg : space.md,
  paddingEnd: sheet ? space.xl : space.md,
});

/** The words of a row in the menu's type: a page's in a sheet, and in a
 * popup a button's, smaller after an icon ([dense]). */
export function RowWords(props: {text: string; dense?: boolean}) {
  const sheet = InSheet();
  return (
    <Text
      class={
        sheet
          ? 'text-foreground group-selected:text-selected-foreground group-checked:text-selected-foreground'
          : 'text-popover-foreground'
      }
      style={{
        flexShrink: 1,
        ...(sheet
          ? {fontSize: type.title, lineHeight: 24}
          : {...WORDS, ...(props.dense ? {fontSize: 13} : {})}),
      }}
    >
      {props.text}
    </Text>
  );
}

/** The place of a row's icon: its words start at the same line whether it
 * has one or not. */
export const LEAD_SLOT = {width: LEAD, alignItems: 'flex-start'} as const;

/** How a choice stands in its list: with a page's own menus, among an
 * option chip's values (closer together, the one chosen dimmed, as there
 * is nothing to pick in it), over the video (small and white on dark
 * glass), or in a sheet. */
type Kind = 'menu' | 'option' | 'video' | 'sheet';

/** The tick of each kind, its column, and the row round it. */
const TICK = {
  menu: {size: LEAD, slot: LEAD, gap: LEAD_GAP, tone: 'muted-foreground'},
  option: {size: 18, slot: 18, gap: space.md, tone: 'muted-foreground'},
  video: {size: 16, slot: 22, gap: 0, tone: 'on-video'},
  sheet: {size: LEAD, slot: LEAD, gap: LEAD_GAP, tone: 'selected-foreground'},
} as const;

/** One choice of a list or a menu: a tick on the one chosen, its title,
 * and under it in small type its [detail]. */
export function PickRow(props: {title: string; detail?: string; kind: Kind}) {
  const tick = TICK[props.kind];
  return (
    <View
      class={props.kind === 'option' ? 'group-selected:opacity-38' : ''}
      style={{
        flexShrink: 1,
        flexDirection: 'row',
        alignItems: 'center',
        gap: tick.gap,
      }}
    >
      <View
        class="opacity-0 group-selected:opacity-100 group-checked:opacity-100"
        style={{width: tick.slot, alignItems: 'flex-start'}}
      >
        <Icon name="check" size={tick.size} tone={tick.tone} />
      </View>
      <View style={{flexShrink: 1}}>
        <If
          when={props.kind === 'video'}
          else={<RowWords text={props.title} />}
        >
          <Text
            class="text-on-video group-selected:font-semibold"
            style={{fontSize: type.caption, lineHeight: 16}}
          >
            {props.title}
          </Text>
        </If>
        <If when={props.detail}>
          {detail => (
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption, lineHeight: 16}}
            >
              {detail()}
            </Text>
          )}
        </If>
      </View>
    </View>
  );
}

/** The list of a `Select`. */
interface Pick<Item> {
  items: Item[];
  /** What is chosen, over a sheet's rows. */
  label: string;
  /** Comes up as a sheet on a phone too, not only on a TV. */
  sheet?: boolean;
  /** How it stands as a popup. */
  kind?: Exclude<Kind, 'sheet'>;
  searchable?: boolean;
}

/** The steps a menu's width goes in, and the widest one (`showMenu`). */
const WIDTH_STEP = 56;
const MOST_WIDTH = 5 * WIDTH_STEP;

/** The width of a popup of [items]: its rows are made as they come into
 * view and tell none, so it is reckoned from their words. */
function popupWidth(kind: Kind, items: {title: string; detail?: string}[]) {
  const tick = TICK[kind];
  let words = 0;
  for (const {title, detail} of items)
    words = Math.max(
      words,
      labelWidth(title),
      (labelWidth(detail ?? '') * type.caption) / type.body,
    );
  const width = words + tick.slot + tick.gap + 2 * space.lg;
  return kind === 'menu'
    ? Math.min(Math.ceil(width / WIDTH_STEP) * WIDTH_STEP, MOST_WIDTH)
    : Math.max(LEAST_WIDTH, Math.min(width, 360));
}

/** The popup and the rows of each kind of list. */
function popupPick(
  kind: Exclude<Kind, 'sheet'>,
  items: {title: string; detail?: string}[],
) {
  const inset = kind === 'option' || m3Look() ? 'p-1' : 'py-2';
  const video = kind === 'video';
  return {
    presentation: 'popover' as const,
    popupClass: video
      ? `bg-glass/92 rounded-(--radius) shadow-lg py-1.5 max-h-130 origin-bottom ${moving('transition-[opacity,transform] duration-300 ease-out')}`
      : popupSurface(`${inset} max-h-130 origin-top`),
    popupStyle: {
      width: popupWidth(kind, items),
      ...(video ? {} : popupGlass()),
    },
    backdropClass: undefined,
    ...POPUP_MOTION,
    itemClass: video
      ? 'group flex-row items-center hover:bg-on-video/10 focus:bg-on-video/15 disabled:opacity-38'
      : `${rowClass(false)} ${kind === 'option' ? 'rounded-(--radius)' : ''}`,
    itemStyle: video
      ? {
          minHeight: fingers() ? ROW : VIDEO_ROW,
          paddingStart: space.md,
          paddingEnd: space.lg,
        }
      : rowStyle(false, kind === 'menu'),
  };
}

/** How a `Select` looks and what it lists: a popup at its trigger, or on
 * a TV, and on a phone where it asks for one, a sheet of large rows. */
export function pickLook<Item extends {title: string; detail?: string}>(
  pick: Pick<Item>,
) {
  const sheet = tv() || (!!pick.sheet && isPhone());
  const kind = pick.kind ?? 'menu';
  return {
    // A list's one section has the sheet's title for its heading; one with
    // a search field has that at its top.
    items:
      sheet && !pick.searchable
        ? pick.items.map(item => ({...item, group: pick.label}))
        : pick.items,
    ...(sheet
      ? {
          ...sheetLook(),
          itemClass: `${rowClass(true)} selected:bg-selected`,
          itemStyle: rowStyle(true),
        }
      : popupPick(kind, pick.items)),
    searchClass: `text-foreground bg-field border border-input rounded-(--radius) px-3 m-2 ${touchFirst ? 'h-11' : 'h-8'}`,
    renderGroup: (group: SelectGroup) => (
      <View>
        <View style={GRABBER_LOOK.style}>
          <GRABBER_LOOK.bar />
        </View>
        <SheetTitle title={group.title} />
      </View>
    ),
    renderItem: (entry: SelectEntry) => (
      <InSheet.Provider value={sheet}>
        <PickRow
          title={entry.title}
          detail={pick.items[entry.index]?.detail}
          kind={sheet ? 'sheet' : kind}
        />
      </InSheet.Provider>
    ),
  };
}
