// Words searched for on this device, newest first, as the Flutter app keeps
// them (lib/search_suggestions.dart `SearchHistory`): shown below the search
// box and counted as interests by "For you".
import {cleanup, effect, signal, Storage} from 'nsh';
import {YouTube} from 'lumtub-native';
import {language} from './l10n';
import {incognito, recordHistory, searchSuggestions} from './preferences';

/** The most searches kept (`SearchHistory.limit`). */
const LIMIT = 50;
const KEY = 'searches';

export const searches = signal<string[]>([]);

function write(): void {
  void Storage.setItem(KEY, JSON.stringify(searches()));
}

/** Reads the kept searches; entries of the wrong shape are dropped. */
export async function startSearches(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  try {
    const kept: unknown = raw ? JSON.parse(raw) : [];
    searches.set(
      Array.isArray(kept)
        ? kept
            .filter(
              (q): q is string => typeof q === 'string' && q.trim() !== '',
            )
            .slice(0, LIMIT)
        : [],
    );
  } catch {
    searches.set([]);
  }
}

/** Puts [query] first; nothing in incognito or with "Save watch history" off. */
export function rememberSearch(query: string): void {
  const text = query.trim();
  if (!text || incognito() || !recordHistory()) return;
  searches.set([text, ...searches().filter(q => q !== text)].slice(0, LIMIT));
  write();
}

/** Forgets [query]. */
export function forgetSearch(query: string): void {
  searches.set(searches().filter(q => q !== query));
  write();
}

/** Forgets every search. */
export function forgetSearches(): void {
  searches.set([]);
  write();
}

/** One line under a search box: a search made before, or YouTube's
 * suggestion. */
export interface SearchOption {
  text: string;
  recent: boolean;
}

/** How many of the searches made before show while typing. */
const RECENT_TYPING = 3;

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
  return () => {
    const text = typed().trim();
    if (!text) {
      return searches()
        .slice(0, empty)
        .map(q => ({text: q, recent: true}));
    }
    const lower = text.toLowerCase();
    const mine = searches()
      .filter(q => q !== text && q.toLowerCase().startsWith(lower))
      .slice(0, RECENT_TYPING);
    return [
      ...mine.map(q => ({text: q, recent: true})),
      ...(searchSuggestions() ? theirs() : [])
        .filter(q => !mine.includes(q))
        .map(q => ({text: q, recent: false})),
    ].slice(0, most);
  };
}
