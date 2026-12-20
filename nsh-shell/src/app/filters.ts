// What keeps videos out of lists, kept as the Flutter app keeps it
// (lib/app_preferences.dart): blocked channels, title keywords, Shorts and a
// shortest length. The rules are applied on the Rust side (Filters.set), to
// each list read after a change.
import {type Signal, signal, Storage} from 'nsh';
import {tr} from './l10n';
import {dropChannelFromUpNext} from './queue';
import {say} from './say';
import {BlockLists, type BlockListVersion, Filters} from 'lumtub-native';

/** The most channels blocked and keywords kept. */
export const MAX_ITEMS = 5000;
/** The longest keyword, in characters. */
export const MAX_KEYWORD = 200;
/** The shortest lengths offered, in minutes (`_durations`). */
export const MIN_LENGTHS = [0, 1, 3, 5, 10, 20];
const KEY = 'filters';

/** A channel blocked by its [id], or by the [name] typed in when [id] is empty. */
export interface BlockedChannel {
  id: string;
  name: string;
}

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
export const blockGroups = signal(true);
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

interface Kept {
  blockedChannels?: unknown;
  unrecommendedChannels?: unknown;
  blockedKeywords?: unknown;
  hideShorts?: unknown;
  minDurationMinutes?: unknown;
  hideWatched?: unknown;
  filterSubscriptions?: unknown;
  hideMembersOnly?: unknown;
  blockGroups?: unknown;
  blockStateMedia?: unknown;
  blockOtherLists?: unknown;
  enabledGroups?: unknown;
  allowedGroups?: unknown;
  allowedMedia?: unknown;
  allowedEntries?: unknown;
  updateBlockLists?: unknown;
}

/** Hands the rules to the Rust side and keeps them. */
function apply(write = true): void {
  const channels = blockedChannels();
  const named = channels.filter(c => c.id);
  Filters.set(
    named.map(c => c.id),
    named.map(c => c.name),
    channels.filter(c => !c.id).map(c => c.name),
    unrecommendedChannels().map(c => c.id),
    blockedKeywords(),
    hideShorts(),
    hideMembers(),
    minLength(),
    filterFollowed(),
  );
  BlockLists.set(
    blockGroups(),
    blockStateMedia(),
    blockOtherLists(),
    enabledGroups(),
    allowedGroups(),
    allowedMedia(),
    allowedEntries(),
  );
  blockChoices.set(blockChoices() + 1);
  if (!write) return;
  const kept: Kept = {
    blockedChannels: channels,
    unrecommendedChannels: unrecommendedChannels(),
    blockedKeywords: blockedKeywords(),
    hideShorts: hideShorts(),
    minDurationMinutes: minLength(),
    hideWatched: hideWatched(),
    filterSubscriptions: filterFollowed(),
    hideMembersOnly: hideMembers(),
    blockGroups: blockGroups(),
    blockStateMedia: blockStateMedia(),
    blockOtherLists: blockOtherLists(),
    enabledGroups: enabledGroups(),
    allowedGroups: allowedGroups(),
    allowedMedia: allowedMedia(),
    allowedEntries: allowedEntries(),
    updateBlockLists: updateBlockLists(),
  };
  void Storage.setItem(KEY, JSON.stringify(kept));
}

/** Reads the kept rules; values of the wrong kind are left at their default. */
export async function startFilters(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  let kept: Kept = {};
  try {
    kept = raw ? (JSON.parse(raw) as Kept) : {};
  } catch {
    kept = {};
  }
  for (const [setting, value] of [
    [blockedChannels, kept.blockedChannels],
    [unrecommendedChannels, kept.unrecommendedChannels],
  ] as const) {
    if (Array.isArray(value)) {
      setting.set(
        value
          .filter(
            (c): c is BlockedChannel =>
              typeof c?.id === 'string' && typeof c.name === 'string',
          )
          .slice(0, MAX_ITEMS),
      );
    }
  }
  if (Array.isArray(kept.blockedKeywords)) {
    blockedKeywords.set(
      kept.blockedKeywords
        .filter(
          (k): k is string => typeof k === 'string' && k.length <= MAX_KEYWORD,
        )
        .slice(0, MAX_ITEMS),
    );
  }
  if (typeof kept.hideShorts === 'boolean') hideShorts.set(kept.hideShorts);
  if (
    typeof kept.minDurationMinutes === 'number' &&
    MIN_LENGTHS.includes(kept.minDurationMinutes)
  )
    minLength.set(kept.minDurationMinutes);
  if (typeof kept.hideWatched === 'boolean') hideWatched.set(kept.hideWatched);
  if (typeof kept.filterSubscriptions === 'boolean')
    filterFollowed.set(kept.filterSubscriptions);
  for (const [setting, value] of [
    [hideMembers, kept.hideMembersOnly],
    [blockGroups, kept.blockGroups],
    [blockStateMedia, kept.blockStateMedia],
    [blockOtherLists, kept.blockOtherLists],
    [updateBlockLists, kept.updateBlockLists],
  ] as const) {
    if (typeof value === 'boolean') setting.set(value);
  }
  for (const [setting, value] of [
    [enabledGroups, kept.enabledGroups],
    [allowedGroups, kept.allowedGroups],
    [allowedMedia, kept.allowedMedia],
    [allowedEntries, kept.allowedEntries],
  ] as const) {
    if (Array.isArray(value))
      setting.set(
        value
          .filter(
            (k): k is string =>
              typeof k === 'string' && k.length <= MAX_KEYWORD,
          )
          .slice(0, MAX_ITEMS),
      );
  }
  apply(false);
  blockListVersion.set(BlockLists.version());
  const check = () => {
    if (updateBlockLists())
      void BlockLists.update(false).then(v => blockListVersion.set(v));
  };
  setTimeout(check, LISTS_FIRST_MS);
  setInterval(check, LISTS_EVERY_MS);
}

export function isBlocked(id: string): boolean {
  return id !== '' && blockedChannels().some(c => c.id === id);
}

/** Blocks the channel [id] called [name]; false without an id. */
export function block(id: string, name: string): boolean {
  if (!id) return false;
  const rest = blockedChannels().filter(c => c.id !== id);
  blockedChannels.set(
    [{id, name: name.slice(0, MAX_KEYWORD)}, ...rest].slice(0, MAX_ITEMS),
  );
  apply();
  dropChannelFromUpNext(id, name);
  return true;
}

export function unblock(id: string): void {
  blockedChannels.set(blockedChannels().filter(c => c.id !== id));
  apply();
}

export function isUnrecommended(id: string): boolean {
  return id !== '' && unrecommendedChannels().some(c => c.id === id);
}

/** Stops or resumes recommending the channel [id] called [name]
 * (`setRecommendChannel`), and says so. */
export function setRecommend(id: string, name: string, recommend: boolean) {
  if (!id) return;
  const rest = unrecommendedChannels().filter(c => c.id !== id);
  unrecommendedChannels.set(
    recommend
      ? rest
      : [...rest, {id, name: name.slice(0, MAX_KEYWORD)}].slice(0, MAX_ITEMS),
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
  blockedChannels.set(blockedChannels().filter(c => c.id || c.name !== name));
  apply();
}

/** Blocks what was typed (`blockChannelTyped`): a channel id inside a link
 * or text, else a channel by exactly that name. What it blocked, or nothing
 * for empty text. */
export function blockTyped(text: string): string | undefined {
  const typed = text.trim();
  if (!typed) return undefined;
  const id = /UC[\w-]{22}/.exec(typed)?.[0];
  if (id) {
    if (!isBlocked(id)) block(id, '');
    return id;
  }
  const lower = typed.toLowerCase();
  if (!blockedChannels().some(c => !c.id && c.name.toLowerCase() === lower)) {
    blockedChannels.set(
      [...blockedChannels(), {id: '', name: typed.slice(0, MAX_KEYWORD)}].slice(
        0,
        MAX_ITEMS,
      ),
    );
    apply();
  }
  return typed;
}

/** Adds keyword [word]; false when it is empty, too long or there already. */
export function addKeyword(word: string): boolean {
  const kept = word.trim();
  const lower = kept.toLowerCase();
  if (
    !kept ||
    kept.length > MAX_KEYWORD ||
    blockedKeywords().some(k => k.toLowerCase() === lower)
  )
    return false;
  blockedKeywords.set([...blockedKeywords(), kept].slice(0, MAX_ITEMS));
  apply();
  return true;
}

export function removeKeyword(word: string): void {
  blockedKeywords.set(blockedKeywords().filter(k => k !== word));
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
  const toggled = (list: string[], add: boolean) =>
    add ? [...list.filter(n => n !== id), id] : list.filter(n => n !== id);
  enabledGroups.set(toggled(enabledGroups(), on));
  const unticked = media ? allowedMedia : allowedGroups;
  unticked.set(toggled(unticked(), !on));
  apply();
}

/** Ticks the entries [keys] or not. */
export function useEntries(keys: string[], ticked: boolean): void {
  const rest = allowedEntries().filter(k => !keys.includes(k));
  allowedEntries.set(ticked ? rest : [...rest, ...keys].slice(0, MAX_ITEMS));
  apply();
}
