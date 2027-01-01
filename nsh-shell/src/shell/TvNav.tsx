// The TV's side menu (lib/ui/tv/tv_nav.dart `TvNav`), as Google TV's and
// YouTube on TV's: icons only while the remote is on the page, opened over
// the page with every name once the remote reaches it. From the top:
// Search, Notifications (signed in), the pages, and Settings at the foot.

import {effect, Scroll, signal, Text, token, untracked, View} from 'nsh';
import {navigate, page, sectionOf} from '../app/nav';
import {selectSection} from '../app/page-scroll';
import {tr} from '../app/l10n';
import {EASE_OUT_CUBIC_POINTS} from '../app/motion';
import {focusPage, tvGroup, tvPress, tvStop, TV} from '../app/tv';
import {bellAvailable, unseen} from '../app/account';
import {updateStatus} from '../app/updates';
import {bellLabel, openNotifications} from '../features/notifications';
import {
  expanding,
  Icon,
  type IconName,
  moving,
  skinSurface,
  space,
  type,
} from '../ui';
import {RAIL_ENTRIES, shown} from './Rail';

interface Entry {
  icon: IconName;
  label: string;
  onSelect: () => void;
  selected?: () => boolean;
  /** Drawn over the icon: the unread count, the update dot. */
  badge?: () => string;
  role: 'tab' | 'button';
}

/** How long the menu takes to widen and to fold (`Ease.press`). */
const OPENS = 120;
/** Room above and below each row. */
const ROW_GAP = 2;

/** A page chosen in the menu takes the remote once it shows
 * (`_tvOpen`). */
function open(go: () => void) {
  go();
  setTimeout(() => {
    if (tvGroup() === 'nav') void focusPage();
  }, 250);
}

/** A row's room at each side of the closed menu: its plate is then as wide
 * as it is tall, a round button, not a block taller than wide. */
const ROW_INSET = (TV.navClosed - TV.focusMin) / 2;

function Row(props: {entry: Entry; open: boolean}) {
  const selected = () => props.entry.selected?.() ?? false;
  const stop = tvStop({group: 'nav', home: selected});
  const press = tvPress();
  // The skin's plate for the page shown (`controls.navSelected`).
  const plate = skinSurface(() =>
    selected() && !stop.focused() ? 'navSelected' : '',
  );
  const words = () =>
    stop.focused()
      ? token('nav-focus-foreground')
      : selected()
        ? token('nav-selected-foreground')
        : token('rail-foreground');
  return (
    <View
      {...stop.props}
      {...press.props}
      role={props.entry.role}
      accessibilityLabel={props.entry.label}
      accessibilityState={
        props.entry.role === 'tab' ? {selected: selected()} : undefined
      }
      onPress={props.entry.onSelect}
      onLayout={e => plate.measure(e.bounds.size.width, e.bounds.size.height)}
      class={moving('transition duration-100')}
      style={{
        ...press.style(),
        height: TV.focusMin,
        minWidth: TV.focusMin,
        marginHorizontal: ROW_INSET,
        marginVertical: ROW_GAP,
        borderRadius: TV.focusMin / 2,
        overflow: 'hidden',
        flexDirection: 'row',
        alignItems: 'center',
        backgroundColor: stop.focused()
          ? token('nav-focus')
          : selected()
            ? token('nav-selected')
            : 'transparent',
        ...plate.style(),
      }}
    >
      {plate.layer(TV.focusMin / 2)}
      <View
        style={{
          marginLeft: (TV.focusMin - 24) / 2,
          width: 24,
          height: 24,
        }}
      >
        <Icon
          name={props.entry.icon}
          size={24}
          fill={selected() || stop.focused()}
          color={words()}
        />
        <If when={props.entry.badge?.()}>
          {badge => (
            <View
              class="bg-primary rounded-full"
              style={{
                position: 'absolute',
                top: -4,
                right: -8,
                minWidth: badge() === ' ' ? 10 : 18,
                height: badge() === ' ' ? 10 : 18,
                // Ringed in the icon's colour (`BellBadge`).
                borderWidth: badge() === ' ' ? 0 : 1.5,
                borderColor: words(),
                paddingHorizontal: badge() === ' ' ? 0 : 2.5,
                alignItems: 'center',
                justifyContent: 'center',
              }}
            >
              <Text
                class="text-primary-foreground"
                style={{fontSize: type.caption, fontWeight: '700'}}
              >
                {badge().trim()}
              </Text>
            </View>
          )}
        </If>
      </View>
      <Text
        class={moving('transition-opacity')}
        style={{
          flex: 1,
          marginLeft: space.md,
          marginRight: space.sm,
          opacity: props.open ? 1 : 0,
          color: words(),
          fontSize: type.title,
          fontWeight: selected() || stop.focused() ? '600' : '500',
          numberOfLines: 1,
        }}
      >
        {props.entry.label}
      </Text>
    </View>
  );
}

/** The menu over the page's start; [onSearch] opens the TV's search. */
export function TvNav(props: {onSearch: () => void}) {
  const isOpen = signal(untracked(tvGroup) === 'nav');
  effect(() => {
    const now = tvGroup() === 'nav';
    if (now === untracked(isOpen)) return;
    expanding(OPENS, EASE_OUT_CUBIC_POINTS);
    isOpen.set(now);
  });
  const height = signal(0);
  const settings = () => page().name === 'settings';
  const top = (): Entry[] => [
    {
      icon: 'magnifyingGlass',
      label: tr('Search'),
      onSelect: props.onSearch,
      role: 'button',
    },
    ...(bellAvailable()
      ? [
          {
            icon: 'bell',
            label: tr('Notifications'),
            onSelect: openNotifications,
            badge: () => (unseen() > 0 ? bellLabel(unseen()) : ''),
            role: 'button',
          } as Entry,
        ]
      : []),
  ];
  const pages = (): Entry[] =>
    shown(RAIL_ENTRIES).map(e => ({
      icon: e.icon,
      label: tr(e.label),
      selected: () => sectionOf(page()) === e.section,
      onSelect: () => open(() => selectSection(e.section)),
      role: 'tab',
    }));
  const bottom = (): Entry[] => [
    {
      icon: 'gear',
      label: tr('Settings'),
      selected: settings,
      onSelect: () => open(() => navigate({name: 'settings'})),
      badge: () => (updateStatus().news ? ' ' : ''),
      role: 'tab',
    },
  ];
  /** Every row keeps the TV's least height; when more are listed than
   * fit, they scroll instead of shrinking. */
  const fits = () =>
    (top().length + pages().length + bottom().length) *
      (TV.focusMin + 2 * ROW_GAP) <=
    height() - 2 * TV.safeY;
  const page_ = () => token('background').slice(0, 7);
  // The skin's side bar, as its rail looks elsewhere.
  const bar = skinSurface(() => 'sideBar');
  const rows = (entries: Entry[]) => (
    <Each of={entries} key={(e: Entry) => e.label}>
      {entry => <Row entry={entry()} open={isOpen()} />}
    </Each>
  );
  return (
    <>
      {/* The page dims while the menu is open over it. */}
      <View
        accessible={false}
        class={moving('transition-opacity duration-200')}
        style={{
          position: 'absolute',
          left: 0,
          top: 0,
          right: 0,
          bottom: 0,
          opacity: isOpen() ? 1 : 0,
          pointerEvents: 'none',
          backgroundImage: `linear-gradient(to right, ${page_()}, ${page_()}d9 35%, ${page_()}66)`,
        }}
      />
      <View
        role="tablist"
        onLayout={e => {
          height.set(e.bounds.size.height);
          bar.measure(e.bounds.size.width, e.bounds.size.height);
        }}
        class={moving('transition-colors duration-120')}
        style={{
          position: 'absolute',
          left: 0,
          top: 0,
          bottom: 0,
          // The panel runs to the screen's edges; its rows keep inside
          // the safe area (docs/TV.md, screen).
          width: TV.safeX + (isOpen() ? TV.navOpen : TV.navClosed),
          paddingLeft: TV.safeX,
          paddingVertical: TV.safeY,
          backgroundColor: isOpen() ? token('rail') : 'transparent',
          ...bar.style(),
        }}
      >
        {bar.layer()}
        <If
          when={fits()}
          else={
            <Scroll style={{flex: 1}}>
              {rows([...top(), ...pages(), ...bottom()])}
            </Scroll>
          }
        >
          <>
            {rows(top())}
            <View style={{flex: 1}} />
            {rows(pages())}
            <View style={{flex: 3}} />
            {rows(bottom())}
          </>
        </If>
      </View>
    </>
  );
}
