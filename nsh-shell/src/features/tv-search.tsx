// Search on a TV (lib/ui/tv/tv_search.dart): a keyboard to walk with the
// arrows, the recent searches beside it, and a key that brings up the
// TV's own keyboard, whose microphone does voice search on Android TV. One
// OK on a recent search searches it.

import {signal, Text, token, View, type ViewRef} from 'nsh';
import {Input} from 'nsh/base';
import {tr} from '../app/l10n';
import {navigate} from '../app/nav';
import {rememberSearch, searches} from '../app/searches';
import {focusPage, tvLayer, tvStop, TV} from '../app/tv';
import {Icon, type IconName, space, type} from '../ui';

const KEYS = 'abcdefghijklmnopqrstuvwxyz1234567890';
const COLUMNS = 9;
const KEY_GAP = space.xs;

/** Whether the search page is over the pages. */
export const tvSearchOpen = signal(false);

/** Opens the search page; the remote works in it until it closes. */
export function openTvSearch(): void {
  tvLayer.set('search');
  tvSearchOpen.set(true);
}

/** Closes it, back to the pages. */
export function closeTvSearch(): void {
  tvSearchOpen.set(false);
  tvLayer.set('page');
}

/** A key of the on-screen keyboard: the text colour filled while the
 * remote is on it, as every focus on the TV is; [strong] (Search) is
 * filled without it too. */
function Key(props: {
  label: string;
  icon?: IconName;
  /** The label beside the icon, not its name only. */
  wide?: boolean;
  strong?: boolean;
  first?: boolean;
  flex?: number;
  onPress: () => void;
}) {
  const stop = tvStop({layer: 'search'});
  if (props.first) setTimeout(stop.focus, 0);

  const lit = () => stop.focused() || props.strong;
  const ink = () => (lit() ? token('background') : token('foreground'));
  return (
    <View
      {...stop.props}
      role="button"
      accessibilityLabel={props.label}
      onPress={props.onPress}
      class="rounded-(--radius-lg)"
      style={{
        flex: props.flex ?? 1,
        height: TV.focusMin,
        flexDirection: 'row',
        alignItems: 'center',
        justifyContent: 'center',
        gap: space.sm,
        backgroundColor: stop.focused()
          ? token('foreground')
          : props.strong
            ? `${token('foreground').slice(0, 7)}d9`
            : token('secondary'),
      }}
    >
      <If
        when={props.icon}
        else={
          <Text style={{color: ink(), fontSize: type.heading}}>
            {props.label.toUpperCase()}
          </Text>
        }
      >
        {icon => (
          <Icon name={icon()} size={props.wide ? 20 : 22} color={ink()} />
        )}
      </If>
      <If when={props.icon && props.wide}>
        <Text
          style={{
            color: ink(),
            fontSize: type.body,
            fontWeight: '500',
            numberOfLines: 1,
          }}
        >
          {props.label}
        </Text>
      </If>
    </View>
  );
}

/** A recent search, searched again with one OK. */
function Recent(props: {text: string; onPress: () => void}) {
  const stop = tvStop({layer: 'search'});
  const ink = () =>
    stop.focused() ? token('background') : token('foreground');
  return (
    <View
      {...stop.props}
      role="button"
      accessibilityLabel={props.text}
      onPress={props.onPress}
      class="rounded-(--radius-lg)"
      style={{
        height: TV.focusMin,
        marginBottom: space.xs,
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.md,
        paddingHorizontal: space.md,
        backgroundColor: stop.focused() ? token('foreground') : 'transparent',
      }}
    >
      <Icon
        name="clockCounterClockwise"
        size={20}
        color={stop.focused() ? ink() : token('muted-foreground')}
      />
      <Text
        style={{
          flex: 1,
          color: ink(),
          fontSize: type.title,
          numberOfLines: 1,
        }}
      >
        {props.text}
      </Text>
    </View>
  );
}

/** The search page over the pages, the safe area kept clear. */
export function TvSearch() {
  const text = signal('');
  let field: ViewRef | undefined;
  const type_ = (letters: string) => text.set(text() + letters);
  const erase = () => text.set([...text()].slice(0, -1).join(''));
  const search = (words?: string) => {
    const query = (words ?? text()).trim();
    if (!query) return;
    rememberSearch(query);
    closeTvSearch();
    navigate({name: 'search', query});
    setTimeout(() => void focusPage(), 400);
  };
  /** The searches made before: the last few with nothing typed, else
   * those starting with what is typed. */
  const recent = () => {
    const typed = text().trim().toLowerCase();
    return searches()
      .filter(
        q => !typed || (q.toLowerCase().startsWith(typed) && q !== text()),
      )
      .slice(0, typed ? 3 : 8);
  };
  const rows: string[] = [];
  for (let i = 0; i < KEYS.length; i += COLUMNS)
    rows.push(KEYS.slice(i, i + COLUMNS));
  return (
    <View
      class="bg-background"
      style={{
        position: 'absolute',
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
        flexDirection: 'row',
        gap: space.xxl,
        paddingHorizontal: TV.safeX + space.lg,
        paddingVertical: TV.safeY + space.lg,
      }}
    >
      <View
        style={{
          width: COLUMNS * TV.focusMin + (COLUMNS - 1) * KEY_GAP,
          gap: KEY_GAP,
        }}
      >
        <Input
          ref={node => (field = node)}
          value={text()}
          placeholder={tr('Search YouTube')}
          accessibilityLabel={tr('Search YouTube')}
          focusable={false}
          returnKeyType="search"
          onChange={e => text.set(e.value)}
          onSubmit={() => search()}
          class="bg-secondary rounded-(--radius-lg) text-foreground placeholder:text-muted-foreground"
          style={{
            height: TV.focusMin,
            marginBottom: space.md,
            paddingHorizontal: space.lg,
            fontSize: type.heading,
          }}
        />
        {rows.map((row, r) => (
          <View style={{flexDirection: 'row', gap: KEY_GAP}}>
            {[...row].map((key, c) => (
              <Key
                label={key}
                first={r === 0 && c === 0}
                onPress={() => type_(key)}
              />
            ))}
          </View>
        ))}
        <View style={{flexDirection: 'row', gap: KEY_GAP}}>
          <Key
            label={tr('Space bar')}
            icon="arrowsHorizontal"
            flex={2}
            onPress={() => type_(' ')}
          />
          <Key label={tr('Delete')} icon="backspace" onPress={erase} />
          <Key label={tr('Clear')} icon="x" onPress={() => text.set('')} />
        </View>
        <View style={{flexDirection: 'row', gap: KEY_GAP}}>
          <Key
            label={tr('Keyboard and voice')}
            icon="microphone"
            wide
            onPress={() => field?.focus()}
          />
          <Key
            label={tr('Search')}
            icon="magnifyingGlass"
            wide
            strong
            onPress={() => search()}
          />
        </View>
      </View>
      <View style={{flex: 1, gap: space.sm}}>
        <If when={recent().length > 0}>
          <Text class="text-muted-foreground" style={{fontSize: type.title}}>
            {tr('Recent searches')}
          </Text>
        </If>
        <Each of={recent()}>
          {q => <Recent text={q()} onPress={() => search(q())} />}
        </Each>
      </View>
    </View>
  );
}
