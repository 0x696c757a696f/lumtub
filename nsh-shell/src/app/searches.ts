// Words searched for on this device, newest first, as the Flutter app keeps
// them (lib/search_suggestions.dart `SearchHistory`): shown below the search
// box and counted as interests by "For you".
import {cleanup, effect, signal, Storage} from 'nsh';
import {type SearchOption, Searches, YouTube} from 'lumtub-native';
import {language} from './l10n';
import {incognito, recordHistory, searchSuggestions} from './preferences';

const KEY = 'searches';

export type {SearchOption};

export const searches = signal<string[]>([]);

function write(): void {
  void Storage.setItem(KEY, Searches.stored(searches()));
}

/** Reads the kept searches. */
export async function startSearches(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  searches.set(Searches.parse(raw ?? ''));
}

/** Puts [query] first; nothing in incognito or with "Save watch history" off. */
export function rememberSearch(query: string): void {
  if (incognito() || !recordHistory()) return;
  const next = Searches.remember(searches(), query);
  if (!next) return;
  searches.set(next);
  write();
}

/** Forgets [query]. */
export function forgetSearch(query: string): void {
  searches.set(Searches.forget(searches(), query));
  write();
}

/** Forgets every search. */
export function forgetSearches(): void {
  searches.set([]);
  write();
}

/** What the search box offers for [typed] (`_SearchFieldState._options`):
 * the last [empty] searches with nothing typed; else the first few that
 * start with it and, with "YouTube search suggestions" on, YouTube's, asked
 * [wait] ms after the typing pauses; at most [most]. */
export function useSearchOptions(
  typed: () => string,
  empty: number,
  most: number,
  wait: number,
): () => SearchOption[] {
  const theirs = signal<string[]>([]);
  let pause: ReturnType<typeof setTimeout> | undefined;
  let asked = 0;
  effect(() => {
    const text = typed().trim();
    const now = ++asked;
    clearTimeout(pause);
    if (!text || !searchSuggestions()) {
      theirs.set([]);
      return;
    }
    pause = setTimeout(async () => {
      const list = await YouTube.suggest(text, language()).catch(() => []);
      if (now === asked) theirs.set(list);
    }, wait);
  });
  cleanup(() => {
    asked++;
    clearTimeout(pause);
  });
  return () =>
    Searches.options(
      // With "Save watch history" off, the kept searches are not offered.
      recordHistory() ? searches() : [],
      typed(),
      searchSuggestions() ? theirs() : [],
      empty,
      most,
    );
}
