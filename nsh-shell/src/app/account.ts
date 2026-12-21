// The YouTube account (lib/app/account_controller.dart): signing in, syncing
// its subscriptions and playlists into what this device keeps, and the
// likes, comments, saves and subscriptions the user asks for. The sign-ins
// and everything made with them are on the Rust side (`Account`); this reads
// its state while a sign-in or a sync is going on.
import {openUrl, platform, signal} from 'nsh';
import {
  Account,
  type AccountState,
  type Notice,
  type RemotePlaylist,
  type VideoSummary,
} from 'lumtub-native';
import {followAll, unfollowAll} from './follows';
import {language, tr, trMessage} from './l10n';
import {mirrorRemote, playlist, REMOTE} from './playlists';
import {
  bellCount,
  incognito,
  recordHistory,
  syncHistoryToYoutube,
} from './preferences';
import {say} from './say';

/** How often the state is read while something is going on, in milliseconds. */
const POLL_EVERY = 1000;

export const account = signal<AccountState>(Account.state());
/** A sync is running (the Rust side tells a moment later). */
export const syncing = signal(false);
/** How the account rated the videos asked about, by id (`ratingOf`). */
const ratings = signal<Record<string, string>>({});
/** What the ratings were when read, to tell the count how it changed. */
const loaded: Record<string, string> = {};
/** Videos whose uploader turned rating off, learned when rating failed. */
const ratingOffFor = signal<string[]>([]);
let timer: ReturnType<typeof setInterval> | undefined;
let wasSigningIn = false;

/** Whether something is going on that the state is read for. */
function busy(now: AccountState): boolean {
  return (
    now.webWaiting ||
    now.webResealing ||
    now.googleState === 'signingIn' ||
    now.syncing ||
    now.syncWanted ||
    syncing()
  );
}

/** Reads the state again; a new sign-in is synced, and the poll runs while something is going on. */
export function refresh(): void {
  const before = account();
  const now = Account.state();
  account.set(now);
  if (
    before.webSignedIn !== now.webSignedIn ||
    before.webUnlocked !== now.webUnlocked ||
    before.webSignIns !== now.webSignIns
  )
    updateBell();
  if (wasSigningIn && now.googleState === 'signedIn')
    say(tr('Signed in as {0}', now.googleName ?? tr('YouTube account')));
  wasSigningIn = now.googleState === 'signingIn';
  if (now.syncWanted && !syncing()) void syncAccount();
  if (busy(now) && timer === undefined)
    timer = setInterval(refresh, POLL_EVERY);
  if (!busy(now) && timer !== undefined) {
    clearInterval(timer);
    timer = undefined;
  }
}

/** Loads what was kept; the system's prompt to open the browser sign-in says [reason]. */
export function startAccount(): void {
  account.set(
    Account.open(tr('Lumtub wants to use your saved YouTube sign-in')),
  );
  refresh();
}

/** Why nothing can be done as the account, said; whether it can (`_writable`). */
function writable(): boolean {
  if (account().canAct) return true;
  say(
    account().googleState === 'signedIn'
      ? tr(
          'Sign in to Google again to grant permissions for likes, comments and more',
        )
      : tr(
          'Sign in with a browser (cookies) in Settings › YouTube account first',
        ),
  );
  return false;
}

function failed(what: string, error: unknown): void {
  say(tr('{0}: {1}', what, trMessage(error)));
}

// Signing in and out.

/** Opens the browser window of its own; the cookies are kept once it is closed.
 * On Android and iOS no other app's cookies can be read, so Google's sign-in
 * opens in a page of Lumtub's own (WebSignInActivity, ios_web_sign_in.rs)
 * that hands the cookies over. */
export function webSignIn(presence: boolean): void {
  if (platform.os === 'android' || platform.os === 'ios')
    Account.webPageSignIn(presence);
  else Account.webBrowserSignIn(presence);
  refresh();
}

export function webSignOut(forget: boolean): void {
  Account.webSignOut();
  clearRatings();
  if (forget) forgetSynced();
  refresh();
}

/** Opens Google's page in the browser; it comes back to this computer by itself. */
export function googleSignIn(): void {
  try {
    const url = Account.googleStart([
      tr('Signed in successfully'),
      tr('You can close this page and return to Lumtub.'),
      tr("Sign-in wasn't completed"),
      tr('Go back to Lumtub and try again.'),
    ]);
    openUrl(url).catch(() => {
      Account.googleCancel();
      say(tr("Couldn't open the browser"));
    });
  } catch (error) {
    say(trMessage(error));
  }
  refresh();
}

export async function googleSignOut(forget: boolean): Promise<void> {
  await Account.googleSignOut();
  if (forget) forgetSynced();
  refresh();
}

/** Uses the user's own Google Cloud client, or the built-in one when [id] is empty. */
export async function saveClient(id: string, secret: string): Promise<void> {
  const wasSignedIn = account().googleState === 'signedIn';
  try {
    await (id ? Account.saveClient(id, secret) : Account.clearClient());
    say(
      wasSignedIn
        ? tr('Client changed. Please sign in again')
        : tr('Client saved'),
    );
  } catch (error) {
    say(trMessage(error));
  }
  refresh();
}

/** Acts as the channel [pageId] of the Google account, or its own when none, then syncs it. With
 * [dropPrevious], the subscriptions of the channel acted as until now leave
 * what is followed, except those the new one has too (`switchChannel`). */
export async function switchChannel(
  pageId: string | null,
  dropPrevious: boolean,
): Promise<void> {
  if (!account().webSignedIn || syncing()) return;
  let previous: string[] | undefined;
  if (dropPrevious)
    previous = await Account.subscriptions().then(
      list => list.map(c => c.id),
      () => undefined,
    );
  try {
    await Account.webSetChannel(pageId);
  } catch (error) {
    say(trMessage(error));
    return;
  }
  clearRatings();
  refresh();
  await syncAccount(previous);
}

// Syncing.

/** Follows every subscribed channel and mirrors the account's playlists,
 * including liked videos. With [replacing], the subscriptions of another
 * channel copied before leave, those of them the account no longer has. */
export async function syncAccount(replacing?: string[]): Promise<void> {
  if (syncing() || !account().active) return;
  syncing.set(true);
  const asked = Account.sync(new Date().toISOString());
  refresh();
  try {
    const result = await asked;
    if (!result.ran) return;
    const {added} = followAll(result.channels);
    if (replacing) {
      const kept = new Set(result.channels.map(c => c.id));
      unfollowAll(replacing.filter(id => !kept.has(id)));
    }
    mirrorRemote(
      result.playlists.map(l => ({
        id: l.id,
        name: l.id === result.likes ? tr('Liked videos') : l.title,
        items: l.items,
      })),
      result.unlisted,
    );
    say(
      tr(
        'Sync complete: {0} subscriptions ({1} new), {2} playlists',
        result.channels.length,
        added,
        result.playlists.length,
      ),
    );
  } catch (error) {
    say(trMessage(error));
  } finally {
    syncing.set(false);
    refresh();
  }
}

/** Deletes the copies of the account's playlists, Liked videos among
 * them, that syncing made; the user's own lists stay. */
export function forgetSynced(): void {
  mirrorRemote([]);
}

// Ratings.

function clearRatings(): void {
  ratings.set({});
  for (const id of Object.keys(loaded)) delete loaded[id];
}

/** How the account rated [id], once [loadRating] has asked; none before. */
export function ratingOf(id: string): string | undefined {
  return ratings()[id];
}

export function ratingOff(id: string): boolean {
  return ratingOffFor().includes(id);
}

export async function loadRating(id: string): Promise<void> {
  if (!account().canAct || id in ratings()) return;
  try {
    const rating = await Account.rating(id);
    loaded[id] = rating;
    ratings.set({...ratings(), [id]: rating});
  } catch {
    // Not read: the buttons show it unrated.
  }
}

/** Keeps the copy of Liked videos in step with a like. */
function mirrorLike(video: VideoSummary, liked: boolean): void {
  const id = account().likes;
  const copy = id ? playlist(`${REMOTE}${id}`) : undefined;
  if (!id || !copy) return;
  const others = copy.items.filter(v => v.id !== video.id);
  mirrorRemote(
    [{id, name: copy.name, items: liked ? [video, ...others] : others}],
    true,
  );
}

/** Likes or dislikes [video], or takes the rating back when it already is [rating]. */
export async function rate(
  video: VideoSummary,
  rating: 'like' | 'dislike',
): Promise<void> {
  if (!writable()) return;
  const previous = ratings()[video.id] ?? 'none';
  const next = previous === rating ? 'none' : rating;
  ratings.set({...ratings(), [video.id]: next});
  try {
    await Account.rate(video.id, next);
    mirrorLike(video, next === 'like');
    say(
      next === 'like'
        ? tr('Liked')
        : next === 'dislike'
          ? tr('Disliked. YouTube will show fewer similar recommendations')
          : tr('Canceled'),
    );
  } catch (error) {
    ratings.set({...ratings(), [video.id]: previous});
    const off = tr('The uploader turned off likes and dislikes for this video');
    if (trMessage(error) === off) {
      ratingOffFor.set([...ratingOffFor(), video.id]);
      say(off);
    } else {
      failed(tr('Action failed'), error);
    }
  }
}

// Comments, playlists and subscriptions.

/** Posts [text] under [video], or as a reply to comment [parent]; whether it was posted. The
 * browser sign-in writes in the comment box the comments page named:
 * [params] is the video's or the comment's. */
export async function postComment(
  video: string,
  text: string,
  parent?: string,
  params?: string,
): Promise<boolean> {
  if (!writable() || !text.trim()) return false;
  try {
    await Account.comment(video, text, parent, params);
    say(parent ? tr('Reply posted') : tr('Comment posted'));
    return true;
  } catch (error) {
    failed(tr("Couldn't post"), error);
    return false;
  }
}

/** The account's own playlists, for saving a video to one. */
export async function remotePlaylists(): Promise<RemotePlaylist[]> {
  if (!writable()) return [];
  try {
    return await Account.playlists();
  } catch (error) {
    failed(tr("Couldn't read YouTube playlists"), error);
    return [];
  }
}

/** The account's playlists on YouTube, read for Playlists' "YouTube
 * account" section (`youtubePlaylists`). */
export const youtubePlaylists = signal<RemotePlaylist[]>([]);
export const youtubePlaylistsLoading = signal(false);
let playlistsRead = false;

/** Reads the account's YouTube playlists again (`loadYoutubePlaylists`). */
export async function loadYoutubePlaylists(): Promise<void> {
  if (!account().webSignedIn || youtubePlaylistsLoading()) return;
  playlistsRead = true;
  youtubePlaylistsLoading.set(true);
  try {
    const found = await Account.playlists();
    if (account().webSignedIn) youtubePlaylists.set(found);
  } catch {
    // Not read: the section shows Watch later and Liked videos only.
  } finally {
    youtubePlaylistsLoading.set(false);
  }
}

/** Reads them the first time Playlists shows (`ensureYoutubePlaylists`). */
export function ensureYoutubePlaylists(): void {
  if (!playlistsRead) void loadYoutubePlaylists();
}

/** Whether [id] is the account's own playlist, read signed in. */
export function isAccountPlaylist(id: string): boolean {
  return (
    account().webSignedIn &&
    (id === 'WL' || id === 'LL' || youtubePlaylists().some(l => l.id === id))
  );
}

/** Adds [video] to the account's [playlist], creating a private playlist named [title] first when only that is given. */
export async function saveToPlaylist(
  video: VideoSummary,
  playlist: string | undefined,
  title?: string,
): Promise<void> {
  if (!writable()) return;
  try {
    const target = await Account.saveToPlaylist(video.id, playlist, title);
    const copy = playlistCopy(target.id);
    mirrorRemote(
      [
        {
          id: target.id,
          name: target.title || copy?.name || '',
          items: [...(copy?.items.filter(v => v.id !== video.id) ?? []), video],
        },
      ],
      true,
    );
    say(
      tr('Saved to YouTube playlist "{0}"', target.title || copy?.name || ''),
    );
  } catch (error) {
    failed(tr('Save failed'), error);
  }
}

/** Copies [items] to the account as a new private playlist named [name], in
 * this order, and keeps a copy of it as for the account's other playlists. */
export async function uploadPlaylist(
  name: string,
  items: VideoSummary[],
): Promise<void> {
  if (!writable() || items.length === 0) return;
  try {
    const target = await Account.uploadPlaylist(
      name,
      items.map(v => v.id),
    );
    mirrorRemote([{id: target.id, name: target.title, items}], true);
    say(tr('Uploaded to YouTube as the private playlist "{0}"', target.title));
  } catch (error) {
    failed(tr('Upload failed'), error);
  }
}

/** Whether the account's playlist [id] can be put in order from here: with
 * the browser sign-in, and not Liked videos, whose order is the order of the
 * likes (`canReorder`). */
export function canReorder(id: string): boolean {
  return account().webSignedIn && id !== account().likes && id !== 'LL';
}

/** Puts the account's playlist [id] in the order of [items] on YouTube,
 * moving only the videos out of place (`pushPlaylistOrder`). */
export async function pushPlaylistOrder(
  id: string,
  items: VideoSummary[],
): Promise<void> {
  if (!writable()) return;
  if (!canReorder(id)) {
    say(
      tr('Changing the order on YouTube needs the browser (cookies) sign-in'),
    );
    return;
  }
  try {
    const moved = await Account.pushPlaylistOrder(
      id,
      items.map(v => v.id),
    );
    say(
      moved === 0
        ? tr('The order on YouTube is already the same')
        : tr('Order saved on YouTube ({0} videos moved)', moved),
    );
  } catch (error) {
    failed(tr("Couldn't change the order on YouTube"), error);
  }
}

function playlistCopy(id: string) {
  return playlist(`${REMOTE}${id}`);
}

/** Subscribes to or unsubscribes from [channel] on YouTube, when the account can. */
export async function setSubscribed(
  channel: string,
  subscribed: boolean,
): Promise<void> {
  if (!account().canAct) return;
  try {
    await Account.subscribe(channel, subscribed);
  } catch (error) {
    failed(
      subscribed
        ? tr('YouTube subscription failed')
        : tr("Couldn't unsubscribe on YouTube"),
      error,
    );
  }
}

// The watch history on YouTube.

/** The video being watched and how far it got, for [finishWatching]. */
let watching: {id: string; position: number; duration: number} | undefined;

/** Whether what was watched is added to the account's history: with the
 * browser sign-in, the setting on, local history on and not incognito
 * (`_reportWatchedToYoutube`). */
export function reportsWatched(): boolean {
  return (
    account().webSignedIn &&
    syncHistoryToYoutube() &&
    recordHistory() &&
    !incognito()
  );
}

/** The video [id] is at [position] of [duration] seconds. Another video
 * than the one before ends that one first. */
export function noteWatching(
  id: string,
  position: number,
  duration: number,
): void {
  if (watching && watching.id !== id) finishWatching();
  watching = {id, position, duration};
}

/** The video watched is left: its stay is added to the account's YouTube
 * history, as the website does, when the settings say so. */
export function finishWatching(): void {
  const left = watching;
  watching = undefined;
  if (!left || !reportsWatched()) return;
  Account.webWatched(left.id, left.position, left.duration, language()).catch(
    () => undefined,
  );
}

// The bell: the account's YouTube notifications.

/** How often the count is asked, in milliseconds (PERFORMANCE.md). */
export const BELL_EVERY = 15 * 60 * 1000;
/** The longest wait after failures, in milliseconds. */
const BELL_LONGEST = 2 * 60 * 60 * 1000;

/** New notifications since the list was last opened. */
export const unseen = signal(0);
/** The list, newest first, once [openBell] read it. */
export const notices = signal<Notice[]>([]);
export const noticesLoading = signal(false);
/** Why the last page could not be read, said; empty when it was. */
export const noticesError = signal('');
/** The first page was read since the list was opened. */
export const noticesLoaded = signal(false);
/** What asks for the page after the ones read. */
const more = signal<string | null>(null);
export const noticesMore = () => more() !== null;

let bellTimer: ReturnType<typeof setTimeout> | undefined;
/** The window shows: nothing is counted while it is hidden or minimized. */
let bellVisible = true;
let bellFailures = 0;
let bellCounting = false;
/** Pages read, so a reply for a list opened earlier is dropped. */
let bellGeneration = 0;
/** When the count was last asked, in `Date.now()` milliseconds. */
let bellAsked = 0;
const recording = new Set<string>();

/** Whether the bell shows: the browser sign-in is there. */
export function bellAvailable(): boolean {
  return account().webSignedIn;
}

/** The wait after a count: [BELL_EVERY], doubled for each failure in a row
 * up to [BELL_LONGEST], with a tenth more or less of [jitter] (-1 to 1). */
export function bellWait(failures: number, jitter: number): number {
  const base =
    failures === 0
      ? BELL_EVERY
      : Math.min(BELL_EVERY * 2 ** Math.min(failures, 8), BELL_LONGEST);
  return Math.round(base + base * 0.1 * jitter);
}

function stopCounting(): void {
  if (bellTimer !== undefined) clearTimeout(bellTimer);
  bellTimer = undefined;
}

function scheduleCount(after: number): void {
  stopCounting();
  bellTimer = setTimeout(() => {
    bellTimer = undefined;
    void countNew();
  }, after);
}

/** The window shows ([visible]) or is hidden: counting stops while it is
 * hidden and resumes, if it is due, when it shows. */
export function setBellVisible(visible: boolean): void {
  if (visible === bellVisible) return;
  bellVisible = visible;
  updateBell();
}

/** Starts or stops counting after the sign-in or the setting changed;
 * signed out, everything read is forgotten (`NotificationBell.update`). */
export function updateBell(): void {
  if (!bellAvailable()) {
    stopCounting();
    bellAsked = 0;
    bellFailures = 0;
    bellGeneration++;
    unseen.set(0);
    notices.set([]);
    more.set(null);
    noticesLoaded.set(false);
    noticesError.set('');
    return;
  }
  if (!bellCount()) {
    stopCounting();
    bellAsked = 0;
    bellFailures = 0;
    unseen.set(0);
    return;
  }
  if (!bellVisible) {
    stopCounting();
    return;
  }
  if (bellTimer !== undefined || bellCounting) return;
  const since = Date.now() - bellAsked;
  if (bellAsked === 0 || since >= BELL_EVERY) void countNew();
  else scheduleCount(BELL_EVERY - since);
}

/** Asks YouTube how many notifications are new; one count at a time. It
 * waits until the sign-in was opened by something the user did, so the
 * count never brings up Windows Hello on its own. */
export async function countNew(): Promise<void> {
  if (bellCounting || !bellAvailable() || !bellVisible || !bellCount()) return;
  if (!account().webUnlocked) {
    bellAsked = Date.now();
    scheduleCount(BELL_EVERY);
    return;
  }
  bellCounting = true;
  const generation = bellGeneration;
  try {
    const found = await Account.webUnseen(language());
    if (generation !== bellGeneration || !bellCount()) return;
    bellFailures = 0;
    if (found !== unseen()) unseen.set(found);
  } catch {
    bellFailures++;
  } finally {
    bellCounting = false;
    bellAsked = Date.now();
    if (bellAvailable() && bellVisible && bellCount())
      scheduleCount(bellWait(bellFailures, Math.random() * 2 - 1));
  }
}

async function page(first: boolean): Promise<void> {
  const generation = bellGeneration;
  noticesLoading.set(true);
  noticesError.set('');
  try {
    const read = await Account.webNotices(first ? null : more(), language());
    if (generation !== bellGeneration) return;
    const known = new Set(first ? [] : notices().map(n => n.id));
    const before = first ? 0 : notices().length;
    const fresh = read.notices.filter(n => !n.id || !known.has(n.id));
    // A page with the same id twice shows it once.
    const seen = new Set<string>();
    const unique = fresh.filter(
      n => !n.id || (!seen.has(n.id) && seen.add(n.id)),
    );
    notices.set(first ? unique : [...notices(), ...unique]);
    // A later page with nothing new ends the list, so scrolling to its
    // end never asks for the same page over and over.
    more.set(
      !first && notices().length === before ? null : (read.more ?? null),
    );
    noticesLoaded.set(true);
    if (first) unseen.set(0);
  } catch (error) {
    if (generation !== bellGeneration) return;
    noticesError.set(trMessage(error));
  } finally {
    if (generation === bellGeneration) noticesLoading.set(false);
  }
}

/** The user opened the list: reads its first page. YouTube counts the
 * notifications as seen once the list is read. */
export async function openBell(): Promise<void> {
  if (!bellAvailable()) return;
  bellGeneration++;
  more.set(null);
  noticesLoaded.set(false);
  await page(true);
}

/** Reads the page after the ones shown. */
export async function loadMoreNotices(): Promise<void> {
  if (noticesLoading() || more() === null || !noticesLoaded()) return;
  await page(false);
}

/** [notice] was opened: it shows as read, and YouTube is told once. */
export function noticeOpened(notice: Notice): void {
  if (!notice.read)
    notices.set(notices().map(n => (n === notice ? {...n, read: true} : n)));
  const record = notice.record;
  if (notice.read || record == null) return;
  // Bounded: a long session opens a few hundred at most.
  if (recording.size >= 500) recording.clear();
  if (recording.has(record)) return;
  recording.add(record);
  Account.webNoticeRead(record, language()).catch(() => undefined);
}
