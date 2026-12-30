// Search on a TV (lib/ui/tv/tv_search.dart): a keyboard to walk with the
// arrows, the recent searches beside it, and a key that brings up the
// TV's own keyboard, whose microphone does voice search on Android TV. One
// OK on a recent search searches it.

import {Scroll, signal, Text, token, View, type ViewRef} from 'nsh';
import {tr} from '../app/l10n';
import {openLink} from '../app/links';
import {navigate} from '../app/nav';
import {rememberSearch, useSearchOptions} from '../app/searches';
import {focusPage, tvLayer, tvPress, tvStop, TV} from '../app/tv';
import {Icon, type IconName, moving, space, TextInput, type} from '../ui';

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
  const press = tvPress();
  if (props.first) setTimeout(stop.focus, 0);

  const lit = () => stop.focused() || props.strong;
  const ink = () => (lit() ? token('background') : token('foreground'));
  return (
    <View
      {...stop.props}
      {...press.props}
      role="button"
      accessibilityLabel={props.label}
      onPress={props.onPress}
      class={`rounded-(--radius-lg) ${moving('transition-transform duration-100')}`}
      style={{
        ...press.style(),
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

/** A search made before or YouTube's suggestion, searched with one OK. */
function Recent(props: {text: string; recent: boolean; onPress: () => void}) {
  const stop = tvStop({layer: 'search'});
  const press = tvPress();
  const ink = () =>
    stop.focused() ? token('background') : token('foreground');
  return (
    <View
      {...stop.props}
      {...press.props}
      role="button"
      accessibilityLabel={props.text}
      onPress={props.onPress}
      class={`rounded-(--radius-lg) ${moving('transition-transform duration-100')}`}
      style={{
        ...press.style(),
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
        name={props.recent ? 'clockCounterClockwise' : 'magnifyingGlass'}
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
    closeTvSearch();
    void openLink(query).then(opened => {
      if (!opened) {
        rememberSearch(query);
        navigate({name: 'search', query});
      }
      setTimeout(() => void focusPage(), 400);
    });
  };
  /** The searches made before, the last few with nothing typed, and
   * YouTube's suggestions while typing. */
  const options = useSearchOptions(text, 8, 8, 250);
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
        <View>
          <TextInput
            look="tv"
            ref={node => (field = node)}
            value={text()}
            placeholder={tr('Search YouTube')}
            accessibilityLabel={tr('Search YouTube')}
            focusable={false}
            returnKeyType="search"
            onChange={e => text.set(e.value)}
            onSubmit={() => search()}
            style={{marginBottom: space.md, paddingLeft: space.lg + 36}}
          />
          <View
            accessible={false}
            style={{
              position: 'absolute',
              left: space.lg,
              top: 0,
              height: TV.focusMin,
              justifyContent: 'center',
              pointerEvents: 'none',
            }}
          >
            <Icon name="magnifyingGlass" size={24} tone="muted-foreground" />
          </View>
        </View>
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
      <View style={{flex: 1}}>
        <If when={options().length > 0}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.title, marginBottom: space.sm}}
          >
            {text().trim() ? tr('Suggestions') : tr('Recent searches')}
          </Text>
        </If>
        {/* All of them are reached where the screen is low. */}
        <Scroll style={{flex: 1}} scrollbar={false}>
          <Each of={options()}>
            {q => (
              <Recent
                text={q().text}
                recent={q().recent}
                onPress={() => search(q().text)}
              />
            )}
          </Each>
        </Scroll>
      </View>
    </View>
  );
}
