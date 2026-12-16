import {signal, Text, View, type ViewRef} from 'nsh';
import {Input, Popover} from 'nsh/base';
import {navigate, page} from '../app/nav';
import {Button, Icon, space, Surface, type} from '../ui';
import {Button as BaseButton} from 'nsh/base';
import {account, syncAccount, syncing} from '../app/account';
import {tr} from '../app/l10n';
import {incognito} from '../app/preferences';
import {touchFirst} from '../app/form';
import {forgetSearch, rememberSearch, searches} from '../app/searches';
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
/** Recent searches shown with nothing typed, and while typing
 * (`_SearchFieldState._options`). */
const RECENT_EMPTY = 10;
const RECENT_TYPING = 3;

/** The bar across the window's top, as the Flutter app's (lib/ui/app_shell.dart
 * `_topBar`): the logo going home, the search box, and the page buttons. */
export function TopBar() {
  const width = signal(0);
  const text = signal('');
  const focused = signal(false);
  let box: ViewRef | undefined;
  let accountButton: ViewRef | undefined;
  const menu = signal(false);
  const onAccountPage = () => {
    const now = page();
    return now.name === 'settings' && now.category === 'account';
  };
  /** The recent searches under the box: the last few with nothing typed,
   * else those starting with what is typed. */
  const recent = () => {
    const typed = text().trim();
    const lower = typed.toLowerCase();
    return typed
      ? searches()
          .filter(q => q !== typed && q.toLowerCase().startsWith(lower))
          .slice(0, RECENT_TYPING)
      : searches().slice(0, RECENT_EMPTY);
  };
  // Settings' keys for Search and Incognito mode (Controls & shortcuts).
  bindShortcuts({
    search: focusSearch,
    incognito: () => incognito.set(!incognito()),
  });

  /** A phone's search hands the field the whole bar, so its recent
   * searches are as wide as the screen; the arrow puts the bar back. */
  const searching = () => touchFirst && focused() && width() < 600;

  function submit(value: string) {
    const query = value.trim();
    if (!query) return;
    text.set(query);
    focused.set(false);
    rememberSearch(query);
    navigate({name: 'search', query});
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
        <BaseButton
          accessibilityLabel={tr('Home')}
          onPress={() => navigate({name: 'home'})}
          class="rounded-(--radius-lg) hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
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
              style={{fontSize: 22, fontWeight: '700', letterSpacing: -0.3}}
            >
              Lumtub
            </Text>
          </If>
        </BaseButton>
      </If>
      <View style={{flex: 1, alignItems: 'center'}}>
        <View
          ref={node => (box = node)}
          onFocusIn={() => focused.set(true)}
          onFocusOut={() => focused.set(false)}
          testID="top-search"
          class="bg-card border border-input rounded-(--radius-lg) focus-within:border-ring"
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
          <Input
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
            class="text-foreground placeholder:text-muted-foreground bg-transparent"
            style={{flex: 1, fontSize: 15, borderWidth: 0}}
          />
          <If when={!touchFirst}>
            <Text class="text-muted-foreground" style={{fontSize: 11}}>
              Ctrl+K
            </Text>
          </If>
          <Popover
            open={focused() && recent().length > 0}
            anchor={box}
            align="start"
            offset={4}
            closeOnPressOutside={false}
            onOpenChange={e => !e.open && focused.set(false)}
            popupClass="bg-popover border border-border rounded-(--radius-lg) p-1"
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
              <Each of={recent()}>
                {q => (
                  <View
                    class="hover:bg-accent rounded-(--radius)"
                    style={{
                      flexDirection: 'row',
                      alignItems: 'center',
                      height: 36,
                      paddingLeft: space.sm,
                    }}
                  >
                    <BaseButton
                      accessibilityLabel={q()}
                      onPress={() => submit(q())}
                      style={{
                        flex: 1,
                        flexDirection: 'row',
                        alignItems: 'center',
                        gap: space.sm,
                        height: 36,
                      }}
                    >
                      <Icon
                        name="clockCounterClockwise"
                        size={18}
                        tone="muted-foreground"
                      />
                      <Text
                        class="text-popover-foreground"
                        style={{flex: 1, fontSize: type.body, numberOfLines: 1}}
                      >
                        {q()}
                      </Text>
                    </BaseButton>
                    <Button
                      label={tr('Delete this entry')}
                      icon="x"
                      iconOnly
                      variant="ghost"
                      size="sm"
                      onPress={() => forgetSearch(q())}
                    />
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
          variant={incognito() ? 'secondary' : 'ghost'}
          onPress={() => incognito.set(!incognito())}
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
          variant={page().name === 'settings' ? 'secondary' : 'ghost'}
          onPress={() => navigate({name: 'settings'})}
        />
        <View ref={node => (accountButton = node)}>
          <Button
            label={
              account().active && account().name
                ? (account().name ?? tr('Account'))
                : tr('Account')
            }
            icon="userCircle"
            iconOnly
            variant={onAccountPage() ? 'secondary' : 'ghost'}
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
          popupClass="bg-popover border border-border rounded-(--radius-lg) p-1"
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
            <BaseButton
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
              class="hover:bg-accent rounded-(--radius)"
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
            </BaseButton>
            <BaseButton
              accessibilityLabel={tr('Account settings')}
              onPress={() => {
                menu.set(false);
                navigate({name: 'settings', category: 'account'});
              }}
              class="hover:bg-accent rounded-(--radius)"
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
            </BaseButton>
          </View>
        </Popover>
      </View>
    </Surface>
  );
}
