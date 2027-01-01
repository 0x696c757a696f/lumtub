// The YouTube account's settings page (lib/ui/pages/account_settings.dart,
// cookie_sign_in_tile.dart): the browser sign-in, the optional Google
// sign-in, syncing, and the OAuth client the Google sign-in uses.
import {
  type JSX,
  openUrl,
  platform,
  signal,
  type Signal,
  Text,
  untracked,
  View,
} from 'nsh';
import {Account, type WebChannel} from 'lumtub-native';
import {
  account,
  googleSignIn,
  googleSignOut,
  saveClient,
  switchChannel,
  syncAccount,
  syncing,
  webSignIn,
  webSignOut,
  refresh,
} from '../app/account';
import {tr, trMessage} from '../app/l10n';
import {dayOf, timeOf} from '../app/schedule';
import {say} from '../app/say';
import {
  Avatar,
  Button,
  dismiss,
  ErrorBanner,
  expanding,
  Icon,
  Modal,
  space,
  SkeletonRows,
  Spinner,
  TextField,
  Tick,
  type,
} from '../ui';
import {EASE_IN_POINTS, EXPAND} from '../app/motion';
import {LinedRow, RowCard} from './setting-section';
import {
  IconPatch,
  PATCH_INSET,
  PlainRow,
  PlainSwitch,
  SettingRow,
} from './setting-tiles';

const ENABLE_API_URL =
  'https://console.cloud.google.com/apis/library/youtube.googleapis.com';
const API_NOT_ENABLED =
  'The Google Cloud project of this client has not enabled';
/** Whether the cookies are kept behind the user's confirmation; off at first, as the system key already keeps them on this device. */
const presence = signal(false);

/** What confirms it here, where the system has it. */
function presenceName(): string | undefined {
  return platform.os === 'windows'
    ? 'Windows Hello'
    : platform.os === 'macos'
      ? tr('Touch ID or password')
      : undefined;
}

const guardText = (guard: string): string => {
  switch (guard) {
    case 'presence':
      return tr(
        'Protected by {0}: confirmed once the first time it is needed after Lumtub starts',
        presenceName() ?? tr('system confirmation'),
      );
    case 'hardware':
      return tr(
        "Encrypted with this PC's TPM chip; a copy cannot be opened anywhere else",
      );
    case 'keyring':
      return tr('Kept encrypted in the system keychain');
    case 'account':
      return tr(
        'Encrypted with your Windows account (this PC has no usable TPM)',
      );
    case 'file':
      return tr(
        'Protected only by file permissions (this device has no usable system keychain)',
      );
    default:
      return tr('Kept encrypted');
  }
};

/** [iso] as the Flutter app writes the time of the last sync. */
function syncedText(iso: string | null | undefined): string {
  const at = iso ? new Date(iso) : undefined;
  if (!at || Number.isNaN(at.getTime())) return tr('Signed in, not synced yet');
  return tr('Last synced: {0} {1}', dayOf(at), timeOf(at));
}

function Note(props: {children: string}) {
  return (
    <Text
      class="text-muted-foreground select-text"
      style={{fontSize: type.caption, lineHeight: 19}}
    >
      {props.children}
    </Text>
  );
}

/** Buttons in a line, on the next where they do not fit. */
function Actions(props: {start?: number; children: JSX.Element}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        alignItems: 'center',
        gap: space.sm,
        paddingStart: props.start ?? space.lg,
        paddingEnd: space.lg,
        paddingBottom: space.sm,
      }}
    >
      {props.children}
    </View>
  );
}

function Banner(props: {
  message: string;
  action?: {label: string; onPress: () => void};
}) {
  return (
    <View style={{paddingHorizontal: space.lg, paddingBottom: space.sm}}>
      <ErrorBanner
        text={props.message}
        action={props.action?.label}
        onRetry={props.action?.onPress}
      />
    </View>
  );
}

/** A sign-in's state with its buttons under the words, not beside them, so
 * a phone's width or large text never squeezes them out (`SignInRow`). */
function SignInRow(props: {
  leading: JSX.Element;
  title: string;
  subtitle: string;
  children?: JSX.Element;
}) {
  return (
    <>
      <PlainRow
        look="loose"
        leading={props.leading}
        title={props.title}
        subtitle={props.subtitle}
      />
      <If when={props.children}>
        {children => <Actions start={72}>{children()}</Actions>}
      </If>
    </>
  );
}

/** Shows or hides what is under a row, as `ExpansionTile` moves it. */
function turn(open: Signal<boolean>) {
  expanding(EXPAND.tile, EASE_IN_POINTS);
  open.set(!open());
}

/** One sign-in: its number (a tick once it is in), what it is for, and its
 * controls, folded away until they are wanted. */
function Section(props: {
  number: number;
  title: string;
  purpose: string;
  signedIn: boolean;
  /** Whether its controls show at first. */
  expanded: boolean;
  children: JSX.Element;
}) {
  const open = signal(untracked(() => props.expanded));
  return (
    <View style={{marginBottom: space.md}}>
      <RowCard>
        <PlainRow
          look="heading"
          leading={
            <View
              class={`rounded-full ${props.signedIn ? 'bg-primary' : 'bg-raised'}`}
              style={{
                width: 24,
                height: 24,
                alignItems: 'center',
                justifyContent: 'center',
              }}
            >
              <If
                when={props.signedIn}
                else={
                  <Text
                    class="text-muted-foreground"
                    style={{fontSize: type.caption, fontWeight: '600'}}
                  >
                    {String(props.number)}
                  </Text>
                }
              >
                <Icon name="check" size={16} tone="primary-foreground" />
              </If>
            </View>
          }
          title={props.title}
          subtitle={props.purpose}
          expanded={open()}
          onPress={() => turn(open)}
        />
        <If when={open()}>
          <View style={{paddingBottom: space.sm}}>{props.children}</View>
        </If>
      </RowCard>
    </View>
  );
}

/** Asks before signing out, with a box (off) to also delete the playlists syncing copied from YouTube. */
function SignOutDialog(props: {
  open: Signal<boolean>;
  title: string;
  content: string;
  onConfirm: (forget: boolean) => void;
}) {
  const forget = signal(false);
  // The box starts unticked every time.
  const close = () => {
    props.open.set(false);
    forget.set(false);
  };
  return (
    <Modal
      open={props.open()}
      title={props.title}
      onClose={close}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(close)}
          />
          <Button
            label={tr('Sign out')}
            variant="primary"
            onPress={() => {
              const also = forget();
              close();
              props.onConfirm(also);
            }}
          />
        </>
      }
    >
      <Text class="text-foreground" style={{fontSize: type.body}}>
        {props.content}
      </Text>
      <Tick
        label={tr('Also delete the playlists synced from YouTube')}
        checked={forget()}
        onChange={on => forget.set(on)}
      >
        <Text class="text-foreground" style={{fontSize: type.body}}>
          {tr('Also delete the playlists synced from YouTube')}
        </Text>
      </Tick>
    </Modal>
  );
}

/** The picked cookies.txt the user is asked about. */
const picked = signal<string | undefined>(undefined);
/** Whether the picked file is wiped and deleted once imported; on, as in the Flutter app. */
const wipe = signal(true);

/** Takes the youtube.com cookies of a cookies.txt the user picks. */
async function pickCookies(): Promise<void> {
  let path;
  try {
    path = await Account.pickCookieFile(tr('Cookie file'));
  } catch {
    say(tr('Could not open the file'));
    return;
  }
  if (path) {
    wipe.set(true);
    picked.set(path);
  }
}

function ImportDialog() {
  const close = () => picked.set(undefined);
  return (
    <Modal
      open={picked() !== undefined}
      title={tr('Import cookies.txt?')}
      onClose={close}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(close)}
          />
          <Button
            label={tr('Import')}
            variant="primary"
            onPress={() => {
              const path = picked();
              close();
              if (path === undefined) return;
              Account.webImportFile(path, presence(), wipe());
              refresh();
            }}
          />
        </>
      }
    >
      <Text class="text-foreground" style={{fontSize: type.body}}>
        {tr(
          'Only the youtube.com cookies are taken and kept encrypted on this device.',
        )}
      </Text>
      <Tick
        label={tr('Wipe and delete the file after importing (recommended)')}
        checked={wipe()}
        onChange={on => wipe.set(on)}
      >
        <View style={{flex: 1}}>
          <Text class="text-foreground" style={{fontSize: type.body}}>
            {tr('Wipe and delete the file after importing (recommended)')}
          </Text>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr(
              'A cookies.txt left on disk is plain text: anyone who gets it can use your account.',
            )}
          </Text>
        </View>
      </Tick>
    </Modal>
  );
}

const allOut = signal(false);

/** Settings' own "Sign out" row while any sign-in is there: it ends both.
 * A row of the groups' card, or of the [side] list on a wide window. */
export function SignOutRow(props: {
  /** Draws it as a row of the side list. */
  row?: (onPress: () => void) => JSX.Element;
}) {
  return (
    <If when={account().webSignedIn || account().googleState === 'signedIn'}>
      <If
        when={props.row}
        else={
          <LinedRow start={PATCH_INSET}>
            <SettingRow
              icon="signOut"
              leading={<IconPatch icon="signOut" />}
              title={tr('Sign out')}
              onPress={() => allOut.set(true)}
            />
          </LinedRow>
        }
      >
        {row => row()(() => allOut.set(true))}
      </If>
      <SignOutDialog
        open={allOut}
        title={tr('Sign out?')}
        content={tr(
          'The sign-ins saved on this device will be deleted. Subscriptions and playlists stay on this device.',
        )}
        onConfirm={forget => {
          const web = account().webSignedIn;
          if (web) webSignOut(forget);
          if (account().googleState === 'signedIn')
            void googleSignOut(forget && !web);
        }}
      />
    </If>
  );
}

const webOut = signal(false);
const googleOut = signal(false);

function ProtectRow(props: {
  name: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <PlainSwitch
      look="loose"
      title={tr('Protect with {0}', props.name)}
      subtitle={tr(
        'Confirm once the first time the sign-in is needed after Lumtub starts. Other programs on the computer cannot open the cookies unnoticed.',
      )}
      checked={props.checked}
      disabled={props.disabled}
      onChange={props.onChange}
    />
  );
}

/** The cookie sign-in: a browser window of its own, or a cookies.txt. */
function CookieSignIn() {
  const now = account;
  const name = presenceName();
  return (
    <>
      <If
        when={!now().webWaiting}
        else={
          <SignInRow
            leading={<Spinner size={24} />}
            title={
              now().webReading
                ? tr('Reading the sign-in…')
                : now().webBrowser
                  ? tr('Sign in to YouTube in the {0} window', now().webBrowser)
                  : tr('Opening the browser…')
            }
            subtitle={tr(
              "Once YouTube's home page shows, close this browser window and Lumtub reads the sign-in. It is a separate temporary window and never touches your usual browser's data.",
            )}
          >
            <If when={now().webBrowser && !now().webReading}>
              <Button
                label={tr('Cancel')}
                variant="ghost"
                onPress={() => (Account.webCancel(), refresh())}
              />
            </If>
          </SignInRow>
        }
      >
        <If
          when={now().webSignedIn}
          else={
            <>
              <SignInRow
                leading={<Icon name="globe" size={24} tone="primary" />}
                title={tr('Signed out')}
                subtitle={tr(
                  "Sign in in a temporary browser window. Lumtub takes only the youtube.com cookies, keeps them encrypted, then deletes all of that window's data.",
                )}
              >
                <Button
                  label={tr('Sign in with a browser')}
                  variant="tonal"
                  onPress={() => webSignIn(presence())}
                />
              </SignInRow>
              <If when={name}>
                {n => (
                  <ProtectRow
                    name={n()}
                    checked={presence()}
                    onChange={on => presence.set(on)}
                  />
                )}
              </If>
              <Actions>
                <Button
                  label={tr('Import a cookies.txt instead')}
                  icon="fileText"
                  variant="ghost"
                  onPress={() => void pickCookies()}
                />
              </Actions>
            </>
          }
        >
          <SignInRow
            leading={<Icon name="lock" size={24} tone="primary" />}
            title={tr('Signed in with a browser')}
            subtitle={`${tr('Lumtub uses this sign-in for your account')}\n${guardText(now().webGuard)}`}
          >
            <Button label={tr('Exit')} onPress={() => webOut.set(true)} />
          </SignInRow>
          <If when={name}>
            {n => (
              <ProtectRow
                name={n()}
                checked={now().webGuard === 'presence'}
                disabled={now().webResealing}
                onChange={on => (Account.webReseal(on), refresh())}
              />
            )}
          </If>
        </If>
      </If>
      <If when={now().webError}>
        {error => <Banner message={trMessage(error())} />}
      </If>
      <View
        style={{
          paddingHorizontal: space.lg,
          paddingTop: space.xs,
          paddingBottom: space.sm,
        }}
      >
        <Note>
          {tr(
            "Cookies are the account's signed-in session, so a secondary account is a good idea. They stay in Lumtub's native core, out of reach of the interface and the log, and go only to youtube.com. Signing out of all devices in your Google account ends them.",
          )}
        </Note>
      </View>
    </>
  );
}

const switching = signal(false);

/** Lists the channels of the signed-in Google account to pick one. */
function ChannelDialog() {
  const channels = signal<WebChannel[] | null | undefined>(undefined);
  const chosen = signal<string | null>(null);
  const drop = signal(true);
  // Each opening reads the channels anew.
  let asked = 0;
  const close = () => {
    switching.set(false);
    asked++;
    channels.set(undefined);
  };
  const load = () => {
    const at = ++asked;
    chosen.set(account().webPageId ?? null);
    drop.set(true);
    Account.webChannels().then(
      list => at === asked && channels.set(list),
      () => at === asked && channels.set(null),
    );
  };
  return (
    <Modal
      open={switching()}
      title={tr('Switch channel')}
      onClose={close}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(close)}
          />
          <If when={(channels()?.length ?? 0) >= 2}>
            <Button
              label={tr('Switch channel')}
              variant="primary"
              disabled={chosen() === (account().webPageId ?? null)}
              onPress={() => {
                const [page, remove] = [chosen(), drop()];
                close();
                void switchChannel(page, remove);
              }}
            />
          </If>
        </>
      }
    >
      <If when={switching() && channels() === undefined && (load(), true)}>
        <SkeletonRows rows={2} avatar={40} />
      </If>
      <If when={channels() === null}>
        <Text class="text-foreground" style={{fontSize: type.body}}>
          {tr('Could not read the channels')}
        </Text>
      </If>
      <If when={channels()?.length === 1 || channels()?.length === 0}>
        <Text class="text-foreground" style={{fontSize: type.body}}>
          {tr('This Google account has only one channel')}
        </Text>
      </If>
      <If when={(channels()?.length ?? 0) >= 2}>
        <Each of={channels() ?? []}>
          {channel => (
            <SettingRow
              icon="userCircle"
              leading={
                <Avatar
                  channel={{
                    name: channel().name,
                    avatar: channel().photo ?? '',
                  }}
                  size={40}
                />
              }
              title={channel().name}
              subtitle={channel().handle ?? ''}
              onPress={() => chosen.set(channel().pageId ?? null)}
            >
              <If when={(channel().pageId ?? null) === chosen()}>
                <Icon name="check" size={20} tone="primary" />
              </If>
            </SettingRow>
          )}
        </Each>
        <Tick
          label={tr(
            "Remove the current channel's subscriptions from the library",
          )}
          checked={drop()}
          onChange={on => drop.set(on)}
        >
          <Text class="text-foreground" style={{fontSize: type.body}}>
            {tr("Remove the current channel's subscriptions from the library")}
          </Text>
        </Tick>
      </If>
    </Modal>
  );
}

/** Whether the account's lists are being read right now. */
const busy = () => syncing() || account().syncing;

/** How the account's lists stand. */
const syncState = () =>
  busy()
    ? tr('Syncing subscriptions and playlists…')
    : syncedText(account().lastSync);

function SyncButton() {
  return (
    <Button
      label={tr('Sync now')}
      icon="arrowsCounterClockwise"
      variant="tonal"
      busy={busy()}
      disabled={busy()}
      onPress={() => void syncAccount()}
    />
  );
}

function BrowserSection() {
  return (
    <Section
      number={1}
      title={tr('Browser sign-in')}
      purpose={tr(
        'Recommended. Your YouTube home feed, history, Watch Later and playlists; like, comment, subscribe and save to playlists; community posts, live chat and members-only videos',
      )}
      signedIn={account().webSignedIn}
      expanded
    >
      <CookieSignIn />
      <If when={account().webSignedIn}>
        <SignInRow
          leading={
            <Avatar
              channel={{
                name: account().name ?? '',
                avatar: account().avatar ?? '',
              }}
              size={40}
            />
          }
          title={account().name ?? tr('YouTube account')}
          subtitle={tr(
            'Lumtub uses this channel for subscriptions, playlists, likes and history',
          )}
        >
          <Button
            label={tr('Switch channel')}
            icon="arrowsLeftRight"
            disabled={syncing()}
            onPress={() => switching.set(true)}
          />
        </SignInRow>
        <Actions>
          <SyncButton />
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption, lineHeight: 16}}
          >
            {syncState()}
          </Text>
        </Actions>
      </If>
      <SignOutDialog
        open={webOut}
        title={tr('Sign out of the browser sign-in?')}
        content={tr(
          'The cookies saved on this device are deleted. Followed channels and playlists stay on this device.',
        )}
        onConfirm={webSignOut}
      />
      <ChannelDialog />
      <ImportDialog />
    </Section>
  );
}

function GoogleSection() {
  const now = account;
  return (
    <Section
      number={2}
      title={tr('Google sign-in')}
      purpose={tr(
        "Optional. Does the same through YouTube's official API, if the browser sign-in does not work for you; it needs a Google Cloud client and has a daily limit",
      )}
      signedIn={now().googleState === 'signedIn'}
      expanded={now().googleState !== 'signedOut' || !!now().error}
    >
      <If when={now().googleState === 'signedIn'}>
        <SignInRow
          leading={
            <Avatar
              channel={{
                name: now().googleName ?? '',
                avatar: now().googleAvatar ?? '',
              }}
              size={40}
            />
          }
          title={now().googleName ?? tr('YouTube account')}
          subtitle={syncState()}
        >
          <If when={!now().canWrite}>
            <Button
              label={tr('Sign in again to enable likes and comments')}
              variant="tonal"
              onPress={googleSignIn}
            />
          </If>
        </SignInRow>
        <Actions>
          <SyncButton />
          <Button label={tr('Sign out')} onPress={() => googleOut.set(true)} />
        </Actions>
      </If>
      <If when={now().googleState === 'signingIn'}>
        <SignInRow
          leading={<Spinner size={24} />}
          title={tr('Finish signing in in your browser')}
          subtitle={tr(
            "The Google sign-in page has opened in your default browser. You'll return here automatically when done.",
          )}
        >
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => (Account.googleCancel(), refresh())}
          />
        </SignInRow>
      </If>
      <If when={now().googleState === 'signedOut'}>
        <SignInRow
          leading={<Icon name="userCircle" size={24} tone="primary" />}
          title={tr('Signed out')}
          subtitle={
            now().client === ''
              ? tr(
                  'This build has no built-in Google client. Enter your own client below first.',
                )
              : tr(
                  'After signing in you can import subscriptions, playlists and liked videos, and also like, comment, save to playlists and subscribe.',
                )
          }
        >
          <Button
            label={tr('Sign in')}
            icon="signIn"
            variant="primary"
            disabled={now().client === ''}
            onPress={googleSignIn}
          />
        </SignInRow>
      </If>
      <If when={now().error}>
        {error => (
          <Banner
            message={trMessage(error())}
            action={
              error().startsWith(API_NOT_ENABLED)
                ? {
                    label: tr('Enable it'),
                    onPress: () => void openUrl(ENABLE_API_URL),
                  }
                : undefined
            }
          />
        )}
      </If>
      <ClientSettings />
      <SignOutDialog
        open={googleOut}
        title={tr('Sign out of Google?')}
        content={tr(
          "This deletes the sign-in credentials saved on this device and asks Google to revoke Lumtub's access. Imported followed channels and playlists are kept.",
        )}
        onConfirm={forget => void googleSignOut(forget)}
      />
    </Section>
  );
}

/** The user's own Google Cloud OAuth client, for builds without one or for people who prefer their own quota. */
function ClientSettings() {
  const id = signal(account().customId);
  const secret = signal(account().customSecret);
  const open = signal(untracked(() => account().client === ''));
  // The secret may be left empty.
  const valid = () => id().trim().endsWith('.apps.googleusercontent.com');
  return (
    <>
      <PlainRow
        look="loose"
        leading={
          <Icon
            name="key"
            size={24}
            tone={open() ? 'primary' : 'muted-foreground'}
          />
        }
        title={tr('Custom Google client')}
        subtitle={
          account().customId
            ? tr('Using your own client')
            : account().client === ''
              ? tr('Not set')
              : tr('Using the built-in client')
        }
        expanded={open()}
        onPress={() => turn(open)}
      />
      <If when={open()}>
        <View style={{paddingHorizontal: space.lg, paddingBottom: space.lg}}>
          <Note>
            {tr(
              '1. Create a project in the Google Cloud console, then enable YouTube Data API v3 in that project (the first button below; check that this project is selected at the top, then click "Enable"). Without it, signing in reports that YouTube Data API v3 is not enabled.\n2. Set up the OAuth consent screen with user type "External" and add your own Google account as a test user.\n3. Under "Credentials", create an OAuth client ID of type "Desktop app" and enter its client ID and secret below.',
            )}
          </Note>
          <View
            style={{
              flexDirection: 'row',
              flexWrap: 'wrap',
              columnGap: space.sm,
              paddingTop: space.xs,
              paddingBottom: space.sm,
            }}
          >
            <Button
              label={tr('Enable YouTube Data API v3')}
              icon="arrowSquareOut"
              variant="ghost"
              onPress={() => void openUrl(ENABLE_API_URL)}
            />
            <Button
              label={tr('Create OAuth client')}
              icon="arrowSquareOut"
              variant="ghost"
              onPress={() =>
                void openUrl(
                  'https://console.cloud.google.com/apis/credentials',
                )
              }
            />
          </View>
          <View style={{gap: space.sm, paddingBottom: space.md}}>
            <TextField
              label={tr('Client ID')}
              placeholder="…apps.googleusercontent.com"
              value={id()}
              onChange={id.set}
            />
            <TextField
              label={tr('Client secret')}
              secret
              value={secret()}
              onChange={secret.set}
            />
          </View>
          <View style={{flexDirection: 'row', gap: space.sm}}>
            <Button
              label={tr('Save')}
              variant="tonal"
              disabled={!valid()}
              onPress={() => void saveClient(id().trim(), secret().trim())}
            />
            <If when={account().customId}>
              <Button
                label={
                  account().hasBuiltIn
                    ? tr('Revert to built-in client')
                    : tr('Clear')
                }
                variant="ghost"
                onPress={() => {
                  id.set('');
                  secret.set('');
                  void saveClient('', '');
                }}
              />
            </If>
          </View>
        </View>
      </If>
    </>
  );
}

/** The browser sign-in, the optional Google sign-in, sync, and the OAuth client Google's uses. */
export function AccountSettings() {
  return (
    <View>
      <View
        style={{
          paddingHorizontal: space.xs,
          paddingBottom: space.md,
          gap: 2,
        }}
      >
        <Text
          class="text-foreground"
          style={{fontSize: type.body, lineHeight: 20, fontWeight: '600'}}
        >
          {tr('Signing in is optional')}
        </Text>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, lineHeight: 16}}
        >
          {tr(
            'Search and playback work without it. Most people need only the browser sign-in; ticked ones are signed in.',
          )}
        </Text>
      </View>
      <BrowserSection />
      <GoogleSection />
      <View style={{paddingHorizontal: space.lg, paddingVertical: space.md}}>
        <Note>
          {tr(
            'If you use both, sign in to the same Google account in each; the browser sign-in is used first. Sign-ins are kept encrypted on this device. Lumtub changes your account only when you like, comment, save or subscribe in it, and never uploads your local watch history unless you turn that on. Playback does not use an account unless you allow it.',
          )}
        </Note>
      </View>
    </View>
  );
}
