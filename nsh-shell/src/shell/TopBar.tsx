import {
  cleanup,
  colorScheme,
  computed,
  effect,
  keymap,
  signal,
  Text,
  token,
  untracked,
  View,
  type ViewRef,
  windowSize,
} from 'nsh';
import {Skins, type SkinLogo} from 'lumtub-native';
import {skin, warmNow} from '../app/appearance';
import {openLink} from '../app/links';
import {navigate, page} from '../app/nav';
import {
  Avatar,
  Button,
  fingers,
  Icon,
  Popover,
  Pressable,
  space,
  skinRevision,
  Spinner,
  STATE_LAYER,
  Surface,
  TextInput,
  type,
  tip,
} from '../ui';
import {account, syncAccount, syncing} from '../app/account';
import {checkComponents, componentStatus} from '../app/components';
import {tr} from '../app/l10n';
import {incognito, toggleIncognito} from '../app/preferences';
import {touchFirst, SETTINGS_WIDE} from '../app/form';
import {forgetSearch, rememberSearch, useSearchOptions} from '../app/searches';
import {bindShortcuts} from '../app/shortcuts';
import {updateStatus} from '../app/updates';
import {BellButton} from '../features/notifications';

/** The bar's height: the Flutter app's top bar. */
export const TOP_BAR_HEIGHT = 60;
/** From this width the logo shows the app's name (`_AppShell` `wide`). */
const WIDE = 720;

let field: {focus(): void; blur(): void} | undefined;

/** Puts the keyboard in the search box (File › Search or open a link…). */
/** [category]'s settings: a page of its own in a narrow window, else
 * beside the other groups (`openSettingsCategory`). */
function openSettingsGroup(category: string) {
  navigate({
    name: 'settings',
    category,
    own: windowSize().width < SETTINGS_WIDE,
  });
}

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
      tooltip={tip(label())}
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

/** The play badge and, with [name], the app's name: as the skin's logo
 * says (`SkinWordmark`), else on the accent. */
function Logo(props: {name: boolean}) {
  const logo = computed(() => {
    skinRevision();
    warmNow();
    return Skins.logo(skin(), colorScheme() === 'dark');
  });
  const badge = {
    width: 30,
    height: 30,
    alignItems: 'center',
    justifyContent: 'center',
  } as const;
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: logo() ? 10 : space.sm,
      }}
    >
      <If
        when={logo()}
        else={
          <View class="bg-primary" style={{...badge, borderRadius: 8}}>
            <Icon name="playFill" size={22} tone="primary-foreground" />
          </View>
        }
      >
        <Surface part="logoBadge" style={{...badge, borderRadius: 15}}>
          <Icon
            name="playFill"
            size={18}
            color={logo()?.icon || token('primary-foreground')}
          />
        </Surface>
      </If>
      <If when={props.name}>
        <Wordmark logo={logo()} />
      </If>
    </View>
  );
}

/** The app's name as the skin writes it: its family, colour or gradient,
 * shadow and glow (`SkinWordmark`). A gradient is drawn as the bands the
 * core gives, each a clipped copy of the name, or a letter each across. */
function Wordmark(props: {logo?: SkinLogo | null}) {
  const logo = () => props.logo;
  const name = () => logo()?.text || 'Lumtub';
  const size = () => logo()?.size ?? type.logo;
  const bands = () => logo()?.bands ?? [];
  const look = (color?: string) => ({
    fontSize: size(),
    lineHeight: size(),
    fontWeight: '700' as const,
    letterSpacing: logo() ? 0 : -0.3,
    numberOfLines: 1,
    ...(logo()?.font ? {fontFamily: logo()!.font} : {}),
    ...(color ? {color} : {}),
  });
  /** Only the widest shadow is drawn, so the glow stands before the drop. */
  // Under a gradient Flutter's mask tints the drop shadow as the name, so
  // it does not show.
  const shadow = () =>
    logo()?.glow
      ? `0px 0px 10px ${logo()!.glow}`
      : logo()?.shadow && bands().length === 0
        ? `0px 1.5px 0px ${logo()!.shadow}`
        : 'none';
  return (
    <View accessible={true} accessibilityLabel={name()}>
      <If
        when={logo()?.across && bands().length > 0}
        else={
          <>
            <Text
              class="text-foreground font-display"
              style={{...look(logo()?.fill), textShadow: shadow()}}
            >
              {name()}
            </Text>
            <Each of={bands()}>
              {(color, i) => (
                <View
                  accessible={false}
                  style={{
                    position: 'absolute',
                    left: 0,
                    right: 0,
                    top: (i() * size()) / bands().length,
                    height: size() / bands().length,
                    overflow: 'hidden',
                  }}
                >
                  <Text
                    class="font-display"
                    style={{
                      ...look(color()),
                      marginTop: -(i() * size()) / bands().length,
                    }}
                  >
                    {name()}
                  </Text>
                </View>
              )}
            </Each>
          </>
        }
      >
        <View style={{flexDirection: 'row'}}>
          <Each of={[...name()]}>
            {(letter, i) => (
              <Text
                accessible={false}
                class="font-display"
                style={{...look(bands()[i()]), textShadow: shadow()}}
              >
                {letter()}
              </Text>
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}

/** The bar across the window's top, as the Flutter app's (lib/ui/app_shell.dart
 * `_topBar`): the logo going home, the search box, and the page buttons. */
export function TopBar() {
  const width = signal(0);
  const text = signal('');
  /** The suggestion the arrow keys marked, -1 for none. */
  const picked = signal(-1);
  const write = (value: string) => {
    picked.set(-1);
    text.set(value);
  };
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
  /** The arrow keys mark a row: the first one only the first
   * (`_SearchFieldState._onKey`). */
  const step = (by: number) => {
    const count = options().length;
    if (count === 0) return;
    const at = picked();
    picked.set(at < 0 ? 0 : (at + by + count) % count);
  };
  let unbind: (() => void) | undefined;
  effect(() => {
    const on = focused();
    untracked(() => {
      unbind?.();
      unbind = on
        ? keymap.bind(
            {
              down: () => step(1),
              up: () => step(-1),
              escape: () => (field?.blur(), focused.set(false)),
            },
            // The arrows move the caret in an input unless taken always.
            {when: 'always', overFocused: true},
          )
        : undefined;
    });
  });
  cleanup(() => unbind?.());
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
    write(query);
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
          variant="bar"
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
            padding: 4,
            minWidth: 38,
          }}
        >
          <Logo name={width() >= WIDE} />
        </Pressable>
      </If>
      <View style={{flex: 1, alignItems: 'center'}}>
        <View
          ref={node => (box = node)}
          onFocusIn={() => focused.set(true)}
          onFocusOut={() => focused.set(false)}
          testID="top-search"
          // A filled field: the theme's surface, its low container in the
          // dark (`inputDecorationTheme`).
          class={`${colorScheme() === 'dark' ? 'bg-card' : 'bg-background'} border border-border rounded-(--radius) focus-within:border-ring`}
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
            onChange={e => {
              // Typing reopens the list Escape closed.
              focused.set(true);
              write(e.value);
            }}
            onSubmit={e => submit(options()[picked()]?.text ?? e.text)}
            style={{flex: 1, fontSize: type.title}}
          />
          <If
            when={text().length > 0}
            else={
              <If when={!touchFirst}>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.small}}
                >
                  {keymap.label('mod+k')}
                </Text>
              </If>
            }
          >
            <Button
              label={tr('Clear')}
              icon="x"
              iconOnly
              variant="ghost"
              size="sm"
              onPress={() => (write(''), field?.focus())}
            />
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
                {(q, i) => (
                  <View
                    class={`${STATE_LAYER} rounded-(--radius) ${i() === picked() ? 'bg-foreground/8' : ''}`}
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
                      accessibilityState={{selected: i() === picked()}}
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
          // A finger's buttons stand side by side, 4 after the search box.
          gap: touchFirst ? 0 : 2,
          marginLeft: touchFirst && width() < WIDE ? -space.xs : 0,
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
          variant={incognito() ? 'secondary' : 'bar'}
          onPress={() => toggleIncognito()}
        />
        <If when={!touchFirst}>
          <If
            when={!componentStatus().checking}
            else={
              <View
                style={{
                  width: 40,
                  height: 40,
                  alignItems: 'center',
                  justifyContent: 'center',
                }}
              >
                <Spinner label={tr('Check for component updates')} />
              </View>
            }
          >
            <Button
              label={tr('Check for component updates')}
              icon="arrowLineDown"
              iconOnly
              variant="bar"
              onPress={() => void checkComponents(true)}
            />
          </If>
        </If>
        <BellButton />
        <View>
          <Button
            label={tr('Settings')}
            icon="gear"
            iconOnly
            fill={page().name === 'settings'}
            variant="bar"
            onPress={() => navigate({name: 'settings'})}
          />
          <If when={updateStatus().news}>
            <View
              class="bg-primary rounded-full"
              testID="update-dot"
              style={{
                position: 'absolute',
                // On the corner of the icon, as Material's small badge.
                top: fingers() ? 12 : 8,
                right: fingers() ? 12 : 8,
                width: 8,
                height: 8,
                pointerEvents: 'none',
              }}
            />
          </If>
        </View>
        <View ref={node => (accountButton = node)}>
          <AccountButton
            onPress={() =>
              account().active
                ? menu.set(!menu())
                : openSettingsGroup('account')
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
                openSettingsGroup('account');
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
