// Words searched for on this device, newest first, as the Flutter app keeps
// them (lib/search_suggestions.dart `SearchHistory`): shown below the search
// box and counted as interests by "For you".
import {signal, Storage} from 'nsh';
import {incognito, recordHistory} from './preferences';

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
