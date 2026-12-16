// The YouTube account (lib/app/account_controller.dart): signing in, syncing
// its subscriptions and playlists into what this device keeps, and the
// likes, comments, saves and subscriptions the user asks for. The sign-ins
// and everything made with them are on the Rust side (`Account`); this reads
// its state while a sign-in or a sync is going on.
import {openUrl, signal} from 'nsh';
import {
  Account,
  type AccountState,
  type RemotePlaylist,
  type VideoSummary,
} from 'lumtub-native';
import {followAll, unfollowAll} from './follows';
import {tr, trMessage} from './l10n';
import {mirrorRemote, playlist, REMOTE} from './playlists';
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
  const now = Account.state();
  account.set(now);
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

/** Opens the browser window of its own; the cookies are kept once it is closed. */
export function webSignIn(presence: boolean): void {
  Account.webBrowserSignIn(presence);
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
