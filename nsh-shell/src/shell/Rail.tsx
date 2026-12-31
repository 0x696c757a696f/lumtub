import {Scroll, Text, token, View, type ViewRef} from 'nsh';
import {createGlide, type Glide} from '../ui/Glide';
import {
  markedSection,
  navigate,
  page,
  sectionOf,
  type Section,
} from '../app/nav';
import {
  Chips,
  FillIcon,
  type IconName,
  type IconTone,
  moving,
  Pressable,
  skinSurface,
  smoothWheel,
  space,
  Surface,
  type,
} from '../ui';
import {liquidGlass, liquidStyle} from '../ui/liquid';
import {pressScale} from '../ui/press-scale';
import {tr} from '../app/l10n';
import {tick} from '../app/haptics';
import {selectSection} from '../app/page-scroll';
import {sideScrolled} from '../app/wheel-back';
import {railIconsOnly} from '../app/looks';
import {learningMode} from '../app/preferences';

interface RailEntry {
  section: Section;
  icon: IconName;
  label: string;
}

/** The rail's entries: the Flutter app's `_destinations` (lib/ui/app_shell.dart). */
export const RAIL_ENTRIES: RailEntry[] = [
  {section: 'home', icon: 'house', label: 'Home'},
  {section: 'explore', icon: 'compass', label: 'Explore'},
  {section: 'subscriptions', icon: 'stack', label: 'Subscriptions'},
  {section: 'history', icon: 'clockCounterClockwise', label: 'History'},
  {section: 'playlists', icon: 'filmReel', label: 'Playlist'},
  {section: 'downloads', icon: 'arrowCircleDown', label: 'Downloads'},
  {section: 'learning', icon: 'graduationCap', label: 'Learning'},
];

/** The entries shown: Learning only while learning mode is on
 * (`learningOn`). */
export const shown = (entries: RailEntry[]) =>
  entries.filter(e => e.section !== 'learning' || learningMode());

/** The pages under the bottom bar's Library tab (`_library`). */
const LIBRARY: Section[] = ['history', 'playlists', 'downloads'];

/** The bottom bar has room for four: the library pages share one tab
 * (`_bottomDestinations`). */
const BOTTOM_ENTRIES: RailEntry[] = [
  ...RAIL_ENTRIES.filter(e => !LIBRARY.includes(e.section)),
  {section: 'history', icon: 'bookOpen', label: 'Library'},
];

let lastLibrary: Section = 'history';

/** The width of the rail, in points, with the page names (the skin's own
 * rail or Material's) and without. */
const namedWidth = () => token('rail-width');
const NARROW_RAIL_WIDTH = 56;
/** The smallest a name gets, over its own size, to stand whole. */
const SMALLEST_LABEL = 0.6;

function isLibrary(section: Section | null): boolean {
  return section !== null && LIBRARY.includes(section);
}

/** The bar as a pill of glass over the skin's picture. */
const GLASS_BAR = {
  marginHorizontal: space.md,
  marginBottom: space.xs,
  borderRadius: 28,
} as const;

/** The bottom bar is that pill. */
const glassBar = () => liquidGlass() && token('tabs-top') !== 1;

/** Whether the skin draws its own rail (`Skin.drawsRail`), which is wider
 * than Material's; Flutter's skin chrome has no travelling mark. */
const skinRail = () => Number(token('rail-width')) > 76;

function Entry(props: {entry: RailEntry; bottom: boolean; glide: Glide}) {
  const library = () => props.bottom && props.entry.label === 'Library';
  // The bottom bar always marks a tab: Home where no other fits
  // (`_bottomIndex`).
  const marked = () => markedSection() ?? (props.bottom ? 'home' : null);
  const selected = () =>
    library() ? isLibrary(marked()) : marked() === props.entry.section;
  const named = () => props.bottom || !railIconsOnly();
  const go = () => {
    // The bottom bar's taps are felt when they change the tab
    // (`_selectBottom`).
    if (props.bottom && !selected()) tick();
    if (!library()) return selectSection(props.entry.section);
    const now = sectionOf(page());
    navigate({name: isLibrary(now) ? now! : lastLibrary});
  };
  // The bottom bar is the skin's own tabs (`SkinTabBar`) when it draws
  // them, else Material's (`NavigationBar`): a pill behind the icon alone.
  const tabs = () => props.bottom && token('skin-tabs') === 1;
  const material = () => props.bottom && !tabs();
  // The chosen page sits on the skin's plate, flat, as the Flutter app's
  // (`SkinRail`, `SkinTabBar`); without one, on the selected colour.
  const plate = skinSurface(() =>
    !selected() || material() ? '' : tabs() ? 'tabSelected' : 'navSelected',
  );
  const plated = () => selected() && plate.has();
  const tone = (): IconTone => {
    if (tabs()) {
      return selected() ? 'tab-selected-foreground' : 'tab-foreground';
    }
    if (material()) {
      return selected() ? 'selected-foreground' : 'muted-foreground';
    }
    if (plated()) return 'nav-selected-foreground';
    return selected() ? 'selected-foreground' : 'rail-foreground';
  };
  const fill = () => {
    if (material()) return '';
    // A skin's tab is washed under the pointer and while held.
    if (tabs()) {
      return selected() && plated()
        ? 'group-active:bg-tab-foreground/20'
        : 'group-hover:bg-tab-foreground/10 group-active:bg-tab-foreground/20';
    }
    if (!selected()) return 'group-hover:bg-ink-hover';
    if (gliding()) return '';
    return plated() ? 'bg-nav-selected' : 'bg-selected';
  };
  const wordsOnly = () => tabs() && token('tabs-text-only') === 1;
  const atTop = () => tabs() && token('tabs-top') === 1;
  const label = () => {
    const word = tr(props.entry.label);
    return tabs() && token('tabs-caps') === 1 ? word.toUpperCase() : word;
  };
  const icon = () => (
    <FillIcon
      name={props.entry.icon}
      size={props.bottom ? 24 : 22}
      selected={selected()}
      tone={tone()}
    />
  );
  /** Material's pill travels from page to page (`GlidingNavigation`). */
  const glides = () => (props.bottom ? material() : !skinRail());
  const choose = (view: ViewRef) => props.glide.item(props.entry.label, view);
  const gliding = () => glides() && props.glide.ready();
  // A rail item sinks a little while it is held.
  const press = pressScale(94);
  return (
    <Pressable
      look="card"
      role="tab"
      accessibilityLabel={tr(props.entry.label)}
      tip={named() ? undefined : tr(props.entry.label)}
      selected={selected()}
      onPress={go}
      onPressDown={press.down}
      onPressUp={press.up}
      style={{
        // The rail's width less its sides' padding.
        width: props.bottom
          ? undefined
          : (railIconsOnly() ? NARROW_RAIL_WIDTH : namedWidth()) - 2 * space.sm,
        flex: props.bottom && !atTop() ? 1 : undefined,
        // Tabs at the top share the room, and scroll where it is too little.
        flexGrow: props.bottom && atTop() ? 1 : undefined,
        flexShrink: props.bottom && atTop() ? 0 : undefined,
        paddingHorizontal: props.bottom ? (atTop() ? space.sm : 3) : 0,
        height: props.bottom ? '100%' : undefined,
        paddingVertical: props.bottom ? 3 : 0,
      }}
    >
      <View
        ref={(view: ViewRef) => !props.bottom && choose(view)}
        class={`rounded-(--radius) ${moving('transition-colors')} ${material() ? '' : press.class()} ${fill()}`}
        onLayout={e => {
          plate.measure(e.bounds.size.width, e.bounds.size.height);
          if (glides()) props.glide.laid();
        }}
        style={{
          ...plate.style(),
          flex: props.bottom ? 1 : undefined,
          paddingVertical: props.bottom ? 0 : space.sm,
          alignItems: 'center',
          justifyContent: 'center',
          gap: 2,
        }}
      >
        {plate.layer(parseFloat(String(token('radius'))))}
        <If when={material()} else={<If when={!wordsOnly()}>{icon()}</If>}>
          <View
            ref={(view: ViewRef) => choose(view)}
            onLayout={props.glide.laid}
            class={`rounded-(--radius) ${moving('transition-colors')} ${selected() ? (gliding() ? '' : 'bg-selected') : 'group-hover:bg-ink-hover'}`}
            style={{
              width: 64,
              height: 32,
              alignItems: 'center',
              justifyContent: 'center',
            }}
          >
            {icon()}
          </View>
        </If>
        <If when={named() || wordsOnly()}>
          <Text
            adjustsFontSizeToFit
            minimumFontScale={SMALLEST_LABEL}
            class={
              tabs()
                ? selected()
                  ? 'text-tab-selected-foreground'
                  : 'text-tab-foreground'
                : material()
                  ? selected()
                    ? 'text-foreground'
                    : 'text-muted-foreground'
                  : plated()
                    ? 'text-nav-selected-foreground'
                    : selected()
                      ? 'text-selected-foreground'
                      : 'text-rail-foreground'
            }
            style={{
              fontSize: wordsOnly()
                ? type.menu
                : props.bottom
                  ? type.small
                  : type.caption,
              fontWeight: selected() ? '700' : tabs() ? '500' : '400',
              letterSpacing:
                tabs() && token('tabs-caps') === 1 ? 0.6 : undefined,
              lineHeight: props.bottom ? undefined : 17,
              numberOfLines: 1,
            }}
          >
            {label()}
          </Text>
        </If>
      </View>
      <If when={tabs() && selected() && token('tab-line') === 1 && !glassBar()}>
        <View
          accessible={false}
          class="bg-tab-indicator"
          style={{
            position: 'absolute',
            left: atTop() ? 6 : 14,
            right: atTop() ? 6 : 14,
            top: atTop() ? undefined : 0,
            bottom: atTop() ? 0 : undefined,
            height: atTop() ? 4 : 3,
          }}
        />
      </If>
    </Pressable>
  );
}

/** The navigation rail at the window's left. */
export function Rail() {
  const glide = createGlide(() => {
    const at = markedSection();
    return RAIL_ENTRIES.find(e => e.section === at)?.label;
  });
  return (
    <Surface part="sideBar" style={{flex: 1}}>
      {/* A short window scrolls to the lower pages. */}
      <Scroll
        scrollbar={false}
        smoothWheel={smoothWheel()}
        style={{
          flex: 1,
          width: railIconsOnly() ? NARROW_RAIL_WIDTH : namedWidth(),
        }}
      >
        <View
          ref={glide.container}
          onLayout={glide.laid}
          role="tablist"
          style={{
            paddingTop: space.md,
            gap: space.xs,
            alignItems: 'center',
          }}
        >
          <If when={!skinRail()}>
            <glide.Mark class="bg-selected rounded-(--radius)" />
          </If>
          <Each of={shown(RAIL_ENTRIES)}>
            {entry => <Entry entry={entry()} bottom={false} glide={glide} />}
          </Each>
        </View>
      </Scroll>
    </Surface>
  );
}

/** The navigation bar across the window's bottom, or under the top bar
 * when the skin puts its tabs there: the skin's tabs, at their height, else
 * 64 points high. */
export function BottomBar() {
  const tabs = () => token('skin-tabs') === 1;
  const glide = createGlide(() => {
    const at = markedSection() ?? 'home';
    return isLibrary(at)
      ? 'Library'
      : BOTTOM_ENTRIES.find(e => e.section === at)?.label;
  });
  const items = () => (
    <View
      ref={glide.container}
      onLayout={glide.laid}
      role="tablist"
      style={{
        height: token('tab-height'),
        flexDirection: 'row',
        alignItems: 'stretch',
        // The pill's round ends keep clear of the first and last tab.
        paddingHorizontal: tabs() && !glassBar() ? 0 : space.sm,
      }}
    >
      <If when={!tabs()}>
        <glide.Mark class="bg-selected rounded-(--radius)" />
      </If>
      <Each of={shown(BOTTOM_ENTRIES)}>
        {entry => <Entry entry={entry()} bottom={true} glide={glide} />}
      </Each>
    </View>
  );
  // Without the skin's own tabs the bar is the page's colour, not the
  // side bar's surface.
  return (
    <If
      when={tabs() && !glassBar()}
      else={
        <View
          class={glassBar() ? '' : 'bg-background'}
          style={glassBar() ? {...liquidStyle(), ...GLASS_BAR} : undefined}
        >
          {items()}
        </View>
      }
    >
      <Surface part="tabBar">
        <If when={token('tabs-top') === 1} else={items()}>
          <Scroll
            horizontal
            scrollbar={false}
            onScroll={sideScrolled}
            style={{height: token('tab-height')}}
            contentStyle={{flexGrow: 1}}
          >
            <View style={{flexGrow: 1}}>{items()}</View>
          </Scroll>
        </If>
      </Surface>
    </If>
  );
}

/** The switch between the library pages at their top under the bottom
 * bar (`_libraryTabs`). */
export function LibraryTabs() {
  return (
    <If when={isLibrary(sectionOf(page()))}>
      <View
        style={{
          alignItems: 'center',
          paddingHorizontal: space.lg,
          paddingTop: space.sm,
        }}
      >
        <View>
          <Chips
            items={LIBRARY}
            segmented
            label={s => tr(RAIL_ENTRIES.find(e => e.section === s)!.label)}
            selected={s => sectionOf(page()) === s}
            onPick={s => {
              lastLibrary = s;
              navigate({name: s});
            }}
          />
        </View>
      </View>
    </If>
  );
}
