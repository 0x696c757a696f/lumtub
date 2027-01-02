// The YouTube account (lib/app/account_controller.dart): signing in, syncing
// its subscriptions and playlists into what this device keeps, and the
// likes, comments, saves and subscriptions the user asks for. The sign-ins
// and everything made with them are on the Rust side (`Account`); this reads
// its state while a sign-in or a sync is going on.
import {effect, lifecycle, platform, signal, untracked} from 'nsh';
import {
  Account,
  type AccountState,
  type Notice,
  NoticeBell,
  type RemotePlaylist,
  type VideoSummary,
  type Watching,
} from 'lumtub-native';
import {followAll, unfollowAll} from './follows';
import {language, tr, trMessage} from './l10n';
import {mirrorRemote, playlist, REMOTE, withVideo} from './playlists';
import {
  bellCount,
  incognito,
  recordHistory,
  syncHistoryToYoutube,
} from './preferences';
import {say} from './say';
import {comeBackPages, openSignIn} from './sign-in';

/** How often the state is read while something is going on, in milliseconds. */
const POLL_EVERY = 1000;

export const account = signal<AccountState>(Account.state());
/** A sync is running (the Rust side tells a moment later). */
export const syncing = signal(false);
/** How the account rated the videos asked about, by id (`ratingOf`). */
const ratings = signal<Record<string, string>>({});
/** The same as they were when their counts were read. */
const loadedRatings = new Map<string, string>();
/** Videos whose uploader turned rating off, learned when rating failed. */
const ratingOffFor = signal<string[]>([]);
let timer: ReturnType<typeof setInterval> | undefined;
let wasSigningIn = false;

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
  if (before.webSignIns !== now.webSignIns) forgetPlaylists();
  if (wasSigningIn && now.googleState === 'signedIn')
    say(tr('Signed in as {0}', now.googleName ?? tr('YouTube account')));
  wasSigningIn = now.googleState === 'signingIn';
  if (now.syncWanted && !syncing()) void syncAccount();
  const busy = now.busy || syncing();
  if (busy && timer === undefined) timer = setInterval(refresh, POLL_EVERY);
  if (!busy && timer !== undefined) {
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
  updateBell();
  // A phone's app in the background counts nothing.
  if (platform.os === 'android' || platform.os === 'ios')
    effect(() => {
      const shown = lifecycle() !== 'background';
      untracked(() => setBellVisible(shown));
    });
}

/** Is told when another channel is acted as. */
let onSwitched: (() => void) | undefined;
export function whenSwitched(told: () => void): void {
  onSwitched = told;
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

/** Opens Google's sign-in for the browser cookies. */
export function webSignIn(presence: boolean): void {
  Account.webSignIn(presence);
  refresh();
}

export function webSignOut(forget: boolean): void {
  Account.webSignOut();
  clearRatings();
  forgetPlaylists();
  if (forget) forgetSynced();
  refresh();
}

/** Opens Google's page in the browser; it comes back to this computer by itself. */
export function googleSignIn(): void {
  try {
    void openSignIn(Account.googleStart(comeBackPages()), Account.googleCancel);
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
  forgetPlaylists();
  refresh();
  await syncAccount(previous);
  onSwitched?.();
}

// Syncing.

/** Follows every subscribed channel and mirrors the account's playlists,
 * including liked videos. With [replacing], the subscriptions of another
 * channel copied before leave, those of them the account no longer has. */
export async function syncAccount(replacing?: string[]): Promise<void> {
  if (syncing() || !account().active) return;
  syncing.set(true);
  const asked = Account.sync(
    new Date().toISOString(),
    replacing ?? [],
    language(),
  );
  refresh();
  try {
    const result = await asked;
    if (!result.ran) return;
    const {added} = followAll(result.channels);
    if (result.left.length > 0) unfollowAll(result.left);
    mirrorRemote(
      result.playlists.map(l => ({
        id: l.id,
        name:
          l.id === result.likes
            ? tr('Liked videos')
            : l.title || tr('Playlist'),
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
  loadedRatings.clear();
}

/** How the account rated [id], once [loadRating] has asked; none before. */
export function ratingOf(id: string): string | undefined {
  return ratings()[id];
}

/** [count] of video [id]'s [rating]s in short, with the one given here since
 * it was read; empty when it is unknown. */
export function ratedCount(
  id: string,
  rating: 'like' | 'dislike',
  count: number | null | undefined,
): string {
  if (count == null) return '';
  return Account.ratedCount(
    count,
    rating,
    loadedRatings.get(id) ?? 'none',
    ratings()[id] ?? 'none',
    language(),
  );
}

export function ratingOff(id: string): boolean {
  return ratingOffFor().includes(id);
}

export async function loadRating(id: string): Promise<void> {
  if (!account().canAct || id in ratings()) return;
  try {
    const rating = await Account.rating(id);
    loadedRatings.set(id, rating);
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
  const items = liked
    ? withVideo(copy.items, video)
    : copy.items.filter(v => v.id !== video.id);
  mirrorRemote([{id, name: copy.name, items}], true);
}

/** Likes or dislikes [video], or takes the rating back when it already is [rating]. */
export async function rate(
  video: VideoSummary,
  rating: 'like' | 'dislike',
): Promise<void> {
  if (!writable()) return;
  const previous = ratings()[video.id] ?? 'none';
  const next = Account.nextRating(previous, rating);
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

/** One that came without a title is "Playlist". */
const titled = (list: RemotePlaylist): RemotePlaylist =>
  list.title ? list : {...list, title: tr('Playlist')};

/** The account's own playlists, for saving a video to one. */
export async function remotePlaylists(): Promise<RemotePlaylist[]> {
  if (!writable()) return [];
  try {
    return (await Account.playlists()).map(titled);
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
/** Counts the accounts and channels whose lists were dropped. */
let playlistsOf = 0;

function forgetPlaylists(): void {
  playlistsOf++;
  playlistsRead = false;
  youtubePlaylists.set([]);
}

/** Reads the account's YouTube playlists again (`loadYoutubePlaylists`). */
export async function loadYoutubePlaylists(): Promise<void> {
  if (!account().webSignedIn || youtubePlaylistsLoading()) return;
  playlistsRead = true;
  youtubePlaylistsLoading.set(true);
  const of = playlistsOf;
  try {
    const found = await Account.playlists();
    if (of !== playlistsOf) playlistsRead = false;
    else if (account().webSignedIn) youtubePlaylists.set(found.map(titled));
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
  return Account.isAccountPlaylist(
    id,
    account().webSignedIn,
    youtubePlaylists().map(l => l.id),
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
          items: withVideo(copy?.items ?? [], video, true),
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
  return Account.canReorder(id, account().webSignedIn, account().likes ?? null);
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
  report(Account.noteWatching(id, position, duration));
}

/** The video watched is left: its stay is added to the account's YouTube
 * history, as the website does, when the settings say so. */
export function finishWatching(): void {
  report(Account.leaveWatching());
}

/** Is told of each video that was left. */
let onLeft: ((left: Watching) => void) | undefined;
export function whenLeft(told: (left: Watching) => void): void {
  onLeft = told;
}

function report(left: Watching | null | undefined): void {
  if (!left) return;
  onLeft?.(left);
  if (!reportsWatched()) return;
  Account.webWatched(left.id, left.position, left.duration, language()).catch(
    () => undefined,
  );
}

// The bell: the account's YouTube notifications, counted when `NoticeBell`
// says.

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

/** Whether the bell shows: the browser sign-in is there. */
export function bellAvailable(): boolean {
  return account().webSignedIn;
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
  if (NoticeBell.setVisible(visible)) updateBell();
}

/** Starts or stops counting after the sign-in or the setting changed;
 * signed out, everything read is forgotten (`NotificationBell.update`). */
export function updateBell(): void {
  const step = NoticeBell.update(
    bellAvailable(),
    bellCount(),
    bellTimer !== undefined,
  );
  if (step.forget) {
    notices.set([]);
    more.set(null);
    noticesLoaded.set(false);
    noticesError.set('');
  }
  if (step.clearUnseen) unseen.set(0);
  if (step.stop) stopCounting();
  if (step.count) void countNew();
  if (step.wait != null) scheduleCount(step.wait);
}

/** Asks YouTube how many notifications are new; one count at a time. It
 * waits until the sign-in was opened by something the user did, so the
 * count never brings up Windows Hello on its own. */
export async function countNew(): Promise<void> {
  const {generation, wait} = NoticeBell.start(
    bellAvailable(),
    bellCount(),
    account().webUnlocked,
  );
  if (wait != null) scheduleCount(wait);
  if (generation == null) return;
  try {
    const found = await Account.webUnseen(language());
    if (!NoticeBell.answered(generation, bellCount())) return;
    if (found !== unseen()) unseen.set(found);
  } catch {
    NoticeBell.failed();
  } finally {
    const next = NoticeBell.done(bellAvailable(), bellCount());
    if (next != null) scheduleCount(next);
  }
}

async function page(first: boolean): Promise<void> {
  const generation = NoticeBell.generation();
  noticesLoading.set(true);
  noticesError.set('');
  try {
    const read = await Account.webNotices(
      first ? null : more(),
      language(),
      first ? [] : notices().map(n => n.id),
    );
    if (generation !== NoticeBell.generation()) return;
    notices.set(first ? read.notices : [...notices(), ...read.notices]);
    more.set(read.more ?? null);
    noticesLoaded.set(true);
    if (first) unseen.set(0);
  } catch (error) {
    if (generation !== NoticeBell.generation()) return;
    noticesError.set(trMessage(error));
  } finally {
    if (generation === NoticeBell.generation()) noticesLoading.set(false);
  }
}

/** The user opened the list: reads its first page. YouTube counts the
 * notifications as seen once the list is read. */
export async function openBell(): Promise<void> {
  if (!bellAvailable()) return;
  NoticeBell.reopen();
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
  Account.noticeOpened(record, language()).catch(() => undefined);
}
