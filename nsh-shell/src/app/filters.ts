// What keeps videos out of lists, kept as the Flutter app keeps it
// (lib/app_preferences.dart): blocked channels, title keywords, Shorts and a
// shortest length. The Rust side reads, changes and applies them (Filters),
// to each list read after a change.
import {type Signal, signal, Storage} from 'nsh';
import {tr} from './l10n';
import {dropChannelFromUpNext} from './queue';
import {say} from './say';
import {
  type BlockedChannel,
  BlockLists,
  type BlockListVersion,
  type FilterPrefs,
  Filters,
  type VideoSummary,
} from 'lumtub-native';
import {keep} from './keep';

export type {BlockedChannel};

/** The longest keyword, in characters. */
export const MAX_KEYWORD = Filters.maxKeyword();
/** The shortest lengths offered, in minutes (`_durations`). */
export const MIN_LENGTHS = Filters.minLengths();
const KEY = 'filters';

export const blockedChannels = signal<BlockedChannel[]>([]);
/** Channels whose videos are not recommended (`unrecommendedChannels`): out
 * of Home, Explore and related videos, not of searches or follows. */
export const unrecommendedChannels = signal<BlockedChannel[]>([]);
export const blockedKeywords = signal<string[]>([]);
export const hideShorts = signal(false);
/** Videos shorter than this many minutes are hidden; 0 for none. */
export const minLength = signal(0);
/** Videos watched to the end are left out of lists (by this device's
 * playback progress, so on this side rather than the Rust one). */
export const hideWatched = signal(false);
/** The Subscriptions feed goes through the rules too; blocked channels are
 * left out of it either way. */
export const filterFollowed = signal(true);
/** Members-only videos are left out of lists (`hideMembersOnly`). */
export const hideMembers = signal(false);
/** The block lists (lib/blocked_groups.dart): religious groups, state
 * media and the other lists switched on; lists ticked or unticked against
 * their default; entries unticked one by one (`list/slug`). */
export const blockGroups = signal(false);
export const blockStateMedia = signal(false);
export const blockOtherLists = signal(true);
export const enabledGroups = signal<string[]>([]);
export const allowedGroups = signal<string[]>([]);
export const allowedMedia = signal<string[]>([]);
export const allowedEntries = signal<string[]>([]);
/** Newer signed lists are fetched once a day (`updateBlockLists`). */
export const updateBlockLists = signal(true);
/** The lists in use, and a newer version waiting for a restart. */
export const blockListVersion = signal<BlockListVersion>({
  version: 0,
  waiting: null,
});
/** How long after the start the lists are first checked, and how often after. */
const LISTS_FIRST_MS = 8000;
const LISTS_EVERY_MS = 3 * 60 * 60_000;
/** Changes each time the block choices do, for views of the lists. */
export const blockChoices = signal(0);

/** The rules as they stand. */
function current(): FilterPrefs {
  return {
    blockedChannels: blockedChannels(),
    unrecommendedChannels: unrecommendedChannels(),
    blockedKeywords: blockedKeywords(),
    hideShorts: hideShorts(),
    minLength: minLength(),
    hideWatched: hideWatched(),
    filterFollowed: filterFollowed(),
    hideMembers: hideMembers(),
    blockGroups: blockGroups(),
    blockStateMedia: blockStateMedia(),
    blockOtherLists: blockOtherLists(),
    enabledGroups: enabledGroups(),
    allowedGroups: allowedGroups(),
    allowedMedia: allowedMedia(),
    allowedEntries: allowedEntries(),
    updateBlockLists: updateBlockLists(),
  };
}

/** Hands the rules to the Rust side and keeps them. */
function apply(write = true): void {
  const stored = Filters.apply(current());
  blockChoices.set(blockChoices() + 1);
  if (write) void keep(KEY, stored);
}

/** Reads the kept rules. */
export async function readFilters(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  const kept = Filters.parse(raw ?? '');
  blockedChannels.set(kept.blockedChannels);
  unrecommendedChannels.set(kept.unrecommendedChannels);
  blockedKeywords.set(kept.blockedKeywords);
  hideShorts.set(kept.hideShorts);
  minLength.set(kept.minLength);
  hideWatched.set(kept.hideWatched);
  filterFollowed.set(kept.filterFollowed);
  hideMembers.set(kept.hideMembers);
  blockGroups.set(kept.blockGroups);
  blockStateMedia.set(kept.blockStateMedia);
  blockOtherLists.set(kept.blockOtherLists);
  enabledGroups.set(kept.enabledGroups);
  allowedGroups.set(kept.allowedGroups);
  allowedMedia.set(kept.allowedMedia);
  allowedEntries.set(kept.allowedEntries);
  updateBlockLists.set(kept.updateBlockLists);
  apply(false);
}

/** Reads the kept rules, then keeps the block lists up to date. */
export async function startFilters(): Promise<void> {
  await readFilters();
  blockListVersion.set(BlockLists.version());
  const check = () => {
    if (updateBlockLists())
      void BlockLists.update(false).then(v => blockListVersion.set(v));
  };
  setTimeout(check, LISTS_FIRST_MS);
  setInterval(check, LISTS_EVERY_MS);
}

/** The kinds of list the rules treat apart: one that recommends, a search's
 * results and the Subscriptions feed. */
export type ListKind = 'feed' | 'search' | 'followed';

/** [videos] less those the rules leave out now, so a channel blocked from a
 * card is gone from the lists on screen at once. */
export function stillListed(
  videos: VideoSummary[],
  list: ListKind,
  query = '',
): VideoSummary[] {
  // Read so that a change of the rules asks again.
  blockChoices();
  if (videos.length === 0) return videos;
  const out = new Set(Filters.dropped(videos, list, query));
  return out.size > 0 ? videos.filter(v => !out.has(v.id)) : videos;
}

/** Reads the blocked list, so bindings that ask follow its changes. */
export function isBlocked(id: string): boolean {
  return blockedChannels().length > 0 && Filters.isBlocked(id);
}

/** Blocks the channel [id] called [name]; false without an id. */
export function block(id: string, name: string): boolean {
  const next = Filters.block(blockedChannels(), id, name);
  if (next) {
    blockedChannels.set(next);
    apply();
    dropChannelFromUpNext(id, name);
    say(
      tr('Blocked "{0}". You can unblock it in Settings › Privacy', name || id),
    );
  }
  return id !== '';
}

export function unblock(id: string): void {
  blockedChannels.set(Filters.unblock(blockedChannels(), id, ''));
  apply();
}

export function isUnrecommended(id: string): boolean {
  return unrecommendedChannels().length > 0 && Filters.isUnrecommended(id);
}

/** Stops or resumes recommending the channel [id] called [name]
 * (`setRecommendChannel`), and says so. */
export function setRecommend(id: string, name: string, recommend: boolean) {
  if (!id) return;
  unrecommendedChannels.set(
    Filters.recommend(unrecommendedChannels(), id, name, recommend),
  );
  apply();
  if (!recommend) dropChannelFromUpNext(id, name);
  const shown = name || id;
  say(
    recommend
      ? tr('{0} can be recommended again', shown)
      : tr(
          "{0} won't be recommended any more; search and follows are unaffected",
          shown,
        ),
  );
}

/** Stops blocking the name typed in [name]. */
export function unblockName(name: string): void {
  blockedChannels.set(Filters.unblock(blockedChannels(), '', name));
  apply();
}

/** Blocks what was typed (`blockChannelTyped`): a channel id inside a link
 * or text, else a channel by exactly that name. What it blocked, or nothing
 * for empty text. */
export function blockTyped(text: string): string | undefined {
  const typed = Filters.blockTyped(blockedChannels(), text);
  if (!typed) return undefined;
  if (typed.channels) {
    blockedChannels.set(typed.channels);
    apply();
    if (typed.id) dropChannelFromUpNext(typed.id, '');
  }
  return typed.blocked;
}

/** Adds keyword [word]; false when it is empty, too long or there already. */
export function addKeyword(word: string): boolean {
  const next = Filters.addKeyword(blockedKeywords(), word);
  if (!next) return false;
  blockedKeywords.set(next);
  apply();
  return true;
}

export function removeKeyword(word: string): void {
  blockedKeywords.set(Filters.toggled(blockedKeywords(), word, false));
  apply();
}

export function useHideShorts(on: boolean): void {
  hideShorts.set(on);
  apply();
}

export function useMinLength(minutes: number): void {
  if (!MIN_LENGTHS.includes(minutes)) return;
  minLength.set(minutes);
  apply();
}

export function useHideWatched(on: boolean): void {
  hideWatched.set(on);
  apply();
}

export function useFilterFollowed(on: boolean): void {
  filterFollowed.set(on);
  apply();
}

/** Sets one of the switches kept with the filters. */
export function useFilterSwitch(setting: Signal<boolean>, on: boolean): void {
  setting.set(on);
  apply();
}

/** Ticks list [id] or not, kept as the user's own choice (`withGroup`). */
export function useGroup(id: string, on: boolean, media: boolean): void {
  enabledGroups.set(Filters.toggled(enabledGroups(), id, on));
  const unticked = media ? allowedMedia : allowedGroups;
  unticked.set(Filters.toggled(unticked(), id, !on));
  apply();
}

/** Ticks the entries [keys] or not. */
export function useEntries(keys: string[], ticked: boolean): void {
  allowedEntries.set(Filters.entries(allowedEntries(), keys, ticked));
  apply();
}
