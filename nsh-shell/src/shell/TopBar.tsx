import {signal, Text, View, type ViewRef} from 'nsh';
import {openLink} from '../app/links';
import {navigate, page} from '../app/nav';
import {
  Avatar,
  Button,
  Icon,
  Popover,
  Pressable,
  space,
  STATE_LAYER,
  Surface,
  TextInput,
  type,
} from '../ui';
import {account, syncAccount, syncing} from '../app/account';
import {tr} from '../app/l10n';
import {incognito, toggleIncognito} from '../app/preferences';
import {touchFirst} from '../app/form';
import {forgetSearch, rememberSearch, useSearchOptions} from '../app/searches';
import {bindShortcuts} from '../app/shortcuts';
import {BellButton} from '../features/notifications';

/** The bar's height: the Flutter app's top bar. */
export const TOP_BAR_HEIGHT = 64;
/** From this width the logo shows the app's name (`_AppShell` `wide`). */
const WIDE = 720;

let field: {focus(): void; blur(): void} | undefined;

/** Puts the keyboard in the search box (File › Search or open a link…). */
export function focusSearch(): void {
  field?.focus();
}
/** Searches shown with nothing typed, the most shown while typing, and
 * the pause before YouTube is asked (`_SearchFieldState._options`). */
const RECENT_EMPTY = 10;
const OPTIONS_MOST = 12;
const SUGGEST_WAIT = 200;

/** The account's round picture, its initial while signed in without one,
 * else a person (the Flutter app's `AccountButton`). */
function AccountButton(props: {onPress: () => void}) {
  const name = () => (account().active && account().name) || '';
  const label = () => name() || tr('Account');
  return (
    <Pressable
      look="round"
      accessibilityLabel={label()}
      tooltip={label()}
      onPress={props.onPress}
      style={{
        width: 40,
        height: 40,
        alignItems: 'center',
        justifyContent: 'center',
      }}
    >
      <If
        when={name()}
        else={
          <View
            class="bg-muted rounded-full"
            style={{
              width: 32,
              height: 32,
              alignItems: 'center',
              justifyContent: 'center',
            }}
          >
            <Icon name="user" size={20} tone="muted-foreground" />
          </View>
        }
      >
        <Avatar
          channel={{name: name(), avatar: account().avatar ?? ''}}
          size={32}
        />
      </If>
    </Pressable>
  );
}

/** The bar across the window's top, as the Flutter app's (lib/ui/app_shell.dart
 * `_topBar`): the logo going home, the search box, and the page buttons. */
export function TopBar() {
  const width = signal(0);
  const text = signal('');
  const focused = signal(false);
  let box: ViewRef | undefined;
  let accountButton: ViewRef | undefined;
  const menu = signal(false);
  /** The searches under the box: those made before and YouTube's
   * suggestions. */
  const options = useSearchOptions(
    text,
    RECENT_EMPTY,
    OPTIONS_MOST,
    SUGGEST_WAIT,
  );
  // Settings' keys for Search and Incognito mode (Controls & shortcuts).
  bindShortcuts({
    search: focusSearch,
    incognito: () => toggleIncognito(),
  });

  /** A phone's search hands the field the whole bar, so its recent
   * searches are as wide as the screen; the arrow puts the bar back. */
  const searching = () => touchFirst && focused() && width() < 600;

  function submit(value: string) {
    const query = value.trim();
    if (!query) return;
    text.set(query);
    focused.set(false);
    void openLink(query).then(opened => {
      if (opened) return;
      rememberSearch(query);
      navigate({name: 'search', query});
    });
  }

  return (
    <Surface
      part="topBar"
      class="bg-topbar"
      onWidth={w => width.set(w)}
      style={{
        height: TOP_BAR_HEIGHT,
        flexDirection: 'row',
        alignItems: 'center',
        paddingHorizontal: space.lg,
        gap: width() >= WIDE ? space.lg : space.sm,
      }}
    >
      <If when={searching()}>
        <Button
          label={tr('Back')}
          icon="arrowLeft"
          iconOnly
          variant="ghost"
          onPress={() => (field?.blur(), focused.set(false))}
        />
      </If>
      <If when={!searching()}>
        <Pressable
          look="tile"
          accessibilityLabel={tr('Home')}
          onPress={() => navigate({name: 'home'})}
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.sm,
            padding: 4,
          }}
        >
          <View
            class="bg-primary"
            style={{
              width: 30,
              height: 30,
              borderRadius: 8,
              alignItems: 'center',
              justifyContent: 'center',
            }}
          >
            <Icon name="playFill" size={22} tone="primary-foreground" />
          </View>
          <If when={width() >= WIDE}>
            <Text
              class="text-foreground font-display"
              style={{
                fontSize: type.logo,
                fontWeight: '700',
                letterSpacing: -0.3,
              }}
            >
              Lumtub
            </Text>
          </If>
        </Pressable>
      </If>
      <View style={{flex: 1, alignItems: 'center'}}>
        <View
          ref={node => (box = node)}
          onFocusIn={() => focused.set(true)}
          onFocusOut={() => focused.set(false)}
          testID="top-search"
          class="bg-card border border-border rounded-(--radius-lg) focus-within:border-ring"
          style={{
            width: '100%',
            maxWidth: 640,
            height: 40,
            flexDirection: 'row',
            alignItems: 'center',
            paddingHorizontal: space.md,
            gap: space.md,
          }}
        >
          <Icon name="magnifyingGlass" size={20} tone="muted-foreground" />
          <TextInput
            look="bare"
            ref={node => (field = node)}
            value={text()}
            placeholder={
              touchFirst && width() < 600
                ? tr('Search')
                : tr('Search YouTube, or paste a video link')
            }
            accessibilityLabel={tr('Search YouTube')}
            returnKeyType="search"
            maxLength={500}
            onChange={e => text.set(e.value)}
            onSubmit={e => submit(e.text)}
            style={{flex: 1, fontSize: type.title}}
          />
          <If when={!touchFirst}>
            <Text class="text-muted-foreground" style={{fontSize: type.small}}>
              Ctrl+K
            </Text>
          </If>
          <Popover
            open={focused() && options().length > 0}
            anchor={box}
            align="start"
            offset={4}
            closeOnPressOutside={false}
            onOpenChange={e => !e.open && focused.set(false)}
            popupStyle={{
              minWidth: Math.max(0, Math.min(320, width() - 2 * space.lg)),
            }}
          >
            <View
              accessibilityLabel={tr('Recent searches')}
              style={{
                minWidth: Math.max(0, Math.min(320, width() - 2 * space.lg)),
              }}
            >
              <Each of={options()}>
                {q => (
                  <View
                    class={`${STATE_LAYER} rounded-(--radius)`}
                    style={{
                      flexDirection: 'row',
                      alignItems: 'center',
                      height: 36,
                      paddingLeft: space.sm,
                    }}
                  >
                    <Pressable
                      look="plain"
                      accessibilityLabel={q().text}
                      onPress={() => submit(q().text)}
                      style={{
                        flex: 1,
                        flexDirection: 'row',
                        alignItems: 'center',
                        gap: space.sm,
                        height: 36,
                      }}
                    >
                      <Icon
                        name={
                          q().recent
                            ? 'clockCounterClockwise'
                            : 'magnifyingGlass'
                        }
                        size={18}
                        tone="muted-foreground"
                      />
                      <Text
                        class="text-popover-foreground"
                        style={{flex: 1, fontSize: type.body, numberOfLines: 1}}
                      >
                        {q().text}
                      </Text>
                    </Pressable>
                    <If when={q().recent}>
                      <Button
                        label={tr('Delete this entry')}
                        icon="x"
                        iconOnly
                        variant="ghost"
                        size="sm"
                        onPress={() => forgetSearch(q().text)}
                      />
                    </If>
                  </View>
                )}
              </Each>
            </View>
          </Popover>
        </View>
      </View>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: 2,
          display: searching() ? 'none' : 'flex',
        }}
      >
        <Button
          label={
            incognito()
              ? tr('Incognito mode is on; click to turn it off (Ctrl+Shift+N)')
              : tr(
                  "Incognito mode: don't record watching and searching (Ctrl+Shift+N)",
                )
          }
          icon="eyeSlash"
          iconOnly
          fill={incognito()}
          variant={incognito() ? 'secondary' : 'ghost'}
          onPress={() => toggleIncognito()}
        />
        <If when={!touchFirst}>
          <Button
            label={tr('Check for component updates')}
            icon="arrowLineDown"
            iconOnly
            variant="ghost"
          />
        </If>
        <BellButton />
        <Button
          label={tr('Settings')}
          icon="gear"
          iconOnly
          fill={page().name === 'settings'}
          variant="ghost"
          onPress={() => navigate({name: 'settings'})}
        />
        <View ref={node => (accountButton = node)}>
          <AccountButton
            onPress={() =>
              account().active
                ? menu.set(!menu())
                : navigate({name: 'settings', category: 'account'})
            }
          />
        </View>
        <Popover
          open={menu()}
          anchor={accountButton}
          align="end"
          offset={4}
          onOpenChange={e => !e.open && menu.set(false)}
          popupStyle={{minWidth: 260}}
        >
          <View accessibilityLabel={tr('Account')}>
            <Text
              class="text-popover-foreground"
              style={{
                fontSize: type.body,
                fontWeight: '600',
                paddingHorizontal: space.sm,
                paddingVertical: space.sm,
              }}
            >
              {account().name || tr('YouTube account')}
            </Text>
            <Pressable
              look="row"
              accessibilityLabel={
                syncing() || account().syncing
                  ? tr('Syncing…')
                  : tr('Sync subscriptions and playlists')
              }
              disabled={syncing() || account().syncing}
              onPress={() => {
                menu.set(false);
                void syncAccount();
              }}
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.sm,
                height: 36,
                paddingHorizontal: space.sm,
              }}
            >
              <Icon name="arrowsCounterClockwise" size={18} tone="foreground" />
              <Text
                class="text-popover-foreground"
                style={{fontSize: type.body}}
              >
                {syncing() || account().syncing
                  ? tr('Syncing…')
                  : tr('Sync subscriptions and playlists')}
              </Text>
            </Pressable>
            <Pressable
              look="row"
              accessibilityLabel={tr('Account settings')}
              onPress={() => {
                menu.set(false);
                navigate({name: 'settings', category: 'account'});
              }}
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.sm,
                height: 36,
                paddingHorizontal: space.sm,
              }}
            >
              <Icon name="userGear" size={18} tone="foreground" />
              <Text
                class="text-popover-foreground"
                style={{fontSize: type.body}}
              >
                {tr('Account settings')}
              </Text>
            </Pressable>
          </View>
        </Popover>
      </View>
    </Surface>
  );
}
