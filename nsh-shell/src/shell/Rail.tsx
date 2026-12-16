import {Text, View} from 'nsh';
import {Button as BaseButton} from 'nsh/base';
import {navigate, page, sectionOf, type Section} from '../app/nav';
import {Chips, Icon, type IconName, moving, space, Surface} from '../ui';
import {tr} from '../app/l10n';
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

/** The width of the rail, in points, with the page names and without. */
export const RAIL_WIDTH = 94;
const NARROW_RAIL_WIDTH = 72;

function isLibrary(section: Section | null): boolean {
  return section !== null && LIBRARY.includes(section);
}

function Entry(props: {entry: RailEntry; bottom: boolean}) {
  const library = () => props.bottom && props.entry.label === 'Library';
  const selected = () =>
    library()
      ? isLibrary(sectionOf(page()))
      : sectionOf(page()) === props.entry.section;
  const named = () => props.bottom || !railIconsOnly();
  const go = () => {
    const now = sectionOf(page());
    navigate({
      name: library()
        ? isLibrary(now)
          ? now!
          : lastLibrary
        : props.entry.section,
    });
  };
  return (
    <BaseButton
      role="tab"
      accessibilityLabel={tr(props.entry.label)}
      tooltip={named() ? undefined : tr(props.entry.label)}
      selected={selected()}
      onPress={go}
      class="group focus-visible:ring-2 focus-visible:ring-ring rounded-(--radius-lg)"
      style={{
        width: props.bottom ? undefined : railIconsOnly() ? 64 : 86,
        flex: props.bottom ? 1 : undefined,
        paddingVertical: space.xs,
        alignItems: 'center',
        gap: 4,
      }}
    >
      <View
        class={`rounded-full ${moving('transition-colors')} ${selected() ? 'bg-selected' : 'group-hover:bg-accent'}`}
        style={{
          width: 56,
          height: 32,
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <Icon
          name={props.entry.icon}
          size={24}
          fill={selected()}
          tone={selected() ? 'selected-foreground' : 'foreground'}
        />
      </View>
      <If when={named()}>
        <Text
          class={selected() ? 'text-foreground' : 'text-muted-foreground'}
          style={{
            fontSize: 12,
            fontWeight: selected() ? '600' : '400',
            numberOfLines: 1,
          }}
        >
          {tr(props.entry.label)}
        </Text>
      </If>
    </BaseButton>
  );
}

/** The navigation rail at the window's left. */
export function Rail() {
  return (
    <Surface part="sideBar" style={{flex: 1}}>
      <View
        role="tablist"
        style={{
          width: railIconsOnly() ? NARROW_RAIL_WIDTH : RAIL_WIDTH,
          paddingTop: space.md,
          gap: space.sm,
          alignItems: 'center',
        }}
      >
        <Each of={shown(RAIL_ENTRIES)}>
          {entry => <Entry entry={entry()} bottom={false} />}
        </Each>
      </View>
    </Surface>
  );
}

/** The navigation bar across the window's bottom, 64 points high. */
export function BottomBar() {
  return (
    <Surface part="sideBar">
      <View
        role="tablist"
        style={{
          height: 64,
          flexDirection: 'row',
          alignItems: 'center',
          paddingHorizontal: space.sm,
        }}
      >
        <Each of={shown(BOTTOM_ENTRIES)}>
          {entry => <Entry entry={entry()} bottom={true} />}
        </Each>
      </View>
    </Surface>
  );
}

/** The switch between the library pages at their top under the bottom
 * bar (`_libraryTabs`). */
export function LibraryTabs() {
  return (
    <If when={isLibrary(sectionOf(page()))}>
      <View style={{paddingHorizontal: space.lg, paddingTop: space.sm}}>
        <Chips
          items={LIBRARY}
          label={s => tr(RAIL_ENTRIES.find(e => e.section === s)!.label)}
          selected={s => sectionOf(page()) === s}
          onPick={s => {
            lastLibrary = s;
            navigate({name: s});
          }}
        />
      </View>
    </If>
  );
}
